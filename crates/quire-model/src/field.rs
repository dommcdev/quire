//! Fields whose saved result is shown: it's ordinary text between a [`MarkerKind::FieldStart`] and a
//! [`MarkerKind::FieldEnd`]. (Those that Quire works out are an [`Inline::Field`].)

use std::sync::Arc;

use crate::doc::*;
use crate::pos::*;
use crate::props::*;

/// A field's start, with its instruction, or its end.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldEdge {
    /// Its runs as written, or a `w:fldSimple`'s tag.
    pub xml: Arc<str>,
    /// The tracked change it's in.
    pub rev: Option<Arc<Revision>>,
}

impl FieldEdge {
    pub fn new(xml: impl Into<Arc<str>>) -> Self {
        FieldEdge { xml: xml.into(), rev: None }
    }
}

/// A field that starts and ends in one paragraph: the indices of its markers, and its result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldSpan {
    pub markers: [usize; 2],
    pub start: usize,
    pub end: usize,
}

impl Marker {
    pub fn is_field_edge(&self) -> bool {
        matches!(self.kind, MarkerKind::FieldStart(_) | MarkerKind::FieldEnd(_))
    }

    pub fn field_edge_mut(&mut self) -> Option<&mut FieldEdge> {
        match &mut self.kind {
            MarkerKind::FieldStart(e) | MarkerKind::FieldEnd(e) => Some(e),
            _ => None,
        }
    }

    pub fn field_edge(&self) -> Option<&FieldEdge> {
        match &self.kind {
            MarkerKind::FieldStart(e) | MarkerKind::FieldEnd(e) => Some(e),
            _ => None,
        }
    }
}

impl Paragraph {
    /// The fields that start and end here and are text, inner ones first.
    pub fn fields(&self) -> Vec<FieldSpan> {
        let mut edges: Vec<usize> = (0..self.markers.len()).filter(|i| self.markers[*i].is_field_edge()).collect();
        edges.sort_by_key(|i| self.markers[*i].at);
        let (mut open, mut out) = (Vec::new(), Vec::new());
        for i in edges {
            if matches!(self.markers[i].kind, MarkerKind::FieldStart(_)) {
                open.push(i);
            } else if let Some(s) = open.pop() {
                out.push(FieldSpan { markers: [s, i], start: self.markers[s].at as usize, end: self.markers[i].at as usize });
            }
        }
        out
    }

    /// Whether `a..b` takes in only a part of a field and something outside it. Word doesn't find or
    /// select that (measured).
    pub fn crosses_field(&self, a: usize, b: usize) -> bool {
        self.markers.iter().any(Marker::is_field_edge) && self.markers.iter().any(|m| m.is_field_edge() && a < m.at as usize && (m.at as usize) < b) && self.whole_fields(a, b) != (a, b)
    }

    /// `a..b` with all of each field that it goes into from outside.
    pub fn whole_fields(&self, mut a: usize, mut b: usize) -> (usize, usize) {
        if a >= b || !self.markers.iter().any(Marker::is_field_edge) {
            return (a, b);
        }
        for f in self.fields() {
            let (starts_in, ends_in) = (f.start < a && a < f.end, f.start < b && b < f.end);
            if starts_in && b > f.end {
                a = f.start;
            }
            if ends_in && a < f.start {
                b = f.end;
            }
        }
        (a, b)
    }

    /// The end of what's selected from an earlier paragraph up to `b`.
    pub(crate) fn whole_fields_before(&self, b: usize) -> usize {
        self.fields().iter().filter(|f| f.start < b && b < f.end).map(|f| f.end).max().unwrap_or(b)
    }

    /// Puts the markers in order and returns the first of those that come after text inserted at `at`
    /// or a break there, which is outside of the fields that start or end there (as in Word).
    pub(crate) fn markers_after(&mut self, at: usize) -> usize {
        let on = |m: &Marker| m.at as usize == at;
        if !self.markers.iter().any(|m| on(m) && m.is_field_edge()) {
            return usize::MAX;
        }
        self.markers.sort_by_key(|m| m.at);
        let mut open = Vec::new();
        for (i, m) in self.markers.iter().enumerate().filter(|m| on(m.1)) {
            match m.kind {
                MarkerKind::FieldStart(_) => open.push(i),
                MarkerKind::FieldEnd(_) => _ = open.pop(),
                _ => {}
            }
        }
        open.first().copied().unwrap_or(usize::MAX)
    }

    /// Puts the markers in order and returns how many come before text inserted at `at`.
    pub(crate) fn markers_up_to(&mut self, at: usize) -> usize {
        self.markers.sort_by_key(|m| m.at);
        self.markers_after(at).min(self.markers.partition_point(|m| m.at as usize <= at))
    }

    /// Inserts `n` bytes at `at`, outside of the fields that start or end there.
    pub(crate) fn insert_beside_fields(&mut self, at: usize, n: usize, insert: impl FnOnce(&mut Self)) {
        let after = self.markers_after(at);
        insert(self);
        for m in self.markers.iter_mut().skip(after).filter(|m| m.at as usize == at) {
            m.at += n as u32;
        }
    }

    /// Removes `a..b` with the fields all of whose text goes.
    pub fn remove_with_fields(&mut self, a: usize, b: usize) {
        let gone: Vec<usize> = self.fields().iter().filter(|f| a <= f.start && f.end <= b && (f.start < f.end || a < f.start && f.end < b)).flat_map(|f| f.markers).collect();
        self.remove_range(a, b);
        if !gone.is_empty() {
            let mut i = 0..;
            self.markers.retain(|_| !gone.contains(&i.next().unwrap()));
        }
    }

    /// Sets the change that the edges of the fields within `a..b` are in, if all of their text passes.
    pub(crate) fn mark_fields(&mut self, a: usize, b: usize, rev: &Option<Arc<Revision>>, all_text: impl Fn(&CharProps) -> bool) {
        for f in self.fields() {
            let marked = |r: &Run, i: usize| self.run_range(i).start >= f.end || r.end as usize <= f.start || all_text(&r.props);
            if a <= f.start && f.start < f.end && f.end <= b && self.runs.iter().enumerate().all(|(i, r)| marked(r, i)) {
                for i in f.markers {
                    self.markers[i].field_edge_mut().unwrap().rev = rev.clone();
                }
            }
        }
    }
}

/// The marks of fields whose result is being replaced.
pub(crate) struct Held {
    at: Pos,
    starts: Vec<Marker>,
    ends: Vec<Marker>,
    /// How many markers come before them in their paragraph, and after them.
    index: usize,
    after: usize,
}

impl Document {
    /// Replaces the text from `a` to `b`, all in one paragraph. If it's just the result of a field, that
    /// stays one (as in Word).
    pub fn replace_text(&mut self, a: &Pos, b: &Pos, text: &str, props: &Arc<CharProps>) -> Pos {
        let held = self.hold_fields(a, b);
        let at = self.delete_range(a, b);
        let end = self.insert_text(&at, text, &without_symbol(props.clone()));
        self.put_back(held, &end);
        end
    }

    /// Takes out the marks of the fields that `a..b` is all of the result of.
    pub(crate) fn hold_fields(&mut self, a: &Pos, b: &Pos) -> Option<Held> {
        if a == b || !a.same_para(b) {
            return None;
        }
        let fields: Vec<FieldSpan> = self.para_at(a)?.fields().into_iter().filter(|f| (f.start, f.end) == (a.off(), b.off())).collect();
        // (Inner ones come first.)
        let [first, last] = fields.last()?.markers;
        let p = self.para_mut(a.story, &a.path)?;
        let all = |i: usize| fields.iter().map(|f| p.markers[f.markers[i]].clone()).collect::<Vec<_>>();
        let (mut starts, ends) = (all(0), all(1));
        starts.reverse();
        let index = p.markers.iter().enumerate().filter(|(i, m)| (m.at, *i) < (p.markers[first].at, first)).count();
        let after = p.markers.iter().enumerate().filter(|(i, m)| (m.at, *i) > (p.markers[last].at, last)).count();
        let mut i = 0..;
        p.markers.retain(|_| {
            let i = i.next().unwrap();
            !fields.iter().any(|f| f.markers.contains(&i))
        });
        p.markers.sort_by_key(|m| m.at);
        Some(Held { at: a.clone(), starts, ends, index, after })
    }

    /// Puts them back around the text up to `end`.
    pub(crate) fn put_back(&mut self, held: Option<Held>, end: &Pos) {
        let Some(Held { at, starts, ends, index, after }) = held else { return };
        if let Some(p) = self.para_mut(end.story, &end.path) {
            let behind = if at.same_para(end) { p.markers.len().saturating_sub(after) } else { p.markers.iter().filter(|m| m.at < end.offset).count() };
            for m in &mut p.markers[behind..] {
                m.at = m.at.max(end.offset);
            }
            p.markers.splice(behind..behind, ends.into_iter().map(|m| Marker { at: end.offset, ..m }));
        }
        if let Some(p) = self.para_mut(at.story, &at.path) {
            let index = index.min(p.markers.len());
            p.markers.splice(index..index, starts);
            p.touch();
        }
    }
}

//! The editing session: a document, a selection, undo history, and the commands a word
//! processor's keys and toolbar run. Movement that depends on layout (up/down, line ends) is the
//! UI's job: it computes the target [`Pos`] and calls [`Editor::move_to`].

use std::sync::Arc;

use unicode_segmentation::UnicodeSegmentation;

use crate::field::Held;
use crate::doc::*;
use crate::numbering::{LevelOverride, ListKind, Num};
use crate::pos::*;
use crate::props::*;

/// How an edit groups with its neighbours in undo history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    Typing,
    Delete,
    Other,
}

#[derive(Clone)]
struct Snapshot {
    doc: Document,
    sel: Selection,
    matches: Option<Arc<[Selection]>>,
}

#[derive(Default)]
pub struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_kind: Option<EditKind>,
    last_time: f64,
}

const MAX_UNDO: usize = 500;

pub struct Editor {
    pub doc: Document,
    pub sel: Selection,
    /// Disjoint ranges in document order. The first is also `sel`.
    matches: Option<Arc<[Selection]>>,
    /// Formatting armed by a toolbar toggle with a collapsed selection; the next typed text takes it.
    pub pending: Option<CharProps>,
    pub history: History,
    /// Bumped on every document change.
    pub version: u64,
    /// Version at last save.
    pub saved_version: u64,
    /// Clock for undo grouping (seconds), set by the UI.
    pub now: f64,
    /// Suggesting mode: edits become tracked changes by this author, dated this (ISO 8601).
    pub suggesting: Option<(Arc<str>, Arc<str>)>,
    /// Last tracked-change id handed out.
    pub(crate) rev_seq: u32,
}

impl Editor {
    pub fn new(doc: Document) -> Editor {
        let sel = Selection::caret(doc.story_start(Story::Body));
        Editor { doc, sel, matches: None, pending: None, history: History::default(), version: 0, saved_version: 0, now: 0.0, suggesting: None, rev_seq: 0 }
    }

    pub fn is_dirty(&self) -> bool {
        self.version != self.saved_version
    }

    pub fn mark_saved(&mut self) {
        self.saved_version = self.version;
    }

    /// Records an undo step before a change of `kind`. Consecutive typing (or deleting) within
    /// a second and without moving the caret elsewhere joins one step.
    pub fn checkpoint(&mut self, kind: EditKind) {
        let joins = matches!(kind, EditKind::Typing | EditKind::Delete)
            && self.history.last_kind == Some(kind)
            && self.now - self.history.last_time < 1.5;
        if !joins {
            self.history.undo.push(Snapshot { doc: self.doc.clone(), sel: self.sel.clone(), matches: self.active_matches().cloned() });
            if self.history.undo.len() > MAX_UNDO {
                self.history.undo.remove(0);
            }
        }
        self.history.redo.clear();
        self.matches = None;
        self.history.last_kind = Some(kind);
        self.history.last_time = self.now;
        self.version += 1;
    }

    /// Ends the current typing group (caret moved, formatting changed).
    pub fn break_group(&mut self) {
        self.history.last_kind = None;
        self.matches = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(s) = self.history.undo.pop() else { return false };
        self.history.redo.push(Snapshot { doc: std::mem::replace(&mut self.doc, s.doc), sel: self.sel.clone(), matches: self.active_matches().cloned() });
        self.matches = s.matches;
        self.sel = s.sel;
        self.history.last_kind = None;
        self.pending = None;
        self.version += 1;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(s) = self.history.redo.pop() else { return false };
        self.history.undo.push(Snapshot { doc: std::mem::replace(&mut self.doc, s.doc), sel: self.sel.clone(), matches: self.active_matches().cloned() });
        self.matches = s.matches;
        self.sel = s.sel;
        self.history.last_kind = None;
        self.pending = None;
        self.version += 1;
        true
    }

    /// Move the selected rows one place, keeping both endpoints in their original cells.
    pub fn move_table_rows(&mut self, down: bool) -> bool {
        let (start, end) = (self.sel.start(), self.sel.end());
        let story = start.story;
        let Some((path, first, _)) = Document::enclosing_table(&start.path) else { return false };
        let Some((other, last, _)) = Document::enclosing_table(&end.path) else { return false };
        if story != end.story || path != other || (!down && first == 0) {
            return false;
        }
        let Some(table) = self.doc.table(story, &path) else { return false };
        let range = if down { first..last + 2 } else { first - 1..last + 1 };
        let Some(rows) = table.rows.get(range.clone()) else { return false };
        if rows.iter().any(|r| r.props.header != rows[0].props.header || r.cells.iter().any(|c| c.props.v_merge != VMerge::None)) {
            return false;
        }
        self.checkpoint(EditKind::Other);
        let table = self.doc.table_mut(story, &path).unwrap();
        if down {
            table.rows[range].rotate_right(1);
        } else {
            table.rows[range].rotate_left(1);
        }
        for pos in [&mut self.sel.anchor, &mut self.sel.focus] {
            let row = &mut pos.path[path.len()];
            *row = if down { *row + 1 } else { *row - 1 };
        }
        true
    }

    // ---- selection --------------------------------------------------------------------------

    pub fn move_to(&mut self, pos: Pos, extend: bool) {
        let pos = self.doc.clamp(&pos);
        if extend {
            if pos.story == self.sel.anchor.story {
                let old = std::mem::replace(&mut self.sel.focus, pos.clone());
                self.select_whole_fields();
                // Going back into a field from its far side leaves it.
                if self.sel.focus == old && pos != old {
                    let field = self.doc.para_at(&pos).and_then(|p| p.fields().into_iter().rfind(|f| f.start < pos.off() && pos.off() < f.end));
                    if let Some(f) = field {
                        self.sel.focus = pos.at(if pos < old { f.start } else { f.end });
                    }
                }
            }
        } else {
            self.sel = Selection::caret(pos);
        }
        self.pending = None;
        self.break_group();
    }

    /// Selects all of the fields that the selection goes into from outside, as Word does.
    pub fn select_whole_fields(&mut self) {
        self.sel = self.with_whole_fields(&self.sel);
    }

    fn with_whole_fields(&self, sel: &Selection) -> Selection {
        let (a, b) = (sel.start(), sel.end());
        let (Some(first), Some(last)) = (self.doc.para_at(a), self.doc.para_at(b)) else { return sel.clone() };
        let (from, to) = if a.same_para(b) {
            first.whole_fields(a.off(), b.off())
        } else {
            (first.whole_fields(a.off(), first.len() + 1).0, if b.off() == 0 { 0 } else { last.whole_fields_before(b.off()) })
        };
        if (from, to) == (a.off(), b.off()) {
            return sel.clone();
        }
        let (a, b) = (a.at(from), b.at(to));
        if sel.anchor <= sel.focus { Selection { anchor: a, focus: b } } else { Selection { anchor: b, focus: a } }
    }

    /// Changes the image whose object character is at `at` (one undo step).
    pub fn update_image(&mut self, at: &Pos, f: impl FnOnce(&mut Image)) -> bool {
        let Some(k) = self.doc.para_at(at).and_then(|p| p.object_index(at.off())) else { return false };
        if !matches!(self.doc.para_at(at).and_then(|p| p.objects.get(k)), Some(Inline::Image(_))) {
            return false;
        }
        self.checkpoint(EditKind::Other);
        let settings = &self.doc.settings;
        let turns = !settings.no_compat_mode && (settings.compat_mode == 0 || settings.compat_mode >= 14);
        let Some(p) = self.doc.para_mut(at.story, &at.path) else { return false };
        if let Some(Inline::Image(img)) = p.objects.get_mut(k) {
            let old = (img.cx, img.cy, img.adjust.rot);
            let old_pad = img.rotation_pad();
            f(img);
            if img.adjust.rot != old.2 {
                img.adjust.on_side = turns && crate::on_side(img.adjust.rot);
            }
            if img.adjust.rot != old.2 || (img.adjust.rot != 0.0 && (img.cx, img.cy) != (old.0, old.1)) {
                // Keep the additional space for borders and other effects.
                let pad = img.rotation_pad();
                for i in 0..4 {
                    let (old_emu, new_emu) = (crate::units::pt_to_emu(old_pad[i]), crate::units::pt_to_emu(pad[i]));
                    img.effect[i] = (img.effect[i] - old_emu).max(0) + new_emu;
                }
            }
        }
        p.touch();
        true
    }

    /// Changes the shape/text box whose object character is at `at` (one undo step).
    pub fn update_shape(&mut self, at: &Pos, f: impl FnOnce(&mut Drawing)) -> bool {
        let Some(k) = self.doc.para_at(at).and_then(|p| p.object_index(at.off())) else { return false };
        if !matches!(self.doc.para_at(at).and_then(|p| p.objects.get(k)), Some(Inline::Shape(_))) {
            return false;
        }
        self.checkpoint(EditKind::Other);
        let Some(p) = self.doc.para_mut(at.story, &at.path) else { return false };
        if let Some(Inline::Shape(d)) = p.objects.get_mut(k) {
            f(Arc::make_mut(d));
        }
        p.touch();
        true
    }

    // ---- comments ---------------------------------------------------------------------------

    fn next_comment_id(&self) -> u32 {
        self.doc.comments.iter().map(|c| c.id + 1).max().unwrap_or(0)
    }

    fn comment_body(text: &str) -> Vec<Block> {
        let lines: Vec<&str> = text.split('\n').collect();
        lines.iter().map(|l| Block::para(Paragraph::new(l, Arc::default()))).collect()
    }

    /// The list item the caret is in: its paragraph path and list reference.
    fn caret_list_item(&self) -> Option<(Path, NumRef)> {
        let pos = &self.sel.focus;
        let p = self.doc.para_at(pos)?;
        let nr = self.doc.styles.resolve_para(&p.props, &self.doc.numbering).numbering.flatten()?;
        Some((pos.path.clone(), nr))
    }

    /// Moves the caret's list item and the rest of its list (in this story) onto `num_id`.
    fn relist_from(&mut self, from: &Path, old: i32, num_id: i32) {
        let story = self.sel.focus.story;
        let paths = self.doc.para_paths(story);
        let start = paths.iter().position(|p| p == from).unwrap_or(0);
        for path in &paths[start..] {
            let Some(p) = self.doc.para(story, path) else { continue };
            let Some(nr) = self.doc.styles.resolve_para(&p.props, &self.doc.numbering).numbering.flatten() else { continue };
            if nr.num_id != old {
                continue;
            }
            if let Some(p) = self.doc.para_mut(story, path) {
                p.props.numbering = Some(Some(NumRef { num_id, level: nr.level }));
                p.touch();
            }
        }
    }

    /// Restarts the caret's list at `start` from its item on: a new instance of the same list
    /// with a start override, as Word records it.
    pub fn restart_numbering(&mut self, start: u32) -> bool {
        let Some((path, nr)) = self.caret_list_item() else { return false };
        let Some(num) = self.doc.numbering.num(nr.num_id).cloned() else { return false };
        self.checkpoint(EditKind::Other);
        let numbering = Arc::make_mut(&mut self.doc.numbering);
        let id = numbering.nums.iter().map(|n| n.id).max().map_or(1, |m| m + 1);
        let mut overrides: Vec<LevelOverride> = num.overrides.iter().filter(|o| o.ilvl != nr.level).cloned().collect();
        overrides.push(LevelOverride { ilvl: nr.level, start: Some(start), level: None });
        numbering.nums.push(Num { id, abstract_id: num.abstract_id, overrides });
        self.relist_from(&path, nr.num_id, id);
        true
    }

    /// Joins the caret's list, from its item on, to the nearest list of the same kind before it.
    pub fn continue_numbering(&mut self) -> bool {
        let Some((path, nr)) = self.caret_list_item() else { return false };
        let kind = self.doc.numbering.kind_of(nr.num_id);
        let story = self.sel.focus.story;
        let paths = self.doc.para_paths(story);
        let Some(here) = paths.iter().position(|p| *p == path) else { return false };
        let prev = paths[..here].iter().rev().find_map(|p| {
            let para = self.doc.para(story, p)?;
            let r = self.doc.styles.resolve_para(&para.props, &self.doc.numbering).numbering.flatten()?;
            (r.num_id != nr.num_id && self.doc.numbering.kind_of(r.num_id) == kind).then_some(r.num_id)
        });
        let Some(prev) = prev else { return false };
        self.checkpoint(EditKind::Other);
        self.relist_from(&path, nr.num_id, prev);
        true
    }

    /// Every bookmark in the body: its name and where it starts.
    pub fn bookmarks(&self) -> Vec<(Arc<str>, Pos)> {
        let mut out = Vec::new();
        for path in self.doc.para_paths(Story::Body) {
            let Some(p) = self.doc.para(Story::Body, &path) else { continue };
            for m in &p.markers {
                if let MarkerKind::BookmarkStart { name, .. } = &m.kind {
                    out.push((name.clone(), Pos { story: Story::Body, path: path.clone(), offset: m.at }));
                }
            }
        }
        out
    }

    /// Adds a bookmark around `a..b` (one paragraph's positions, or a point), named `prefix` and
    /// a number unused so far; returns its name.
    pub fn add_bookmark(&mut self, a: &Pos, b: &Pos, prefix: &str) -> Option<Arc<str>> {
        let existing = self.bookmarks();
        let mut ids = Vec::new();
        for story in self.doc.stories() {
            for path in self.doc.para_paths(story) {
                if let Some(p) = self.doc.para(story, &path) {
                    ids.extend(p.markers.iter().filter_map(|m| if let MarkerKind::BookmarkStart { id, .. } = m.kind { Some(id) } else { None }));
                }
            }
        }
        let id = ids.into_iter().max().map_or(0, |m| m + 1);
        let name: Arc<str> = (1..).map(|n| format!("{prefix}{n}")).find(|n| !existing.iter().any(|(e, _)| &**e == n))?.into();
        self.checkpoint(EditKind::Other);
        let b = if b.path == a.path && b.offset >= a.offset { b.clone() } else { a.clone() };
        let p = self.doc.para_mut(a.story, &a.path)?;
        p.markers.push(Marker { at: a.offset, kind: MarkerKind::BookmarkStart { id, name: name.clone() } });
        p.markers.push(Marker { at: b.offset, kind: MarkerKind::BookmarkEnd { id } });
        p.markers.sort_by_key(|m| m.at);
        p.touch();
        Some(name)
    }

    /// Removes the bookmark called `name` (both its ends).
    pub fn remove_bookmark(&mut self, name: &str) {
        let Some((_, pos)) = self.bookmarks().into_iter().find(|(n, _)| &**n == name) else { return };
        let Some(id) = self.doc.para(pos.story, &pos.path).and_then(|p| p.markers.iter().find_map(|m| match &m.kind {
            MarkerKind::BookmarkStart { id, name: n } if &**n == name => Some(*id),
            _ => None,
        })) else {
            return;
        };
        self.checkpoint(EditKind::Other);
        for story in self.doc.stories() {
            for path in self.doc.para_paths(story) {
                let hit = self.doc.para(story, &path).is_some_and(|p| p.markers.iter().any(|m| matches!(m.kind, MarkerKind::BookmarkStart { id: i, .. } | MarkerKind::BookmarkEnd { id: i } if i == id)));
                if hit && let Some(p) = self.doc.para_mut(story, &path) {
                    p.markers.retain(|m| !matches!(m.kind, MarkerKind::BookmarkStart { id: i, .. } | MarkerKind::BookmarkEnd { id: i } if i == id));
                    p.touch();
                }
            }
        }
    }

    /// Comments on the selection; returns the new comment's id.
    pub fn add_comment(&mut self, author: &str, initials: &str, date: &str, text: &str) -> Option<u32> {
        if self.sel.is_collapsed() || self.sel.anchor.story != self.sel.focus.story {
            return None;
        }
        let (a, b) = (self.sel.start().clone(), self.sel.end().clone());
        let id = self.next_comment_id();
        self.checkpoint(EditKind::Other);
        if let Some(p) = self.doc.para_mut(a.story, &a.path) {
            p.markers.push(Marker { at: a.offset, kind: MarkerKind::CommentStart(id) });
            p.touch();
        }
        if let Some(p) = self.doc.para_mut(b.story, &b.path) {
            p.markers.push(Marker { at: b.offset, kind: MarkerKind::CommentEnd(id) });
            p.touch();
        }
        Arc::make_mut(&mut self.doc.comments).push(Comment {
            id,
            author: author.into(),
            initials: initials.into(),
            date: Some(date.into()),
            blocks: Self::comment_body(text),
            done: false,
            parent: None,
            para_id: None,
            durable_id: None,
            date_utc: None,
        });
        Some(id)
    }

    /// Replies in comment `parent`'s thread.
    pub fn reply_comment(&mut self, parent: u32, author: &str, initials: &str, date: &str, text: &str) -> u32 {
        let id = self.next_comment_id();
        self.checkpoint(EditKind::Other);
        Arc::make_mut(&mut self.doc.comments).push(Comment {
            id,
            author: author.into(),
            initials: initials.into(),
            date: Some(date.into()),
            blocks: Self::comment_body(text),
            done: false,
            parent: Some(parent),
            para_id: None,
            durable_id: None,
            date_utc: None,
        });
        id
    }

    /// Marks a comment thread resolved (or open again).
    pub fn resolve_comment(&mut self, id: u32, done: bool) {
        self.checkpoint(EditKind::Other);
        for c in Arc::make_mut(&mut self.doc.comments).iter_mut() {
            if c.id == id || c.parent == Some(id) {
                c.done = done;
            }
        }
    }

    /// Replaces a comment's text.
    pub fn edit_comment(&mut self, id: u32, text: &str) {
        self.checkpoint(EditKind::Other);
        if let Some(c) = Arc::make_mut(&mut self.doc.comments).iter_mut().find(|c| c.id == id) {
            c.blocks = Self::comment_body(text);
        }
    }

    /// Deletes a comment (a thread's first comment takes its replies), its range marks and
    /// reference.
    pub fn delete_comment(&mut self, id: u32) {
        self.checkpoint(EditKind::Other);
        let ids: Vec<u32> = self.doc.comments.iter().filter(|c| c.id == id || c.parent == Some(id)).map(|c| c.id).collect();
        Arc::make_mut(&mut self.doc.comments).retain(|c| !ids.contains(&c.id));
        let caret = self.sel.focus.clone();
        for story in self.doc.stories() {
            for path in self.doc.para_paths(story) {
                let has = self.doc.para(story, &path).is_some_and(|p| {
                    p.markers.iter().any(|m| matches!(m.kind, MarkerKind::CommentStart(i) | MarkerKind::CommentEnd(i) if ids.contains(&i)))
                        || p.objects.iter().any(|o| matches!(o, Inline::CommentRef(i) if ids.contains(i)))
                });
                if !has {
                    continue;
                }
                // References are object characters: remove them from the end so offsets hold.
                let refs: Vec<usize> = self.doc.para(story, &path).map(|p| {
                    p.text.match_indices(OBJ).zip(p.objects.iter()).filter(|(_, o)| matches!(o, Inline::CommentRef(i) if ids.contains(i))).map(|((off, _), _)| off).collect()
                }).unwrap_or_default();
                for off in refs.into_iter().rev() {
                    let a = Pos::new(story, path.clone(), off);
                    let b = Pos::new(story, path.clone(), off + OBJ.len_utf8());
                    self.doc.delete_range(&a, &b);
                }
                if let Some(p) = self.doc.para_mut(story, &path) {
                    p.markers.retain(|m| !matches!(m.kind, MarkerKind::CommentStart(i) | MarkerKind::CommentEnd(i) if ids.contains(&i)));
                    p.touch();
                }
            }
        }
        self.sel = Selection::caret(self.doc.clamp(&caret));
    }

    /// The image the selection is exactly, and where its object character is.
    pub fn selected_image(&self) -> Option<(Pos, &Image)> {
        if self.sel.is_collapsed() {
            return None;
        }
        let (a, b) = (self.sel.start(), self.sel.end());
        if !a.same_para(b) || b.off() != a.off() + OBJ.len_utf8() {
            return None;
        }
        let p = self.doc.para_at(a)?;
        if !p.text.is_char_boundary(a.off()) {
            return None;
        }
        match p.objects.get(p.object_index(a.off())?)? {
            Inline::Image(img) => Some((a.clone(), img)),
            _ => None,
        }
    }

    /// The shape/chart drawing the selection is exactly, and where its object character is.
    pub fn selected_shape(&self) -> Option<(Pos, &Arc<Drawing>)> {
        if self.sel.is_collapsed() {
            return None;
        }
        let (a, b) = (self.sel.start(), self.sel.end());
        if !a.same_para(b) || b.off() != a.off() + OBJ.len_utf8() {
            return None;
        }
        let p = self.doc.para_at(a)?;
        if !p.text.is_char_boundary(a.off()) {
            return None;
        }
        match p.objects.get(p.object_index(a.off())?)? {
            Inline::Shape(d) => Some((a.clone(), d)),
            _ => None,
        }
    }

    /// Selects the image whose object character is at `at`.
    pub fn select_object(&mut self, at: &Pos) {
        self.sel = Selection { anchor: at.clone(), focus: at.at(at.off() + OBJ.len_utf8()) };
        self.pending = None;
        self.break_group();
    }

    pub fn select_all(&mut self) {
        self.break_group();
        let story = self.sel.focus.story;
        self.sel = Selection { anchor: self.doc.story_start(story), focus: self.doc.story_end(story) };
    }

    fn active_matches(&self) -> Option<&Arc<[Selection]>> {
        self.matches.as_ref().filter(|ranges| ranges.first() == Some(&self.sel))
    }

    pub fn selections(&self) -> &[Selection] {
        self.active_matches().map_or_else(|| std::slice::from_ref(&self.sel), |r| r.as_ref())
    }

    /// Match the appearance of the first selected character across this story.
    /// Links, language tags and revision metadata can split visually identical runs.
    pub fn select_matching_text(&mut self) -> usize {
        let styles = &self.doc.styles;
        let appearance = |p: &Paragraph, props: &CharProps| {
            let mut c = styles.resolve_char(styles.para_style_id(&p.props), props);
            c.style = None;
            c.link = None;
            c.toc_link = false;
            c.lang = None;
            c.cs_lang = None;
            c.east_asian_lang = None;
            c.rev = None;
            c.mark_move = None;
            c.format_change = None;
            c.color = c.color.map(Color::plain);
            c.underline_color = c.underline_color.map(Color::plain);
            c.extra = Default::default();
            c.bold = c.bold.filter(|b| *b);
            c.italic = c.italic.filter(|b| *b);
            c.strike = c.strike.filter(|b| *b);
            c.underline = c.underline.filter(|u| *u != Underline::None);
            c.vert_align = c.vert_align.filter(|v| *v != VertAlign::Baseline);
            c
        };
        let at = self.sel.start();
        let Some(p) = self.doc.para_at(at) else { return 0 };
        let Some(i) = p.run_at(at.off(), self.sel.is_collapsed()) else { return 0 };
        let target = appearance(p, &p.runs[i].props);
        let mut ranges: Vec<Selection> = Vec::new();
        for path in self.doc.para_paths(at.story) {
            let Some(p) = self.doc.para(at.story, &path) else { continue };
            for (i, run) in p.runs.iter().enumerate() {
                if appearance(p, &run.props) != target { continue; }
                let r = p.run_range(i);
                let mut start = r.start;
                for part in p.text[r].split(OBJ) {
                    if !part.is_empty() {
                        let anchor = Pos::new(at.story, path.clone(), start);
                        let focus = anchor.at(start + part.len());
                        if let Some(last) = ranges.last_mut() && last.focus == anchor {
                            last.focus = focus;
                        } else {
                            ranges.push(Selection { anchor, focus });
                        }
                    }
                    start += part.len() + OBJ.len_utf8();
                }
            }
        }
        let n = ranges.len();
        if let Some(first) = ranges.first() {
            self.break_group();
            self.pending = None;
            self.sel = first.clone();
            if n > 1 { self.matches = Some(ranges.into()); }
        }
        n
    }

    /// The position one grapheme left/right of `p`, crossing paragraph boundaries.
    pub fn step(&self, p: &Pos, forward: bool, word: bool) -> Pos {
        let Some(para) = self.doc.para_at(p) else { return p.clone() };
        let text = &para.text;
        let off = p.off().min(text.len());
        if forward {
            if off >= text.len() {
                return match self.doc.next_para(p.story, &p.path) {
                    Some(path) => Pos { story: p.story, path, offset: 0 },
                    None => p.clone(),
                };
            }
            let next = if word { next_word_end(text, off) } else { next_grapheme(text, off) };
            p.at(next)
        } else {
            if off == 0 {
                return match self.doc.prev_para(p.story, &p.path) {
                    Some(path) => {
                        let len = self.doc.para(p.story, &path).map_or(0, |q| q.len());
                        Pos { story: p.story, path, offset: len as u32 }
                    }
                    None => p.clone(),
                };
            }
            let prev = if word { prev_word_start(text, off) } else { prev_grapheme(text, off) };
            p.at(prev)
        }
    }

    pub fn move_horizontal(&mut self, forward: bool, word: bool, extend: bool) {
        if !extend && !self.sel.is_collapsed() && !word {
            let p = if forward { self.sel.end().clone() } else { self.sel.start().clone() };
            self.move_to(p, false);
            return;
        }
        let p = self.step(&self.sel.focus, forward, word);
        self.move_to(p, extend);
    }

    /// Selects the word around `p` (double-click).
    pub fn select_word(&mut self, p: &Pos) {
        self.break_group();
        let Some(para) = self.doc.para_at(p) else { return };
        let off = p.off().min(para.len());
        let mut a = 0;
        let mut b = para.len();
        for (i, w) in para.text.split_word_bound_indices() {
            if i <= off && off <= i + w.len() {
                if w.trim().is_empty() && off == i + w.len() {
                    continue;
                }
                a = i;
                b = i + w.len();
                if off < i + w.len() {
                    break;
                }
            }
        }
        // A field's edge ends a word.
        for e in para.markers.iter().filter(|m| m.is_field_edge()).map(|m| m.at as usize) {
            if e <= off { a = a.max(e) } else { b = b.min(e) }
        }
        self.sel = Selection { anchor: p.at(a), focus: p.at(b.max(a)) };
    }

    /// Selects the paragraph around `p` (triple-click).
    pub fn select_paragraph(&mut self, p: &Pos) {
        self.break_group();
        let len = self.doc.para_at(p).map_or(0, |q| q.len());
        self.sel = Selection { anchor: p.at(0), focus: p.at(len) };
    }

    // ---- typing -----------------------------------------------------------------------------

    /// Formatting at the caret (what the toolbar shows and typing uses).
    pub fn caret_props(&self) -> Arc<CharProps> {
        let p = &self.sel.focus;
        let base = self.doc.para_at(p).map(|para| {
            let at = if self.sel.is_collapsed() { p.off() } else { self.sel.start().off() + 1 };
            let at = at.min(para.len());
            let props = para.props_at(at);
            // Links don't extend past their end when typing.
            if self.sel.is_collapsed() && props.link.is_some() {
                let ends_here = para.run_at(at, true).is_some_and(|i| para.run_range(i).end == at);
                if ends_here {
                    return Arc::new(props.without_link());
                }
            }
            // Typing never continues a tracked change (suggesting mode marks its own).
            if props.rev.is_some() {
                return Arc::new(CharProps { rev: None, ..(*props).clone() });
            }
            props
        });
        let base = base.map(without_symbol).unwrap_or_default();
        match &self.pending {
            Some(pend) => {
                let mut c = (*base).clone();
                c.merge_from(pend);
                Arc::new(c)
            }
            None => base,
        }
    }

    /// Remove later matches backwards so all earlier byte offsets remain valid.
    /// The normal replacement path handles the first range.
    fn checkpoint_replacement(&mut self, kind: EditKind) {
        let matches = self.active_matches().cloned();
        self.checkpoint(kind);
        if let Some(ranges) = matches {
            for r in ranges[1..].iter().rev() {
                if self.suggesting.is_some() {
                    self.suggest_delete(r.start(), r.end());
                } else {
                    self.doc.delete_range(r.start(), r.end());
                }
            }
        }
    }

    /// Deletes the selection if any (in suggesting mode, marks it deleted); returns the caret.
    fn delete_selection(&mut self) -> Pos {
        if self.sel.is_collapsed() {
            return self.sel.focus.clone();
        }
        self.select_whole_fields();
        let (a, b) = (self.sel.start().clone(), self.sel.end().clone());
        let p = if self.suggesting.is_some() {
            self.suggest_delete(&a, &b);
            a
        } else {
            self.doc.delete_range(&a, &b)
        };
        self.sel = Selection::caret(p.clone());
        p
    }

    /// Where replacement text goes: the selection deleted (or, suggesting, after it struck out).
    fn replace_point(&mut self) -> Pos {
        if self.suggesting.is_some() && !self.sel.is_collapsed() {
            self.select_whole_fields();
            let (a, b) = (self.sel.start().clone(), self.sel.end().clone());
            return self.suggest_delete(&a, &b);
        }
        self.delete_selection()
    }

    /// Holds the fields that the selected text is the result of, while it's replaced.
    fn hold_fields(&mut self) -> Option<Held> {
        if self.suggesting.is_some() { None } else { self.doc.hold_fields(self.sel.start(), self.sel.end()) }
    }

    pub fn type_text(&mut self, text: &str) {
        let mut props = self.caret_props();
        self.checkpoint_replacement(EditKind::Typing);
        let held = self.hold_fields();
        let p = self.replace_point();
        // Letters set the direction of what's typed, as switching keyboards does in Word.
        if let Some(rtl) = text.chars().find(|c| c.is_alphabetic()).map(|c| matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF))
            && rtl != props.rtl.unwrap_or(false)
        {
            let mut c = (*props).clone();
            c.rtl = rtl.then_some(true);
            props = Arc::new(c);
        }
        if self.suggesting.is_some() {
            let mut c = (*props).clone();
            c.rev = self.insertion_at(&p);
            props = Arc::new(c);
        }
        let p = self.doc.insert_text(&p, text, &props);
        self.doc.put_back(held, &p);
        self.sel = Selection::caret(p);
        self.pending = None;
    }

    pub fn paste_plain(&mut self, text: &str) {
        let props = self.caret_props();
        self.checkpoint_replacement(EditKind::Other);
        let held = self.hold_fields();
        let a = self.replace_point();
        let p = self.doc.insert_plain(&a, text, &props);
        self.doc.put_back(held, &p);
        if self.suggesting.is_some() {
            self.mark_inserted(&a, &p);
        }
        self.sel = Selection::caret(p);
    }

    /// Pastes blocks (from rich clipboard content): the first and last merge into the
    /// paragraphs around the caret.
    pub fn paste_blocks(&mut self, blocks: Vec<Block>) {
        if !blocks.is_empty() {
            self.paste_blocks_as(false, |_| blocks);
        }
    }

    /// The same for blocks from another document, which bring their bookmarks and what the document
    /// lacks, such as styles.
    pub fn paste_with(&mut self, bring: impl FnOnce(&mut Document) -> Vec<Block>) {
        self.paste_blocks_as(true, bring);
    }

    fn paste_blocks_as(&mut self, bookmarks: bool, bring: impl FnOnce(&mut Document) -> Vec<Block>) {
        // A drag moves the originals through paste_blocks_inner; only clipboard
        // copies need fresh drawing IDs.
        fn prepare(blocks: &mut [Block]) {
            for b in blocks {
                match b {
                    Block::Para(p) if !p.objects.is_empty() => {
                        for obj in &mut Arc::make_mut(p).objects {
                            obj.prepare_paste();
                        }
                    }
                    Block::Table(t) => {
                        for row in &mut Arc::make_mut(t).rows {
                            for cell in &mut row.cells {
                                prepare(&mut cell.blocks);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        self.checkpoint_replacement(EditKind::Other);
        let mut blocks = bring(&mut self.doc);
        prepare(&mut blocks);
        self.paste_blocks_inner(blocks, bookmarks);
    }

    fn paste_blocks_inner(&mut self, blocks: Vec<Block>, bookmarks: bool) {
        let held = self.hold_fields();
        let mut p = self.replace_point();
        let start = p.clone();
        let n = blocks.len();
        let whole = whole_markers(&blocks, bookmarks);
        let mut after_table = false;
        // The last paragraph pasted, if nothing stands before it. Once it's ended it's a whole one, with
        // its own formatting, and what was there goes on with the old.
        let mut whole_one: Option<Arc<Paragraph>> = None;
        for (i, b) in blocks.into_iter().enumerate() {
            // (A table is followed by a paragraph already.)
            let split = !std::mem::replace(&mut after_table, matches!(b, Block::Table(_))) && i > 0;
            if split {
                let ended = p.clone();
                p = self.doc.split_paragraph(&p, false);
                if let Some(src) = whole_one.take()
                    && let Some(dst) = self.doc.para_mut(ended.story, &ended.path)
                {
                    (dst.props, dst.mark) = (src.props.clone(), src.mark.clone());
                }
            }
            match b {
                Block::Para(src) => {
                    whole_one = Some(src.clone()).filter(|_| p.offset == 0);
                    if i > 0 {
                        // A pasted whole paragraph brings its paragraph formatting.
                        if let Some(dst) = self.doc.para_mut(p.story, &p.path)
                            && dst.is_empty()
                        {
                            dst.props = src.props.clone();
                        }
                    } else if let Some(dst) = self.doc.para_at(&p)
                        && dst.is_empty()
                        && n > 1
                        && let Some(dst) = self.doc.para_mut(p.story, &p.path)
                    {
                        dst.props = src.props.clone();
                    }
                    let (from, index) = (p.clone(), self.doc.para_mut(p.story, &p.path).map_or(0, |dst| dst.markers_up_to(p.off())));
                    // Insert runs and objects one by one so formatting comes along.
                    let mut obj = 0;
                    for (ri, run) in src.runs.iter().enumerate() {
                        let r = src.run_range(ri);
                        let mut seg_start = r.start;
                        for (ci, ch) in src.text[r.clone()].char_indices() {
                            if ch == OBJ {
                                let at = r.start + ci;
                                p = self.doc.insert_text(&p, &src.text[seg_start..at], &run.props);
                                if let Some(o) = src.objects.get(obj) {
                                    p = self.doc.insert_inline(&p, o.clone(), &run.props);
                                }
                                obj += 1;
                                seg_start = at + OBJ.len_utf8();
                            }
                        }
                        p = self.doc.insert_text(&p, &src.text[seg_start..r.end], &run.props);
                    }
                    if !whole[i].is_empty()
                        && let Some(dst) = self.doc.para_mut(p.story, &p.path)
                    {
                        dst.markers.splice(index..index, whole[i].iter().map(|m| Marker { at: from.offset + m.at, kind: m.kind.clone() }));
                    }
                }
                Block::Table(t) => {
                    let mut table = [Block::Table(t)];
                    without_marks(&mut table, bookmarks);
                    let [table] = table;
                    p = self.doc.insert_block(&p, table);
                    // Leave the caret after the table.
                    if let Some((tp, _, _)) = Document::enclosing_table(&p.path) {
                        let mut after = tp.clone();
                        *after.last_mut().unwrap() += 1;
                        p = Pos { story: p.story, path: after, offset: 0 };
                    }
                }
            }
        }
        let p = self.doc.clamp(&p);
        self.doc.put_back(held, &p);
        if self.suggesting.is_some() {
            self.mark_inserted(&start, &p);
        }
        self.sel = Selection::caret(p);
    }

    pub fn enter(&mut self) {
        self.checkpoint_replacement(EditKind::Other);
        let p = self.delete_selection();
        // Enter on an empty list item leaves the list instead.
        if let Some(para) = self.doc.para_at(&p)
            && para.is_empty()
            && matches!(para.props.numbering, Some(Some(_)))
        {
            self.doc.format_paras(&p, &p, &|pp| {
                pp.numbering = None;
                pp.indent_left = None;
                pp.indent_first = None;
            });
            return;
        }
        let p = self.doc.split_paragraph(&p, true);
        // Suggesting: the new paragraph break is a suggested insertion.
        if self.suggesting.is_some() {
            let mut prev = p.path.clone();
            if let Some(l) = prev.last_mut()
                && *l > 0
            {
                *l -= 1;
                let id = self.next_change_id();
                let rev = self.suggestion(RevKind::Insert, id);
                if let Some(pm) = self.doc.para_mut(p.story, &prev) {
                    let mut m = (*pm.mark).clone();
                    m.rev = rev;
                    pm.mark = Arc::new(m);
                    pm.touch();
                }
            }
        }
        self.sel = Selection::caret(p);
    }

    pub fn line_break(&mut self) {
        self.type_text("\n");
    }

    pub fn page_break(&mut self) {
        self.insert_break(PAGE_BREAK);
    }

    /// Ends the column here: the text after it starts at the top of the next column.
    pub fn column_break(&mut self) {
        self.insert_break(COLUMN_BREAK);
    }

    fn insert_break(&mut self, brk: char) {
        self.checkpoint_replacement(EditKind::Other);
        let p = self.delete_selection();
        let props = self.caret_props();
        let mut p = self.doc.insert_text(&p, &brk.to_string(), &props);
        // A paragraph mark after a column break takes a line in the next column, so the text goes on
        // in the same paragraph (as Word's command has it).
        if brk != COLUMN_BREAK {
            p = self.doc.split_paragraph(&p, false);
        }
        self.sel = Selection::caret(p);
    }

    pub fn backspace(&mut self, word: bool) {
        if !self.sel.is_collapsed() {
            self.checkpoint_replacement(EditKind::Delete);
            self.delete_selection();
            return;
        }
        let p = self.sel.focus.clone();
        if p.off() == 0 {
            let Some(para) = self.doc.para_at(&p) else { return };
            // At the start of a list item or indented paragraph, Backspace first outdents.
            if let Some(Some(_)) = para.props.numbering {
                self.checkpoint(EditKind::Other);
                self.doc.format_paras(&p, &p, &|pp| {
                    pp.numbering = Some(None);
                    pp.indent_first = Some(0);
                });
                return;
            }
            if para.props.indent_left.is_some_and(|l| l > 0) || para.props.indent_first.is_some_and(|f| f > 0) {
                self.checkpoint(EditKind::Other);
                self.doc.format_paras(&p, &p, &|pp| {
                    pp.indent_left = None;
                    pp.indent_first = None;
                });
                return;
            }
            // Suggesting: the previous paragraph's break is marked deleted.
            if self.suggesting.is_some() {
                self.checkpoint(EditKind::Delete);
                if let Some(q) = self.suggest_delete_mark_before(&p) {
                    self.sel = Selection::caret(q);
                }
                return;
            }
            // Join with the previous paragraph if it's a sibling paragraph.
            let mut prev = p.path.clone();
            let last = *prev.last().unwrap();
            if last == 0 {
                return;
            }
            *prev.last_mut().unwrap() = last - 1;
            match self.doc.para(p.story, &prev) {
                Some(_) => {
                    self.checkpoint(EditKind::Delete);
                    if let Some(j) = self.doc.join_with_next(p.story, &prev, true) {
                        self.sel = Selection::caret(j);
                    }
                }
                None => {
                    // A table before: move into its last cell.
                    if let Some(path) = self.doc.prev_para(p.story, &p.path) {
                        let len = self.doc.para(p.story, &path).map_or(0, |q| q.len());
                        self.move_to(Pos { story: p.story, path, offset: len as u32 }, false);
                    }
                }
            }
            return;
        }
        // A field is selected first, as in Word.
        if let Some((start, _)) = self.field_beside(&p, true) {
            self.sel.anchor = p.at(start);
            self.break_group();
            return;
        }
        let from = self.outside_fields(&p, self.step(&p, false, word));
        self.checkpoint(EditKind::Delete);
        let q = if self.suggesting.is_some() {
            self.suggest_delete(&from, &p);
            from
        } else {
            self.doc.delete_range(&from, &p)
        };
        self.sel = Selection::caret(q);
    }

    /// The outermost field that ends (or starts) at `p`.
    fn field_beside(&self, p: &Pos, ends: bool) -> Option<(usize, usize)> {
        let fields = self.doc.para_at(p)?.fields();
        let f = fields.iter().rfind(|f| f.start < f.end && p.off() == if ends { f.end } else { f.start })?;
        Some((f.start, f.end))
    }

    /// `to`, or the edge of a field between `from` and it.
    fn outside_fields(&self, from: &Pos, to: Pos) -> Pos {
        let Some(p) = self.doc.para_at(from).filter(|_| from.same_para(&to)) else { return to };
        let (a, b) = (from.off().min(to.off()), from.off().max(to.off()));
        if !p.crosses_field(a, b) {
            return to;
        }
        let edges = p.fields().into_iter().flat_map(|f| [f.start, f.end]).filter(|e| a < *e && *e < b);
        let nearest = if to < *from { edges.max() } else { edges.min() };
        nearest.map_or(to, |e| from.at(e))
    }

    pub fn delete_forward(&mut self, word: bool) {
        if !self.sel.is_collapsed() {
            self.checkpoint_replacement(EditKind::Delete);
            self.delete_selection();
            return;
        }
        let p = self.sel.focus.clone();
        let Some(para) = self.doc.para_at(&p) else { return };
        if p.off() >= para.len() {
            self.checkpoint(EditKind::Delete);
            if self.suggesting.is_some() {
                if let Some(next) = self.doc.next_para(p.story, &p.path).filter(|n| n.len() == p.path.len()) {
                    let n = Pos { story: p.story, path: next, offset: 0 };
                    self.suggest_delete_mark_before(&n);
                    self.sel = Selection::caret(n);
                }
                return;
            }
            if let Some(j) = self.doc.join_with_next(p.story, &p.path, false) {
                self.sel = Selection::caret(j);
            }
            return;
        }
        let to = self.field_beside(&p, false).map_or_else(|| self.outside_fields(&p, self.step(&p, true, word)), |(_, end)| p.at(end));
        self.checkpoint(EditKind::Delete);
        let q = if self.suggesting.is_some() { self.suggest_delete(&p, &to) } else { self.doc.delete_range(&p, &to) };
        self.sel = Selection::caret(q);
    }

    // ---- formatting -------------------------------------------------------------------------

    /// One undo step for all ranges. Paragraph commands visit each paragraph once.
    fn format_each(&mut self, paragraphs: bool, apply: impl FnMut(&mut Self, Pos, Pos)) {
        let matches = self.active_matches().cloned();
        self.checkpoint(EditKind::Other);
        self.apply_ranges(matches, paragraphs, apply);
    }

    fn apply_ranges(&mut self, matches: Option<Arc<[Selection]>>, paragraphs: bool, mut apply: impl FnMut(&mut Self, Pos, Pos)) {
        if let Some(ranges) = &matches {
            for (i, r) in ranges.iter().enumerate() {
                if paragraphs && i > 0 && ranges[i - 1].start().same_para(r.start()) { continue; }
                apply(self, r.start().clone(), r.end().clone());
            }
        } else {
            apply(self, self.sel.start().clone(), self.sel.end().clone());
        }
        self.matches = matches;
    }

    /// Applies a character format to the selection, or arms it for typing when collapsed.
    pub fn format(&mut self, f: impl Fn(&mut CharProps)) {
        if self.sel.is_collapsed() {
            let mut pend = self.pending.take().unwrap_or_default();
            // Compute against the caret's current formatting so toggles flip correctly.
            f(&mut pend);
            self.pending = Some(pend);
            return;
        }
        self.format_each(false, |ed, a, b| ed.format_range(a, b, &f));
    }

    fn format_range(&mut self, a: Pos, b: Pos, f: &dyn Fn(&mut CharProps)) {
        let rev = if self.suggesting.is_some() {
            let id = self.next_change_id();
            self.suggestion(RevKind::Format, id)
        } else {
            None
        };
        if let Some(rev) = rev {
            self.doc.format_chars(&a, &b, &|c| {
                let mut prev = c.clone();
                prev.format_change = None;
                prev.rev = None;
                f(c);
                if c.format_change.is_none() {
                    c.format_change = Some(Arc::new(CharFormatChange { rev: rev.clone(), prev: Arc::new(prev) }));
                }
            });
        } else {
            self.doc.format_chars(&a, &b, f);
        }
    }

    /// Resolved formatting at the caret (style chain applied).
    pub fn resolved_caret(&self) -> CharProps {
        let para_style = self.doc.para_at(&self.sel.focus).and_then(|p| self.doc.styles.para_style_id(&p.props).map(str::to_owned));
        self.doc.styles.resolve_char(para_style.as_deref(), &self.caret_props())
    }

    pub fn toggle_bold(&mut self) {
        let on = !self.resolved_caret().bold.unwrap_or(false);
        self.format(move |c| (c.bold, c.cs_bold) = (Some(on), Some(on)));
    }

    pub fn toggle_italic(&mut self) {
        let on = !self.resolved_caret().italic.unwrap_or(false);
        self.format(move |c| (c.italic, c.cs_italic) = (Some(on), Some(on)));
    }

    pub fn toggle_underline(&mut self) {
        let on = self.resolved_caret().underline.is_none_or(|u| u == Underline::None);
        self.format(move |c| c.underline = Some(if on { Underline::Single } else { Underline::None }));
    }

    pub fn toggle_strike(&mut self) {
        let on = !self.resolved_caret().strike.unwrap_or(false);
        self.format(move |c| c.strike = Some(on));
    }

    pub fn toggle_vert(&mut self, v: VertAlign) {
        let cur = self.resolved_caret().vert_align.unwrap_or_default();
        let to = if cur == v { VertAlign::Baseline } else { v };
        self.format(move |c| c.vert_align = Some(to));
    }

    /// Text of East Asian and of complex scripts only takes a font that is for those, else it keeps
    /// its own (measured in Word).
    pub fn set_font(&mut self, name: &str, (east_asian, complex): (bool, bool)) {
        let f = Some(FontRef::Name(name.into()));
        self.format(move |c| {
            (c.fonts.ascii, c.fonts.h_ansi) = (f.clone(), f.clone());
            if east_asian {
                c.fonts.east_asia = f.clone();
            }
            if complex {
                c.fonts.cs = f.clone();
            }
        });
    }

    pub fn set_size(&mut self, pt: f32) {
        let hp = crate::units::pt_to_half_pt(pt.clamp(1.0, 400.0));
        self.format(move |c| (c.size, c.cs_size) = (Some(hp), Some(hp)));
    }

    /// Grows/shrinks font size to the next step (Ctrl+Shift+. / ,).
    pub fn step_size(&mut self, up: bool) {
        const STEPS: &[f32] = &[8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 18.0, 24.0, 30.0, 36.0, 48.0, 60.0, 72.0, 96.0];
        let cur = self.resolved_caret().size.map_or(11.0, crate::units::half_pt_to_pt);
        let next = if up {
            STEPS.iter().copied().find(|&s| s > cur + 0.01).unwrap_or(cur + 12.0)
        } else {
            STEPS.iter().rev().copied().find(|&s| s < cur - 0.01).unwrap_or((cur - 1.0).max(1.0))
        };
        self.set_size(next);
    }

    pub fn set_color(&mut self, c: Option<Rgb>) {
        self.format(move |p| p.color = Some(c.map_or(Color::Auto, Color::Rgb)));
    }

    pub fn set_highlight(&mut self, c: Option<Rgb>) {
        self.format(move |p| {
            p.highlight = Some(c.map_or(Highlight::None, Highlight::Rgb));
            if c.is_none() {
                p.shading = None;
            }
        });
    }

    pub fn set_link(&mut self, url: Option<&str>) {
        let url: Option<Arc<str>> = url.map(Into::into);
        let styles = self.doc.styles.clone();
        let has_style = styles.get("Hyperlink").is_some();
        self.format(move |p| {
            p.link = url.clone();
            if has_style {
                p.style = url.as_ref().map(|_| "Hyperlink".into());
            }
            if url.is_none() {
                p.underline = None;
                p.color = None;
            }
        });
    }

    /// Clears direct character formatting (Ctrl+\), keeping links.
    pub fn clear_formatting(&mut self) {
        if self.sel.is_collapsed() {
            self.pending = Some(CharProps::default());
            return;
        }
        let multi = self.active_matches().is_some();
        self.format_each(false, |ed, a, b| {
            ed.doc.format_chars(&a, &b, &|c| {
                c.take_format(&CharProps { style: c.link.as_ref().map(|_| "Hyperlink".into()), ..Default::default() });
            });
            if !multi {
                ed.doc.format_paras(&a, &b, &|p| {
                    let keep = (p.style.clone(), p.numbering);
                    *p = ParaProps { style: keep.0, numbering: keep.1, ..Default::default() };
                });
            }
        });
    }

    pub fn format_para(&mut self, f: impl Fn(&mut ParaProps)) {
        self.format_each(true, |ed, a, b| ed.format_para_range(a, b, &f));
    }

    fn format_para_range(&mut self, a: Pos, b: Pos, f: &dyn Fn(&mut ParaProps)) {
        let rev = if self.suggesting.is_some() {
            let id = self.next_change_id();
            self.suggestion(RevKind::Format, id)
        } else {
            None
        };
        if let Some(rev) = rev {
            self.doc.format_paras(&a, &b, &|p| {
                let mut prev = p.clone();
                prev.format_change = None;
                f(p);
                if p.format_change.is_none() {
                    p.format_change = Some(Arc::new(ParaFormatChange { rev: rev.clone(), prev: Arc::new(prev) }));
                }
            });
        } else {
            self.doc.format_paras(&a, &b, f);
        }
    }

    pub fn set_align(&mut self, a: Align) {
        self.format_para(move |p| p.align = Some(a));
    }

    pub fn set_line_spacing(&mut self, l: LineSpacing) {
        self.format_para(move |p| p.line = Some(l));
    }

    /// Paragraph style by id; clears direct paragraph-level size/colour the style should own.
    pub fn set_style(&mut self, id: &str) {
        self.format_each(true, |ed, a, b| ed.set_style_range(id, a, b));
    }

    fn set_style_range(&mut self, id: &str, a: Pos, b: Pos) {
        let id: Arc<str> = id.into();
        let is_default = self.doc.styles.get(&id).is_some_and(|s| s.is_default);
        let outline = self.doc.styles.get(&id).and_then(|s| s.para.outline_level);
        self.doc.format_paras(&a, &b, &|p| {
            p.style = if is_default { None } else { Some(id.clone()) };
            p.outline_level = outline;
        });
        // Text in a restyled paragraph loses direct size, colour and weight, as Google Docs does.
        let paths = self.doc.paras_in(&a, &b);
        for path in paths {
            if let Some(p) = self.doc.para_mut(a.story, &path) {
                let len = p.len();
                p.format_range(0, len, &|c| {
                    (c.size, c.cs_size) = (None, None);
                    (c.bold, c.cs_bold) = (None, None);
                    (c.italic, c.cs_italic) = (None, None);
                    c.color = None;
                    c.fonts = Fonts::default();
                });
                p.mark = Arc::new(CharProps::default());
            }
        }
        self.pending = None;
    }

    /// Indents (or outdents) the selected paragraphs: list items change level; other
    /// paragraphs move their left indent by half an inch.
    pub fn indent(&mut self, more: bool) {
        let numbering = self.doc.numbering.clone();
        self.format_para(move |p| match p.numbering {
            Some(Some(nr)) => {
                let lvl = if more { nr.level.saturating_add(1).min(8) } else { nr.level.saturating_sub(1) };
                p.numbering = Some(Some(NumRef { num_id: nr.num_id, level: lvl }));
                // Let the level's indents apply.
                p.indent_left = None;
                p.indent_first = None;
                let _ = &numbering;
            }
            _ => {
                let cur = p.indent_left.unwrap_or(0);
                let next = if more { (cur / 720 + 1) * 720 } else { ((cur - 1).max(0) / 720) * 720 };
                p.indent_left = Some(next.max(0));
            }
        });
    }

    /// Toggles a list of `kind` on the selected paragraphs, continuing the list just before
    /// them when it's the same kind.
    /// Applies a list style: restyles the list the caret is in (if it's of `kind`), else makes
    /// the selected paragraphs a new list in that style.
    pub fn apply_list_preset(&mut self, kind: ListKind, preset: u8) {
        let levels = crate::numbering::Numbering::preset_levels(kind, preset);
        let a = self.sel.start().clone();
        let current = self.doc.para_at(&a).and_then(|p| self.doc.styles.resolve_para(&p.props, &self.doc.numbering).numbering.flatten());
        let matches = self.active_matches().cloned();
        self.checkpoint(EditKind::Other);
        if let Some(nr) = current
            && matches.is_none()
            && self.doc.numbering.kind_of(nr.num_id) == Some(kind)
        {
            Arc::make_mut(&mut self.doc.numbering).set_levels(nr.num_id, levels);
            self.doc.styles_changed();
            return;
        }
        let num_id = Arc::make_mut(&mut self.doc.numbering).add_levels(levels);
        self.doc.styles_changed();
        self.apply_list_ranges(matches, num_id);
    }

    pub fn toggle_list(&mut self, kind: ListKind) {
        let a = self.sel.start().clone();
        let current = self.doc.para_at(&a).and_then(|p| match p.props.numbering {
            Some(Some(nr)) => Some(nr),
            _ => None,
        });
        if let Some(nr) = current
            && self.doc.numbering.kind_of(nr.num_id) == Some(kind)
        {
            self.format_para(|p| {
                p.numbering = Some(None);
                p.indent_left = None;
                p.indent_first = None;
            });
            return;
        }
        // Continue the previous paragraph's list of the same kind.
        let prev_list = self.doc.prev_para(a.story, &a.path).and_then(|pp| self.doc.para(a.story, &pp)).and_then(|p| match p.props.numbering {
            Some(Some(nr)) if self.doc.numbering.kind_of(nr.num_id) == Some(kind) => Some(nr.num_id),
            _ => None,
        });
        let matches = self.active_matches().cloned();
        self.checkpoint(EditKind::Other);
        let num_id = match prev_list {
            Some(id) => id,
            None => {
                let id = Arc::make_mut(&mut self.doc.numbering).add_list(kind);
                self.doc.styles_changed();
                id
            }
        };
        self.apply_list_ranges(matches, num_id);
    }

    fn apply_list_ranges(&mut self, matches: Option<Arc<[Selection]>>, num_id: i32) {
        self.apply_ranges(matches, true, |ed, a, b| ed.doc.format_paras(&a, &b, &|p| {
            let level = match p.numbering {
                Some(Some(nr)) => nr.level,
                _ => 0,
            };
            p.numbering = Some(Some(NumRef { num_id, level }));
            p.indent_left = None;
            p.indent_first = None;
        }));
    }

    /// Toggles a checklist item's checked state (strikes through its text as Google Docs does).
    pub fn toggle_check(&mut self, path: &Path) {
        let story = self.sel.focus.story;
        let Some(p) = self.doc.para(story, path) else { return };
        let checked = !p.runs.is_empty() && p.runs.iter().all(|r| r.props.strike == Some(true));
        self.checkpoint(EditKind::Other);
        if let Some(p) = self.doc.para_mut(story, path) {
            let len = p.len();
            p.format_range(0, len, &|c| c.strike = Some(!checked));
        }
    }

    // ---- inserting --------------------------------------------------------------------------

    pub fn insert_table(&mut self, rows: usize, cols: usize) {
        self.checkpoint_replacement(EditKind::Other);
        let p = self.delete_selection();
        let p = self.doc.insert_table(&p, rows, cols);
        self.sel = Selection::caret(p);
    }

    pub fn insert_image(&mut self, media: Arc<str>, w_pt: f32, h_pt: f32) {
        self.checkpoint_replacement(EditKind::Other);
        let p = self.delete_selection();
        let img = Image {
            media,
            cx: crate::units::pt_to_emu(w_pt),
            cy: crate::units::pt_to_emu(h_pt),
            xfrm: [0, 0],
            effect: [0, 0, 0, 0],
            alt: None,
            crop: [0.0; 4],
            adjust: ImageAdjust::default(),
            anchor: None,
            source_xml: None,
        };
        let props = self.caret_props();
        let p = self.doc.insert_inline(&p, Inline::Image(img), &props);
        self.sel = Selection::caret(p);
    }

    pub fn insert_inline(&mut self, obj: Inline) {
        self.checkpoint_replacement(EditKind::Other);
        let p = self.delete_selection();
        let props = self.caret_props();
        let p = self.doc.insert_inline(&p, obj, &props);
        self.sel = Selection::caret(p);
    }

    /// Inserts a horizontal line: an empty paragraph with a bottom border.
    pub fn insert_horizontal_rule(&mut self) {
        self.checkpoint_replacement(EditKind::Other);
        let p = self.delete_selection();
        let p = if self.doc.para_at(&p).is_some_and(|q| q.is_empty()) { p } else { self.doc.split_paragraph(&p, false) };
        if let Some(para) = self.doc.para_mut(p.story, &p.path) {
            para.props.borders = Some(Borders {
                bottom: Some(Border { style: BorderStyle::Single, size: 6, space: 1, color: Color::Rgb(Rgb(0x888888)) }),
                ..Default::default()
            });
        }
        let p = self.doc.split_paragraph(&p.at(0), false);
        if let Some(para) = self.doc.para_mut(p.story, &p.path) {
            para.props.borders = None;
        }
        self.sel = Selection::caret(p);
    }

    /// The selected text as plain text.
    pub fn selected_text(&self) -> String {
        if let Some(ranges) = self.active_matches() {
            return ranges.iter().filter_map(|r| self.doc.para_at(r.start())?.text.get(r.start().off()..r.end().off())).collect::<Vec<_>>().join("\n");
        }
        if self.sel.is_collapsed() {
            return String::new();
        }
        let sel = self.with_whole_fields(&self.sel);
        let (a, b) = (sel.start(), sel.end());
        let mut out = String::new();
        for (i, path) in self.doc.paras_in(a, b).iter().enumerate() {
            let Some(p) = self.doc.para(a.story, path) else { continue };
            if i > 0 {
                out.push('\n');
            }
            let s = if *path == a.path { a.off().min(p.len()) } else { 0 };
            let e = if *path == b.path { b.off().min(p.len()) } else { p.len() };
            out.extend(p.text[s..e].chars().filter(|&c| c != OBJ));
        }
        out
    }

    /// The selection as blocks (for rich copy): partial first/last paragraphs trimmed.
    pub fn selected_blocks(&self) -> Vec<Block> {
        if self.sel.is_collapsed() {
            return Vec::new();
        }
        self.selections().iter().flat_map(|sel| self.blocks_in(sel)).collect()
    }

    fn blocks_in(&self, sel: &Selection) -> Vec<Block> {
        let sel = self.with_whole_fields(sel);
        let (a, b) = (sel.start(), sel.end());
        let mut out = Vec::new();
        // A table with everything in it selected, beside something else, is copied as one.
        let level = a.path.iter().zip(b.path.iter()).take_while(|(x, y)| x == y).count();
        let is_whole = |t: &Path| {
            let paths = self.doc.para_paths(a.story);
            let mut inside = paths.iter().filter(|p| p.starts_with(t));
            let first = inside.next();
            let at = |path: &Path, offset| Pos { story: a.story, path: path.clone(), offset };
            first.is_some_and(|first| {
                let last = inside.last().unwrap_or(first);
                *a <= at(first, 0) && *b >= at(last, self.doc.para(a.story, last).map_or(0, |p| p.len() as u32))
            })
        };
        let mut table: Option<(Path, bool)> = None;
        for path in self.doc.paras_in(a, b) {
            if level % 3 == 0 && path.len() > level + 1 {
                let t: Path = path[..=level].into();
                if table.as_ref().is_none_or(|x| x.0 != t) {
                    let whole = is_whole(&t);
                    if whole && let Some(copy) = self.doc.table(a.story, &t) {
                        let mut copy = [Block::Table(Arc::new(copy.clone()))];
                        without_marks(&mut copy, true);
                        out.extend(copy);
                    }
                    table = Some((t, whole));
                }
                if table.as_ref().is_some_and(|t| t.1) {
                    continue;
                }
            }
            let Some(p) = self.doc.para(a.story, &path) else { continue };
            let mut q = p.clone();
            let e = if path == b.path { b.off().min(q.len()) } else { q.len() };
            // (Splitting at the end would change the mark.)
            if e < q.len() {
                let _ = q.split_off(e);
            }
            let s = if path == a.path { a.off().min(q.len()) } else { 0 };
            let q = if s > 0 { q.split_off(s) } else { q };
            out.push(Block::para(Paragraph { section: None, sdt: None, ..q }));
        }
        out
    }

    /// Moves the currently selected range to `target` as a single undoable edit (drag-and-drop text).
    pub fn move_selection(&mut self, target: Pos) -> bool {
        if self.sel.is_collapsed() || self.active_matches().is_some() {
            return false;
        }
        let (start, end) = (self.sel.start().clone(), self.sel.end().clone());
        if target.story != start.story || (target >= start && target <= end) {
            return false;
        }
        let blocks = self.selected_blocks();
        if blocks.is_empty() {
            return false;
        }
        self.checkpoint(EditKind::Other);
        self.pending = None;
        if target < start {
            self.doc.delete_range(&start, &end);
            let dst = self.doc.clamp(&target);
            self.sel = Selection::caret(dst.clone());
            self.paste_blocks_inner(blocks, false);
            let new_end = self.sel.focus.clone();
            self.sel = Selection { anchor: dst, focus: new_end };
        } else {
            // Insert at `target` first so `[start, end]` coordinates remain untouched, then delete `[start, end]`.
            let dst = self.doc.clamp(&target);
            self.sel = Selection::caret(dst.clone());
            self.paste_blocks_inner(blocks, false);
            let pasted_end = self.sel.focus.clone();
            self.doc.delete_range(&start, &end);
            // Shift `dst..pasted_end` back to account for the deleted `[start, end]`.
            let shift = |mut pos: Pos| -> Pos {
                if pos.path == end.path {
                    let delta = pos.offset.saturating_sub(end.offset);
                    pos.path = start.path.clone();
                    pos.offset = start.offset + delta;
                } else if start.path.len() == 1 && end.path.len() == 1 && pos.path.len() == 1 && pos.path[0] > end.path[0] {
                    pos.path[0] -= end.path[0] - start.path[0];
                }
                self.doc.clamp(&pos)
            };
            self.sel = Selection { anchor: shift(dst), focus: shift(pasted_end) };
        }
        true
    }

    /// Word, character and paragraph counts of the selection (or document).
    /// Returns `(words, chars, paragraphs)`.
    pub fn counts(&self, whole: bool) -> (usize, usize, usize) {
        let (w, c, _, p) = self.counts_detailed(whole);
        (w, c, p)
    }

    /// Returns `(words, chars, chars_excluding_spaces, paragraphs)`.
    pub fn counts_detailed(&self, whole: bool) -> (usize, usize, usize, usize) {
        let text = if whole || self.sel.is_collapsed() { self.doc.plain_text() } else { self.selected_text() };
        let words = text.unicode_words().count();
        let chars = text.chars().filter(|&c| c != '\n').count();
        let chars_no_sp = text.chars().filter(|c| !c.is_whitespace()).count();
        let paras = text.lines().filter(|l| !l.trim().is_empty()).count();
        (words, chars, chars_no_sp, paras)
    }
}

/// Leaves out what a copied table shares with no other: content controls, the ends of comments and,
/// unless they're wanted, bookmarks. Pasted paragraphs leave them behind too.
fn without_marks(blocks: &mut [Block], bookmarks: bool) {
    let mut fields = whole_markers(blocks, bookmarks);
    for (b, fields) in blocks.iter_mut().zip(&mut fields) {
        match b {
            Block::Para(p) => {
                let p = Arc::make_mut(p);
                (p.sdt, p.markers) = (None, std::mem::take(fields));
                p.touch();
            }
            Block::Table(t) => {
                let t = Arc::make_mut(t);
                t.props.sdt = None;
                for row in &mut t.rows {
                    row.props.sdt = None;
                    for cell in &mut row.cells {
                        cell.props.sdt = None;
                        without_marks(&mut cell.blocks, bookmarks);
                    }
                }
                t.touch();
            }
        }
    }
}

/// The marks of the fields that are all in `blocks`, and the bookmarks if they're wanted, for each.
fn whole_markers(blocks: &[Block], bookmarks: bool) -> Vec<Vec<Marker>> {
    let (mut edges, mut open, mut whole) = (Vec::new(), Vec::new(), Vec::new());
    for (b, p) in blocks.iter().enumerate().filter_map(|(b, block)| Some((b, block.as_para()?))) {
        let mut own: Vec<&Marker> = p.markers.iter().filter(|m| m.is_field_edge()).collect();
        own.sort_by_key(|m| m.at);
        for m in own {
            if matches!(m.kind, MarkerKind::FieldStart(_)) {
                open.push(edges.len());
            } else if let Some(s) = open.pop() {
                whole.extend([s, edges.len()]);
            }
            edges.push((b, m));
        }
    }
    let mut out = vec![Vec::new(); blocks.len()];
    whole.sort_unstable();
    for (b, m) in whole.into_iter().map(|i| edges[i]) {
        out[b].push(m.clone());
    }
    if bookmarks {
        for (out, p) in out.iter_mut().zip(blocks).filter_map(|(out, b)| Some((out, b.as_para()?))) {
            out.extend(p.markers.iter().filter(|m| matches!(m.kind, MarkerKind::BookmarkStart { .. } | MarkerKind::BookmarkEnd { .. })).cloned());
            out.sort_by_key(|m| m.at);
        }
    }
    out
}

pub fn next_grapheme(text: &str, off: usize) -> usize {
    text[off..].grapheme_indices(true).nth(1).map_or(text.len(), |(i, _)| off + i)
}

pub fn prev_grapheme(text: &str, off: usize) -> usize {
    text[..off].grapheme_indices(true).next_back().map_or(0, |(i, _)| i)
}

/// End of the next word (Ctrl+Right lands after the word, skipping leading spaces).
pub fn next_word_end(text: &str, off: usize) -> usize {
    for (i, w) in text[off..].split_word_bound_indices() {
        if w.chars().any(|c| c.is_alphanumeric()) {
            return off + i + w.len();
        }
    }
    text.len()
}

pub fn prev_word_start(text: &str, off: usize) -> usize {
    for (i, w) in text[..off].split_word_bound_indices().rev() {
        if w.chars().any(|c| c.is_alphanumeric()) {
            return i;
        }
    }
    0
}

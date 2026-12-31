//! Tracked changes (suggestions): inserted and deleted text stays in the document, marked by a
//! [`Revision`] on its runs (and on paragraph marks), until it's accepted or rejected.

use std::sync::Arc;

use crate::doc::*;
use crate::editor::{EditKind, Editor};
use crate::pos::*;
use crate::props::*;

/// One tracked change as the review rail lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub id: u32,
    pub kind: RevKind,
    pub author: Arc<str>,
    pub date: Option<Arc<str>>,
    pub start: Pos,
    pub end: Pos,
    /// The text inserted or deleted (a paragraph break shows as ¶).
    pub text: String,
}

impl Document {
    /// Every tracked change, in document order. Runs (and paragraph marks) sharing an id form
    /// one change.
    pub fn changes(&self) -> Vec<Change> {
        fn walk_blocks(
            story: Story,
            blocks: &[Block],
            stack: &mut Path,
            out: &mut Vec<Change>,
        ) {
            for (i, b) in blocks.iter().enumerate() {
                match b {
                    Block::Para(p) => {
                        let has_rev = p.mark.rev.is_some()
                            || p.props.format_change.is_some()
                            || p.runs.iter().any(|r| r.props.rev.is_some() || r.props.format_change.is_some());
                        if !has_rev {
                            continue;
                        }
                        stack.push(i as u32);
                        let path = stack.clone();
                        let mut add = |rev: &Revision, a: usize, b: usize, text: &str| {
                            let start = Pos { story, path: path.clone(), offset: a as u32 };
                            let end = Pos { story, path: path.clone(), offset: b as u32 };
                            if let Some(c) = out.iter_mut().rev().find(|c| c.id == rev.id && c.kind == rev.kind) {
                                c.end = end;
                                c.text.push_str(text);
                            } else {
                                out.push(Change {
                                    id: rev.id,
                                    kind: rev.kind,
                                    author: rev.author.clone(),
                                    date: rev.date.clone(),
                                    start,
                                    end,
                                    text: text.to_owned(),
                                });
                            }
                        };
                        for (ri, r) in p.runs.iter().enumerate() {
                            if let Some(rev) = &r.props.rev {
                                let rr = p.run_range(ri);
                                let t: String = p.text[rr.clone()].chars().filter(|&c| c != OBJ).collect();
                                add(rev, rr.start, rr.end, &t);
                            }
                            if let Some(fc) = &r.props.format_change {
                                let rr = p.run_range(ri);
                                let t: String = p.text[rr.clone()].chars().filter(|&c| c != OBJ).collect();
                                add(&fc.rev, rr.start, rr.end, &t);
                            }
                        }
                        if let Some(fc) = &p.props.format_change {
                            let t: String = p.plain_text().chars().take(60).collect();
                            add(&fc.rev, 0, p.len(), &t);
                        }
                        if let Some(rev) = &p.mark.rev {
                            add(rev, p.len(), p.len(), "¶");
                        }
                        stack.pop();
                    }
                    Block::Table(t) => {
                        stack.push(i as u32);
                        for (ri, row) in t.rows.iter().enumerate() {
                            if !row.props.revisions.is_empty() {
                                let mut path = stack.clone();
                                path.push(ri as u32);
                                path.push(0);
                                if let Some(cell) = row.cells.first() {
                                    first_para_path(&cell.blocks, &mut path);
                                }
                                let start = Pos { story, path, offset: 0 };
                                for (rev, _) in &row.props.revisions {
                                    out.push(Change {
                                        id: rev.id,
                                        kind: rev.kind,
                                        author: rev.author.clone(),
                                        date: rev.date.clone(),
                                        start: start.clone(),
                                        end: start.clone(),
                                        text: "Table row".into(),
                                    });
                                }
                            }
                            for (ci, cell) in row.cells.iter().enumerate() {
                                stack.push(ri as u32);
                                stack.push(ci as u32);
                                walk_blocks(story, &cell.blocks, stack, out);
                                stack.pop();
                                stack.pop();
                            }
                        }
                        stack.pop();
                    }
                }
            }
        }
        let mut out: Vec<Change> = Vec::new();
        let mut stack = Path::new();
        for story in self.stories() {
            if let Some(blocks) = self.story(story) {
                walk_blocks(story, blocks, &mut stack, &mut out);
            }
        }
        out
    }

    /// The largest revision id in use.
    pub fn max_rev_id(&self) -> u32 {
        self.changes().iter().map(|c| c.id).max().unwrap_or(0)
    }

    /// Accepts (or rejects) the change with `id` (`None`: every change).
    pub fn resolve_changes(&mut self, id: Option<u32>, accept: bool) {
        self.resolve_changes_inner(id, accept, false);
    }

    /// Prepares a print copy without revision marks. Word still prints the surviving text in
    /// separate operations at revisions, even when it would join the runs after accepting them.
    pub fn hide_markup_for_printing(&mut self) {
        self.resolve_changes_inner(None, true, true);
    }

    fn resolve_changes_inner(&mut self, id: Option<u32>, accept: bool, printing: bool) {
        let matches = |r: &Option<Arc<Revision>>| r.as_ref().is_some_and(|r| id.is_none_or(|i| r.id == i));
        let noted = self.noted();
        for story in self.stories() {
            if let Some(blocks) = self.story_mut(story) {
                if id.is_none() && accept {
                    keep_marked(blocks);
                }
                resolve_rows(blocks, id, accept);
            }
            // Backwards, so joining a paragraph with the next leaves earlier paths valid.
            for path in self.para_paths(story).into_iter().rev() {
                let Some(p) = self.para(story, &path) else { continue };
                let fc_match = |fc: &Option<Arc<CharFormatChange>>| fc.as_ref().is_some_and(|f| id.is_none_or(|i| f.rev.id == i));
                let pfc_match = p.props.format_change.as_ref().is_some_and(|f| id.is_none_or(|i| f.rev.id == i));
                let mark_matches = matches(&p.mark.rev);
                let move_matches = matches(&p.mark.mark_move);
                // A field's edges are in changes of their own in the file, next to that of its result.
                let near = |at: u32| [at as usize, at as usize + 1].map(|at| p.props_at(at.min(p.len())).rev.clone());
                let edge_matches = |m: &Marker| {
                    let same = |a: &Revision, b: &Revision| (a.kind, &a.author, &a.date) == (b.kind, &b.author, &b.date);
                    m.field_edge().is_some_and(|e| matches(&e.rev) || e.rev.as_ref().is_some_and(|e| near(m.at).iter().any(|r| matches(r) && same(e, r.as_ref().unwrap()))))
                };
                let edges: Vec<usize> = (0..p.markers.len()).filter(|i| edge_matches(&p.markers[*i])).collect();
                if edges.is_empty() && !p.runs.iter().any(|r| matches(&r.props.rev) || fc_match(&r.props.format_change)) && !mark_matches && !move_matches && !pfc_match {
                    continue;
                }
                let mut remove: Vec<(usize, usize)> = Vec::new();
                let mut keep: Vec<(usize, usize)> = Vec::new();
                let mut fmt_ranges: Vec<(usize, usize)> = Vec::new();
                for (i, r) in p.runs.iter().enumerate() {
                    let rr = p.run_range(i);
                    if fc_match(&r.props.format_change) {
                        fmt_ranges.push((rr.start, rr.end));
                    }
                    if !matches(&r.props.rev) {
                        continue;
                    }
                    let kind = r.props.rev.as_ref().map(|r| r.kind);
                    let gone = (kind == Some(RevKind::Delete)) == accept;
                    if gone { remove.push((rr.start, rr.end)) } else { keep.push((rr.start, rr.end)) }
                }
                let mark_join = [&p.mark.rev, &p.mark.mark_move].into_iter().any(|r| {
                    matches(r) && (r.as_ref().map(|rev| rev.kind) == Some(RevKind::Delete)) == accept
                });
                let mut print_cuts = if printing { surviving_run_cuts(p, &remove) } else { Vec::new() };
                // The end of a cell can't join the next cell, but its paragraph takes the properties
                // of what the next mark ends: the next cell's first paragraph or, in a row's last
                // cell, the row, which has the document's defaults (measured in Word).
                let cell_end = (mark_join && (accept && id.is_none() || move_matches))
                    .then(|| self.container(story, &path))
                    .flatten()
                    .filter(|(blocks, i)| path.len() > 1 && i + 1 == blocks.len())
                    .map(|_| {
                        let (cell, row) = (path[path.len() - 2] as usize, &path[..path.len() - 2]);
                        let next = [row, &[cell as u32 + 1, 0]].concat();
                        let first = self.container(story, &next).and_then(|(blocks, _)| blocks.first()?.as_para());
                        first.map(|p| p.props.clone()).unwrap_or_else(|| {
                            let d = &self.styles.default_para;
                            // (Set on it, as they win over the table's style.)
                            ParaProps { space_before: d.space_before, space_after: d.space_after, line: d.line, ..Default::default() }
                        })
                    });
                let Some(pm) = self.para_mut(story, &path) else { continue };
                for &i in edges.iter().rev() {
                    let edge = pm.markers[i].field_edge_mut().unwrap();
                    if edge.rev.take().is_some_and(|r| (r.kind == RevKind::Delete) == accept) {
                        pm.markers.remove(i);
                    }
                }
                for (a, b) in fmt_ranges {
                    pm.format_range(a, b, &|c| {
                        if let Some(fc) = c.format_change.take()
                            && !accept
                        {
                            let link = c.link.clone();
                            let rev = c.rev.clone();
                            *c = (*fc.prev).clone();
                            c.link = link;
                            c.rev = rev;
                        }
                    });
                }
                if pfc_match
                    && let Some(fc) = pm.props.format_change.take()
                    && !accept
                {
                    pm.props = (*fc.prev).clone();
                }
                for (a, b) in keep {
                    pm.format_range(a, b, &|c| c.rev = None);
                }
                for (a, b) in remove.into_iter().rev() {
                    pm.remove_range(a, b);
                }
                if mark_matches {
                    Arc::make_mut(&mut pm.mark).rev = None;
                }
                if move_matches {
                    Arc::make_mut(&mut pm.mark).mark_move = None;
                }
                if let Some(props) = cell_end {
                    pm.props = props;
                }
                pm.normalize_runs();
                pm.touch();
                let join_at = pm.len();
                if mark_join {
                    // The paragraph the surviving mark ends keeps its formatting for the joined text,
                    // even when it's empty; at a table there is none left, only the defaults without space after
                    // (measured in Word).
                    let next = self.container(story, &path).and_then(|(blocks, i)| match blocks.get(i + 1)? {
                        Block::Para(p) => {
                            if printing {
                                print_cuts.push(join_at);
                                print_cuts.extend(p.runs.iter().map(|r| join_at + r.end as usize));
                            }
                            Some((p.props.clone(), p.mark.clone()))
                        }
                        Block::Table(_) => Some((ParaProps { space_after: Some(0), ..Default::default() }, Default::default())),
                    });
                    self.join_with_next(story, &path, false);
                    if let (Some((props, mark)), Some(p)) = (next, self.para_mut(story, &path)) {
                        (p.props, p.mark) = (props, mark);
                    }
                }
                if !print_cuts.is_empty() && let Some(p) = self.para_mut(story, &path) {
                    for at in print_cuts {
                        p.split_run_at(at);
                    }
                }
            }
        }
        // Notes go with their references (measured in Word).
        let left = self.noted();
        let gone = |story| noted.contains(&story) && !left.contains(&story);
        if noted.iter().any(|s| gone(*s)) {
            Arc::make_mut(&mut self.footnotes).retain(|n| !gone(Story::Footnote(n.id)));
            Arc::make_mut(&mut self.endnotes).retain(|n| !gone(Story::Endnote(n.id)));
        }
    }

    /// The notes the body refers to.
    fn noted(&self) -> Vec<Story> {
        if self.footnotes.is_empty() && self.endnotes.is_empty() {
            return Vec::new();
        }
        let paras = self.para_paths(Story::Body);
        let objects = paras.iter().filter_map(|path| self.para(Story::Body, path)).flat_map(|p| &p.objects);
        objects.filter_map(|o| match o {
            Inline::FootnoteRef(id) => Some(Story::Footnote(*id)),
            Inline::EndnoteRef(id) => Some(Story::Endnote(*id)),
            _ => None,
        }).collect()
    }
}

/// Run ends projected through the text the printer hides.
fn surviving_run_cuts(p: &Paragraph, remove: &[(usize, usize)]) -> Vec<usize> {
    let mut removed = remove.iter().peekable();
    let mut gone = 0;
    let mut cuts = Vec::new();
    for runs in p.runs.windows(2) {
        let (left, right) = (&runs[0], &runs[1]);
        let end = left.end as usize;
        while let Some(&(a, b)) = removed.next_if(|&&(_, b)| b <= end) {
            gone += b - a;
        }
        // Adjacent insertions with the same author and timestamp print as one (the IDs can differ).
        let same = left.props.rev.as_ref().zip(right.props.rev.as_ref()).is_some_and(|(a, b)| {
            a.kind == RevKind::Insert && b.kind == RevKind::Insert && a.id != b.id && a.author == b.author && a.date == b.date
        });
        // A formatting-history record alone is not a text revision. Keep the cuts needed by
        // the current formatting through normalization, without forcing every old record apart.
        let formatting_only = left.props.rev == right.props.rev && left.props.format_change != right.props.format_change;
        if !same && !formatting_only {
            cuts.push(end - gone);
        }
    }
    cuts
}

/// Whether text, paragraphs or rows of `blocks` are marked as deleted.
fn has_deleted(blocks: &[Block]) -> bool {
    let deleted = |c: &CharProps| c.rev.as_ref().is_some_and(|r| r.kind == RevKind::Delete);
    blocks.iter().any(|b| match b {
        Block::Para(p) => deleted(&p.mark) || p.runs.iter().any(|r| deleted(&r.props)),
        Block::Table(t) => t.rows.iter().any(|r| r.is_deleted() || r.cells.iter().any(|c| has_deleted(&c.blocks))),
    })
}

/// Tables with deleted text or rows remember what they were like with it.
fn keep_marked(blocks: &mut [Block]) {
    for b in blocks {
        let Block::Table(t) = b else { continue };
        if !has_deleted(&[Block::Table(t.clone())]) {
            continue;
        }
        let marked = t.clone();
        let t = Arc::make_mut(t);
        t.rows.iter_mut().flat_map(|r| &mut r.cells).for_each(|c| keep_marked(&mut c.blocks));
        t.props.as_marked = Some(marked);
        t.touch();
    }
}

/// Tables forget what they were like with deleted text.
fn forget_marked(blocks: &mut [Block]) {
    fn any(blocks: &[Block]) -> bool {
        blocks.iter().any(|b| matches!(b, Block::Table(t) if t.props.as_marked.is_some() || t.rows.iter().any(|r| r.cells.iter().any(|c| any(&c.blocks)))))
    }
    for b in blocks {
        if any(std::slice::from_ref(b))
            && let Block::Table(t) = b
        {
            let t = Arc::make_mut(t);
            t.props.as_marked = None;
            t.rows.iter_mut().flat_map(|r| &mut r.cells).for_each(|c| forget_marked(&mut c.blocks));
            t.touch();
        }
    }
}

/// Takes out the deleted rows of `blocks`' tables, and the tables left with none (inserted ones, when
/// rejecting), whatever is in them (measured in Word); the others keep no mark of it.
fn resolve_rows(blocks: &mut Vec<Block>, id: Option<u32>, accept: bool) {
    let matches = |rev: &Revision| id.is_none_or(|i| rev.id == i);
    let marked = |row: &Row| row.props.revisions.iter().any(|(rev, _)| matches(rev));
    fn any_marked(blocks: &[Block], marked: &impl Fn(&Row) -> bool) -> bool {
        blocks.iter().any(|b| matches!(b, Block::Table(t) if t.rows.iter().any(|r| marked(r) || r.cells.iter().any(|c| any_marked(&c.blocks, marked)))))
    }
    if !any_marked(blocks, &marked) {
        return;
    }
    let gone = if accept { RevKind::Delete } else { RevKind::Insert };
    blocks.retain_mut(|b| {
        let Block::Table(t) = b else { return true };
        let t = Arc::make_mut(t);
        t.rows.retain(|r| !r.props.revisions.iter().any(|(rev, _)| rev.kind == gone && matches(rev)));
        for row in &mut t.rows {
            row.props.revisions.retain(|(rev, _)| !matches(rev));
            for cell in &mut row.cells {
                resolve_rows(&mut cell.blocks, id, accept);
            }
        }
        t.touch();
        !t.rows.is_empty()
    });
    if !matches!(blocks.last(), Some(Block::Para(_))) {
        blocks.push(Block::para(Paragraph::default()));
    }
}

impl Editor {
    /// Accepts or rejects one change (or all) as an undoable step.
    pub fn resolve_changes(&mut self, id: Option<u32>, accept: bool) {
        self.checkpoint(EditKind::Other);
        let caret = self.sel.focus.clone();
        self.doc.resolve_changes(id, accept);
        for story in self.doc.stories() {
            if let Some(blocks) = self.doc.story_mut(story) {
                forget_marked(blocks);
            }
        }
        self.sel = Selection::caret(self.doc.clamp(&caret));
    }

    pub(crate) fn suggestion(&self, kind: RevKind, id: u32) -> Option<Arc<Revision>> {
        let (author, date) = self.suggesting.as_ref()?;
        Some(Arc::new(Revision { kind, id, author: author.clone(), date: Some(date.clone()) }))
    }

    pub(crate) fn next_change_id(&mut self) -> u32 {
        let id = self.rev_seq.max(self.doc.max_rev_id()) + 1;
        self.rev_seq = id;
        id
    }

    /// The revision typed text takes in suggesting mode: the insertion just before the caret if
    /// it's ours, else a new one.
    pub(crate) fn insertion_at(&mut self, p: &Pos) -> Option<Arc<Revision>> {
        let (author, _) = self.suggesting.clone()?;
        let before = self.doc.para_at(p).filter(|_| p.off() > 0).map(|para| para.props_at(p.off()));
        if let Some(r) = before.and_then(|c| c.rev.clone())
            && r.kind == RevKind::Insert
            && r.author == author
        {
            return Some(r);
        }
        let id = self.next_change_id();
        self.suggestion(RevKind::Insert, id)
    }

    /// Suggests deleting `a..b`: our own suggested insertions there really go; everything else
    /// is marked deleted (paragraph marks in between too). Returns where `b` ends up.
    pub(crate) fn suggest_delete(&mut self, a: &Pos, b: &Pos) -> Pos {
        let Some((author, _)) = self.suggesting.clone() else { return b.clone() };
        // Continue our deletion right before or after this one.
        let ours = |c: Option<Arc<CharProps>>| c.and_then(|c| c.rev.clone()).filter(|r| r.kind == RevKind::Delete && r.author == author).map(|r| r.id);
        let before = self.doc.para_at(a).filter(|_| a.off() > 0).map(|p| p.props_at(a.off()));
        let after = self.doc.para_at(b).filter(|p| b.off() < p.len()).map(|p| p.props_at(b.off() + 1));
        let id = match ours(before).or(ours(after)) {
            Some(id) => id,
            None => self.next_change_id(),
        };
        let del = self.suggestion(RevKind::Delete, id);
        let paths = self.doc.paras_in(a, b);
        let mut end = b.clone();
        for (k, path) in paths.iter().enumerate() {
            let Some(p) = self.doc.para(a.story, path) else { continue };
            let lo = if *path == a.path { a.off() } else { 0 };
            let hi = if *path == b.path { b.off().min(p.len()) } else { p.len() };
            let mut own: Vec<(usize, usize)> = Vec::new();
            let mut mark: Vec<(usize, usize)> = Vec::new();
            for (i, r) in p.runs.iter().enumerate() {
                let rr = p.run_range(i);
                let (s, e) = (rr.start.max(lo), rr.end.min(hi));
                if s >= e {
                    continue;
                }
                match &r.props.rev {
                    Some(rv) if rv.kind == RevKind::Insert && rv.author == author => own.push((s, e)),
                    Some(rv) if rv.kind == RevKind::Delete => {}
                    _ => mark.push((s, e)),
                }
            }
            let last = k + 1 == paths.len();
            let Some(pm) = self.doc.para_mut(a.story, path) else { continue };
            for &(s, e) in &mark {
                let d = del.clone();
                pm.format_range(s, e, &move |c| c.rev = d.clone());
            }
            pm.mark_fields(lo, hi, &del, |c| c.rev.as_ref().is_some_and(|r| r.kind == RevKind::Delete || r.author == author));
            let mut removed = 0;
            for &(s, e) in own.iter().rev() {
                pm.remove_with_fields(s, e);
                if last {
                    removed += e - s;
                }
            }
            if !last && pm.mark.rev.is_none() {
                let mut m = (*pm.mark).clone();
                m.rev = del.clone();
                pm.mark = Arc::new(m);
            }
            pm.normalize_runs();
            pm.touch();
            if last {
                end = b.at(b.off().saturating_sub(removed));
            }
        }
        end
    }

    /// Marks the paragraph mark before `p` (the end of the previous paragraph) as a suggested
    /// deletion; returns the end of that paragraph.
    pub(crate) fn suggest_delete_mark_before(&mut self, p: &Pos) -> Option<Pos> {
        let mut prev = p.path.clone();
        let last = *prev.last()?;
        if last == 0 {
            return None;
        }
        *prev.last_mut()? = last - 1;
        let len = self.doc.para(p.story, &prev)?.len();
        let id = self.next_change_id();
        let del = self.suggestion(RevKind::Delete, id);
        let pm = self.doc.para_mut(p.story, &prev)?;
        if pm.mark.rev.is_none() {
            let mut m = (*pm.mark).clone();
            m.rev = del;
            pm.mark = Arc::new(m);
            pm.touch();
        }
        Some(Pos { story: p.story, path: prev, offset: len as u32 })
    }

    /// Marks `a..b` as our suggested insertion.
    pub(crate) fn mark_inserted(&mut self, a: &Pos, b: &Pos) {
        let Some(rev) = self.insertion_at(a) else { return };
        for path in self.doc.paras_in(a, b) {
            let Some(p) = self.doc.para(a.story, &path).filter(|p| p.markers.iter().any(Marker::is_field_edge)) else { continue };
            let (lo, hi) = (if path == a.path { a.off() } else { 0 }, if path == b.path { b.off() } else { p.len() });
            if let Some(p) = self.doc.para_mut(a.story, &path) {
                p.mark_fields(lo, hi, &Some(rev.clone()), |_| true);
            }
        }
        self.doc.format_chars(a, b, &move |c| c.rev = Some(rev.clone()));
    }
}

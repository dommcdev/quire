//! Editing primitives on [`Document`]. Each takes positions and returns where the caret lands.
//! They keep paragraph invariants: runs cover the text, one object per `OBJ`, markers in range.

use std::sync::Arc;

use crate::doc::*;
use crate::pos::*;
use crate::props::*;
use crate::style::StyleKind;

impl Paragraph {
    /// Inserts `s` (no `OBJ`s) at byte `at` formatted with `props`.
    pub fn insert_str(&mut self, at: usize, s: &str, props: &Arc<CharProps>) {
        if s.is_empty() {
            return;
        }
        let n = s.len() as u32;
        self.text.insert_str(at, s);
        if self.runs.is_empty() {
            self.runs.push(Run::new(n, props.clone()));
        } else {
            // Extend the run before the caret if it has the same formatting.
            let i = self.run_at(at, true).unwrap_or(0);
            let r = self.run_range(i);
            if r.start <= at && at <= r.end && *self.runs[i].props == **props {
                for run in &mut self.runs[i..] {
                    run.end += n;
                }
            } else if at == 0 && *self.runs[0].props == **props {
                for run in &mut self.runs {
                    run.end += n;
                }
            } else {
                // Split so a boundary sits at `at`, then insert a new run there.
                let old: Vec<Run> = std::mem::take(&mut self.runs);
                let mut start = 0u32;
                let mut inserted = false;
                for run in old {
                    let (s0, e0) = (start, run.end);
                    start = run.end;
                    if !inserted && (at as u32) >= s0 && (at as u32) < e0 {
                        if (at as u32) > s0 {
                            self.runs.push(Run { end: at as u32, ..run.clone() });
                        }
                        self.runs.push(Run::new(at as u32 + n, props.clone()));
                        self.runs.push(Run { end: e0 + n, ..run });
                        inserted = true;
                    } else if inserted {
                        self.runs.push(Run { end: e0 + n, ..run });
                    } else {
                        self.runs.push(Run { end: e0, ..run });
                    }
                }
                if !inserted {
                    self.runs.push(Run::new(at as u32 + n, props.clone()));
                }
            }
        }
        for m in &mut self.markers {
            if m.at as usize > at {
                m.at += n;
            }
        }
        self.normalize_runs();
        self.touch();
    }

    /// Inserts an inline object at `at`.
    pub fn insert_object(&mut self, at: usize, obj: Inline, props: &Arc<CharProps>) {
        let idx = self.text[..at].matches(OBJ).count();
        self.objects.insert(idx, obj);
        let mut buf = [0u8; 4];
        let s = OBJ.encode_utf8(&mut buf);
        self.insert_str(at, s, props);
    }

    /// Removes bytes `a..b`.
    pub fn remove_range(&mut self, a: usize, b: usize) {
        if a >= b {
            return;
        }
        let n = (b - a) as u32;
        let first_obj = self.text[..a].matches(OBJ).count();
        let objs = self.text[a..b].matches(OBJ).count();
        self.objects.drain(first_obj..first_obj + objs);
        self.text.replace_range(a..b, "");
        let (a32, b32) = (a as u32, b as u32);
        for r in &mut self.runs {
            if r.end > b32 {
                r.end -= n;
            } else if r.end > a32 {
                r.end = a32;
            }
        }
        for m in &mut self.markers {
            if m.at >= b32 {
                m.at -= n;
            } else if m.at > a32 {
                m.at = a32;
            }
        }
        self.normalize_runs();
        self.touch();
    }

    /// Splits off bytes `at..` into a new paragraph with the same properties. The section break
    /// (the paragraph mark carrying it) moves to the second half.
    pub fn split_off(&mut self, at: usize) -> Paragraph {
        let tail_sdt = self.sdt.as_mut().and_then(|s| {
            let close = s.close;
            if close == 0 {
                return None;
            }
            let sm = Arc::make_mut(s);
            sm.close = 0;
            Some(Arc::new(SdtWrap { open: Vec::new(), close }))
        });
        let mut tail = Paragraph {
            text: self.text[at..].to_string(),
            props: self.props.clone(),
            mark: self.mark.clone(),
            section: self.section.take(),
            sdt: tail_sdt,
            sessions: self.sessions,
            ..Default::default()
        };
        let first_obj = self.text[..at].matches(OBJ).count();
        tail.objects = self.objects.split_off(first_obj);
        let at32 = at as u32;
        let mut start = 0u32;
        for r in &self.runs {
            if r.end > at32 {
                tail.runs.push(Run { end: r.end - at32, ..r.clone() });
            }
            let _ = start;
            start = r.end;
        }
        let after = self.markers_after(at);
        for (i, m) in std::mem::take(&mut self.markers).into_iter().enumerate() {
            if m.at > at32 || i >= after {
                tail.markers.push(Marker { at: m.at - at32, kind: m.kind });
            } else {
                self.markers.push(m);
            }
        }
        self.text.truncate(at);
        for r in &mut self.runs {
            r.end = r.end.min(at32);
        }
        // The mark of the first half takes the formatting at its end, so an Enter in bold keeps
        // the empty line's height and the next typing bold.
        if let Some(last) = self.runs.iter().rev().find(|r| r.end > 0) {
            self.mark = Arc::new(last.props.without_link());
        }
        self.normalize_runs();
        tail.normalize_runs();
        self.touch();
        tail
    }

    /// Appends `o`'s content (used when joining paragraphs).
    pub fn append(&mut self, o: &Paragraph) {
        let base = self.text.len() as u32;
        self.text.push_str(&o.text);
        for r in &o.runs {
            self.runs.push(Run { end: r.end + base, sessions: r.sessions.moved(o.sessions, self.sessions), props: r.props.clone() });
        }
        self.objects.extend(o.objects.iter().cloned());
        self.markers.extend(o.markers.iter().map(|m| Marker { at: m.at + base, kind: m.kind.clone() }));
        if self.section.is_none() {
            self.section = o.section.clone();
        }
        if let Some(w) = &o.sdt {
            let own = Arc::make_mut(self.sdt.get_or_insert_default());
            own.open.extend(w.open.iter().cloned());
            own.close += w.close;
        }
        self.normalize_runs();
        self.touch();
    }

    /// Applies `f` to the formatting of bytes `a..b`.
    pub fn format_range(&mut self, a: usize, b: usize, f: &dyn Fn(&mut CharProps)) {
        if a >= b {
            return;
        }
        self.split_run_at(a);
        self.split_run_at(b);
        let mut start = 0usize;
        for r in &mut self.runs {
            let (s, e) = (start, r.end as usize);
            start = e;
            if s >= a && e <= b {
                let mut p = (*r.props).clone();
                f(&mut p);
                r.props = Arc::new(p);
            }
        }
        self.normalize_runs();
        self.touch();
    }
}

/// What an editing operation changed, so callers can tell layout where to look.
impl Document {
    /// Inserts `text` (which must not contain paragraph breaks) at `pos`.
    pub fn insert_text(&mut self, pos: &Pos, text: &str, props: &Arc<CharProps>) -> Pos {
        let clean: String = text.chars().filter(|&c| c != OBJ && c != '\r').collect();
        let Some(p) = self.para_mut(pos.story, &pos.path) else { return pos.clone() };
        let at = pos.off().min(p.len());
        p.insert_beside_fields(at, clean.len(), |p| p.insert_str(at, &clean, props));
        pos.at(at + clean.len())
    }

    /// Inserts plain text, turning `\n` into paragraph breaks.
    pub fn insert_plain(&mut self, pos: &Pos, text: &str, props: &Arc<CharProps>) -> Pos {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut cur = pos.clone();
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                cur = self.split_paragraph(&cur, false);
            }
            cur = self.insert_text(&cur, line, props);
        }
        cur
    }

    pub fn insert_inline(&mut self, pos: &Pos, obj: Inline, props: &Arc<CharProps>) -> Pos {
        let Some(p) = self.para_mut(pos.story, &pos.path) else { return pos.clone() };
        let at = pos.off().min(p.len());
        p.insert_beside_fields(at, OBJ.len_utf8(), |p| p.insert_object(at, obj, props));
        pos.at(at + OBJ.len_utf8())
    }

    /// Splits the paragraph at `pos` (Enter). With `next_style`, a heading split at its end
    /// makes the new paragraph its `next` style (normally Normal text).
    pub fn split_paragraph(&mut self, pos: &Pos, next_style: bool) -> Pos {
        let styles = self.styles.clone();
        let Some((list, idx)) = self.container_mut(pos.story, &pos.path) else { return pos.clone() };
        let Some(Block::Para(p)) = list.get_mut(idx) else { return pos.clone() };
        let p = Arc::make_mut(p);
        let at = pos.off().min(p.len());
        let at_end = at == p.len();
        let mut tail = p.split_off(at);
        if next_style && at_end {
            let next = p
                .props
                .style
                .as_deref()
                .and_then(|s| styles.get(s))
                .and_then(|s| s.next.clone())
                .filter(|n| styles.get(n).is_some_and(|s| s.kind == StyleKind::Paragraph));
            if let Some(n) = next
                && Some(&n) != p.props.style.as_ref()
            {
                tail.props.style = if styles.get(&n).is_some_and(|s| s.is_default) { None } else { Some(n) };
                tail.props.outline_level = None;
                // A new body paragraph after a heading drops the heading's direct character size/colour.
                tail.mark = Arc::new(CharProps { size: None, cs_size: None, color: None, bold: None, cs_bold: None, italic: None, cs_italic: None, ..(*tail.mark).clone() });
            }
            tail.props.page_break_before = None;
        }
        list.insert(idx + 1, Block::para(tail));
        let mut path = pos.path.clone();
        *path.last_mut().unwrap() += 1;
        Pos { story: pos.story, path, offset: 0 }
    }

    /// Joins the paragraph at `path` with the paragraph following it in the same container.
    /// Returns the join point, or `None` if the next block isn't a paragraph. The second one's mark
    /// goes with Backspace; with Delete it stays (measured in Word).
    pub fn join_with_next(&mut self, story: Story, path: &[u32], back: bool) -> Option<Pos> {
        let (list, idx) = self.container_mut(story, path)?;
        let Some(Block::Para(next)) = list.get(idx + 1) else { return None };
        let next = next.clone();
        let Some(Block::Para(p)) = list.get_mut(idx) else { return None };
        let p = Arc::make_mut(p);
        let at = p.len();
        // An empty paragraph takes the next one's properties, as Word's Delete does.
        let takes_next = p.is_empty() && !next.is_empty();
        if takes_next {
            p.props = next.props.clone();
        }
        if takes_next || !back {
            p.mark = next.mark.clone();
        }
        p.append(&next);
        list.remove(idx + 1);
        Some(Pos { story, path: path.into(), offset: at as u32 })
    }

    /// Deletes everything between `start` and `end` (document order). Paragraphs in the same
    /// container join; partially selected tables keep their structure and lose cell content;
    /// fully selected blocks between go.
    pub fn delete_range(&mut self, start: &Pos, end: &Pos) -> Pos {
        if start.story != end.story || start >= end {
            return start.clone();
        }
        if start.same_para(end) {
            if let Some(p) = self.para_mut(start.story, &start.path) {
                let (a, b) = (start.off().min(p.len()), end.off().min(p.len()));
                p.remove_with_fields(a, b);
            }
            return start.clone();
        }
        let story = start.story;
        let paths = self.para_paths(story);
        let inside: Vec<Path> = paths
            .into_iter()
            .filter(|p| p.as_slice() > start.path.as_slice() && p.as_slice() < end.path.as_slice())
            .collect();
        // Trim the ends and clear everything between.
        if let Some(p) = self.para_mut(story, &start.path) {
            let a = start.off().min(p.len());
            let len = p.len();
            p.remove_with_fields(a, len);
        }
        if let Some(p) = self.para_mut(story, &end.path) {
            let b = end.off().min(p.len());
            p.remove_with_fields(0, b);
        }
        for path in &inside {
            if let Some(p) = self.para_mut(story, path) {
                let len = p.len();
                p.remove_with_fields(0, len);
            }
        }
        let same_container = start.path.len() == end.path.len()
            && start.path[..start.path.len() - 1] == end.path[..end.path.len() - 1];
        let parent: Path = start.path[..start.path.len() - 1].into();
        let s_idx = *start.path.last().unwrap();
        // Remove whole blocks strictly between the start paragraph and the end's ancestor in the
        // start's container.
        let end_anchor = if end.path.len() >= start.path.len() && end.path[..parent.len()] == parent[..] {
            Some(end.path[parent.len()])
        } else {
            None
        };
        if let Some(e_idx) = end_anchor
            && let Some(blocks) = self.story_mut(story)
            && let Some(list) = container_at_mut(blocks, &parent)
        {
            let lo = s_idx as usize + 1;
            let hi = (e_idx as usize).min(list.len());
            if lo < hi {
                // Content controls that only start or end in there stay whole.
                let gone: Vec<Block> = list.drain(lo..hi).collect();
                let SdtWrap { open, close } = SdtWrap::left_of(gone.iter().filter_map(Block::sdt));
                if let Some(b) = list.get_mut(lo) {
                    for (o, c) in open.into_iter().rev() {
                        b.push_sdt_open(o, c);
                    }
                }
                for _ in 0..close {
                    list[lo - 1].inc_sdt_close();
                }
            }
        }
        if same_container {
            let _ = self.join_with_next(story, &start.path, false);
        } else if let Some(e_idx) = end_anchor
            && start.path.len() < end.path.len()
        {
            // The end was inside a table that followed the start paragraph: it now sits right
            // after it; nothing more to join.
            let _ = e_idx;
        }
        self.clamp(start)
    }

    /// Applies `f` to character formatting from `start` to `end`.
    pub fn format_chars(&mut self, start: &Pos, end: &Pos, f: &dyn Fn(&mut CharProps)) {
        if start.story != end.story {
            return;
        }
        if start.same_para(end) {
            if let Some(p) = self.para_mut(start.story, &start.path) {
                p.format_range(start.off(), end.off().min(p.len()), f);
            }
            return;
        }
        for path in self.para_paths(start.story) {
            if path.as_slice() < start.path.as_slice() || path.as_slice() > end.path.as_slice() {
                continue;
            }
            let Some(p) = self.para_mut(start.story, &path) else { continue };
            let a = if path == start.path { start.off() } else { 0 };
            let b = if path == end.path { end.off().min(p.len()) } else { p.len() };
            p.format_range(a, b, f);
            // A fully selected paragraph's mark follows its text.
            if a == 0 && b == p.len() {
                let mut m = (*p.mark).clone();
                f(&mut m);
                p.mark = Arc::new(if m.link.is_some() { m.without_link() } else { m });
            }
        }
    }

    /// Paths of paragraphs touched by `start..=end`.
    pub fn paras_in(&self, start: &Pos, end: &Pos) -> Vec<Path> {
        if start.same_para(end) {
            return vec![start.path.clone()];
        }
        self.para_paths(start.story)
            .into_iter()
            .filter(|p| p.as_slice() >= start.path.as_slice() && p.as_slice() <= end.path.as_slice())
            .collect()
    }

    /// Applies `f` to paragraph properties of every paragraph touched by `start..=end`.
    pub fn format_paras(&mut self, start: &Pos, end: &Pos, f: &dyn Fn(&mut ParaProps)) {
        let (styles, numbering) = (self.styles.clone(), self.numbering.clone());
        for path in self.paras_in(start, end) {
            if let Some(p) = self.para_mut(start.story, &path) {
                let indents = |p: &ParaProps| [p.indent_left, p.indent_right, p.indent_first];
                let was = indents(&p.props);
                let space = (p.props.space_before, p.props.space_after);
                f(&mut p.props);
                // So does space before or after that in lines.
                if p.props.space_before != space.0 {
                    p.props.before_lines = p.props.space_before.and(styles.resolve_para(&p.props, &numbering).before_lines).map(|_| 0);
                }
                if p.props.space_after != space.1 {
                    p.props.after_lines = p.props.space_after.and(styles.resolve_para(&p.props, &numbering).after_lines).map(|_| 0);
                }
                // Indents that are set go before those in characters.
                let set = indents(&p.props);
                if set != was && styles.resolve_para(&p.props, &numbering).has_char_indents() {
                    if set[1] != was[1] {
                        p.props.indent_right_chars = set[1].map(|_| 0);
                    }
                    if (set[0], set[2]) != (was[0], was[2]) {
                        let zero = set[0].or(set[2]).map(|_| 0);
                        (p.props.indent_left_chars, p.props.indent_first_chars) = (zero, zero);
                    }
                }
            }
        }
    }

    /// Inserts `block` at `pos`: splitting the paragraph there if needed and keeping a paragraph
    /// after it. Returns a position inside/after the inserted block.
    pub fn insert_block(&mut self, pos: &Pos, block: Block) -> Pos {
        let Some(p) = self.para_at(pos) else { return pos.clone() };
        let (empty, at_start, at_end) = (p.is_empty(), pos.off() == 0, pos.off() >= p.len());
        let mut path = pos.path.clone();
        if empty || at_start {
            // Insert before this paragraph.
        } else {
            let after = self.split_paragraph(pos, false);
            path = after.path.clone();
            let _ = at_end;
        }
        let Some((list, idx)) = self.container_mut(pos.story, &path) else { return pos.clone() };
        list.insert(idx, block);
        let mut inside = path.clone();
        if let Some(Block::Table(_)) = list.get(idx) {
            inside.extend([0, 0, 0]);
            return Pos { story: pos.story, path: inside, offset: 0 };
        }
        *path.last_mut().unwrap() += 1;
        Pos { story: pos.story, path, offset: 0 }
    }

    /// Inserts a table of `rows`×`cols` at `pos`; the caret lands in its first cell.
    pub fn insert_table(&mut self, pos: &Pos, rows: usize, cols: usize) -> Pos {
        let width = self.section_at(pos.path[0] as usize).text_width();
        let mark = self.para_at(pos).map(|p| p.mark.clone()).unwrap_or_default();
        let t = Table::new(rows, cols, width, mark);
        self.insert_block(pos, Block::Table(Arc::new(t)))
    }

    /// The table containing paragraph `path`, as (table path, row, cell).
    pub fn enclosing_table(path: &[u32]) -> Option<(Path, usize, usize)> {
        if path.len() < 4 {
            return None;
        }
        let n = path.len();
        Some((path[..n - 3].into(), path[n - 3] as usize, path[n - 2] as usize))
    }

    pub fn table_mut(&mut self, story: Story, tpath: &[u32]) -> Option<&mut Table> {
        let blocks = self.story_mut(story)?;
        match block_at_mut(blocks, tpath)? {
            Block::Table(t) => {
                let t = Arc::make_mut(t);
                t.touch();
                Some(t)
            }
            _ => None,
        }
    }

    pub fn table(&self, story: Story, tpath: &[u32]) -> Option<&Table> {
        match block_at(self.story(story)?, tpath)? {
            Block::Table(t) => Some(t),
            _ => None,
        }
    }

    /// Inserts a row above/below row `r`, copying its cell layout.
    pub fn insert_row(&mut self, story: Story, tpath: &[u32], r: usize, below: bool) {
        let Some(t) = self.table_mut(story, tpath) else { return };
        let Some(src) = t.rows.get(r) else { return };
        let row = Row {
            props: RowProps { header: false, revisions: Vec::new(), sdt: None, ..src.props.clone() },
            cells: src
                .cells
                .iter()
                .map(|c| {
                    let mark = c.blocks.first().and_then(|b| b.as_para()).map(|p| p.mark.clone()).unwrap_or_default();
                    let mut props = CellProps { sdt: None, ..c.props.clone() };
                    if props.v_merge == VMerge::Restart && below {
                        props.v_merge = VMerge::Continue;
                    }
                    Cell { props, blocks: vec![Block::para(Paragraph::new("", mark))] }
                })
                .collect(),
        };
        t.rows.insert(if below { r + 1 } else { r }, row);
    }

    pub fn delete_row(&mut self, story: Story, tpath: &[u32], r: usize) -> bool {
        let Some(t) = self.table_mut(story, tpath) else { return false };
        if t.rows.len() <= 1 {
            return self.delete_table(story, tpath);
        }
        let r = r.min(t.rows.len() - 1);
        let gone = t.rows.remove(r);
        // A content control around other rows too stays around them.
        let left = SdtWrap::left_of(gone.props.sdt.as_deref());
        if !left.open.is_empty()
            && let Some(next) = t.rows.get_mut(r)
        {
            Arc::make_mut(next.props.sdt.get_or_insert_default()).open.splice(..0, left.open);
        }
        if left.close > 0
            && let Some(before) = r.checked_sub(1)
        {
            Arc::make_mut(t.rows[before].props.sdt.get_or_insert_default()).close += left.close;
        }
        true
    }

    /// Inserts a grid column left/right of grid column `col`, splitting widths evenly.
    pub fn insert_column(&mut self, story: Story, tpath: &[u32], col: usize, right: bool) {
        let Some(t) = self.table_mut(story, tpath) else { return };
        let at = if right { col + 1 } else { col };
        let total: i32 = t.grid.iter().sum();
        let n = t.grid.len() + 1;
        let w = total / n as i32;
        t.grid = vec![w; n];
        for ri in 0..t.rows.len() {
            let cols = t.cell_cols(ri);
            let row = &mut t.rows[ri];
            let ci = cols.iter().position(|&c| c >= at).unwrap_or(row.cells.len());
            let mark = row.cells.first().and_then(|c| c.blocks.first()).and_then(|b| b.as_para()).map(|p| p.mark.clone()).unwrap_or_default();
            row.cells.insert(ci, Cell::empty(w, mark));
            for c in &mut row.cells {
                c.props.width = TblWidth { w: w * c.span() as i32, kind: WidthType::Dxa };
            }
        }
    }

    pub fn delete_column(&mut self, story: Story, tpath: &[u32], col: usize) -> bool {
        let Some(t) = self.table_mut(story, tpath) else { return false };
        if t.grid.len() <= 1 {
            return self.delete_table(story, tpath);
        }
        let removed = t.grid.remove(col.min(t.grid.len() - 1));
        let total: i32 = t.grid.iter().sum::<i32>() + removed;
        let n = t.grid.len() as i32;
        for g in &mut t.grid {
            *g = total / n;
        }
        for ri in 0..t.rows.len() {
            let cols = t.cell_cols(ri);
            let row = &mut t.rows[ri];
            if let Some(ci) = cols.iter().rposition(|&c| c <= col) {
                if row.cells[ci].span() > 1 {
                    row.cells[ci].props.grid_span -= 1;
                } else if row.cells.len() > 1 {
                    row.cells.remove(ci);
                }
            }
            // The widths left share the table's.
            for c in &mut t.rows[ri].cells {
                if matches!(c.props.width.kind, WidthType::Dxa | WidthType::Auto) {
                    c.props.width = TblWidth { w: total / n * c.span() as i32, kind: WidthType::Dxa };
                }
            }
        }
        true
    }

    pub fn delete_table(&mut self, story: Story, tpath: &[u32]) -> bool {
        let Some((list, idx)) = self.container_mut(story, tpath) else { return false };
        list.remove(idx);
        if list.is_empty() || matches!(list.get(idx), None | Some(Block::Table(_))) {
            list.insert(idx, Block::para(Paragraph::default()));
        }
        true
    }

    /// Merges the cells of table `tpath` from (row, grid column) `a` to `b` inclusive: cells in a
    /// row join by spanning columns, rows by vertical merge; content moves to the first cell.
    /// Returns a position in the merged cell.
    pub fn merge_cells(&mut self, story: Story, tpath: &[u32], a: (usize, usize), b: (usize, usize)) -> Option<Pos> {
        let (r0, g0) = a;
        let (r1, g1) = b;
        let t = self.table_mut(story, tpath)?;
        let nonempty = |b: &Block| b.as_para().is_none_or(|p| !p.text.is_empty());
        let mut moved: Vec<Block> = Vec::new();
        for r in r0..=r1.min(t.rows.len().saturating_sub(1)) {
            let cols = t.cell_cols(r);
            let idx: Vec<usize> = (0..t.rows[r].cells.len()).filter(|&i| cols[i] >= g0 && cols[i] <= g1).collect();
            let Some(&first) = idx.first() else { continue };
            let row = &mut t.rows[r];
            let span: u16 = idx.iter().map(|&i| row.cells[i].span() as u16).sum();
            let width: i32 = idx.iter().map(|&i| row.cells[i].props.width.w).sum();
            let mut extra: Vec<Block> = Vec::new();
            for &i in idx.iter().skip(1).rev() {
                let c = row.cells.remove(i);
                extra.splice(0..0, c.blocks);
            }
            let cell = &mut row.cells[first];
            cell.props.grid_span = span;
            cell.props.width.w = width;
            cell.blocks.extend(extra.into_iter().filter(nonempty));
            if cell.blocks.len() > 1 && !nonempty(&cell.blocks[0]) {
                cell.blocks.remove(0);
            }
            if r1 > r0 {
                if r == r0 {
                    cell.props.v_merge = VMerge::Restart;
                } else {
                    cell.props.v_merge = VMerge::Continue;
                    let mark = cell.blocks.first().and_then(|b| b.as_para()).map(|p| p.mark.clone()).unwrap_or_default();
                    let blocks = std::mem::replace(&mut cell.blocks, vec![Block::para(Paragraph::new("", mark))]);
                    moved.extend(blocks.into_iter().filter(nonempty));
                }
            }
        }
        let ci = t.cell_cols(r0).iter().position(|&g| g == g0)?;
        let c = t.rows[r0].cells.get_mut(ci)?;
        if !moved.is_empty() {
            c.blocks.extend(moved);
            if c.blocks.len() > 1 && !nonempty(&c.blocks[0]) {
                c.blocks.remove(0);
            }
        }
        t.touch();
        let mut p: Path = tpath.iter().copied().collect();
        p.extend([r0 as u32, ci as u32, 0]);
        Some(Pos { story, path: p, offset: 0 })
    }

    /// Splits a merged cell (row `r`, cell `c`) back into single cells.
    pub fn unmerge_cell(&mut self, story: Story, tpath: &[u32], r: usize, c: usize) {
        let Some(t) = self.table_mut(story, tpath) else { return };
        let Some(cell) = t.rows.get(r).and_then(|row| row.cells.get(c)) else { return };
        let g = t.cell_cols(r)[c];
        let (span, vm) = (cell.span(), cell.props.v_merge);
        let split = |row: &mut Row, i: usize| {
            let cell = &mut row.cells[i];
            let n = cell.span();
            if n > 1 {
                let w = cell.props.width.w / n as i32;
                cell.props.grid_span = 1;
                cell.props.width.w = w;
                let props = CellProps { v_merge: VMerge::None, ..cell.props.clone() };
                let mark = cell.blocks.first().and_then(|b| b.as_para()).map(|p| p.mark.clone()).unwrap_or_default();
                for k in 1..n {
                    let mut nc = Cell::empty(w, mark.clone());
                    nc.props = props.clone();
                    row.cells.insert(i + k, nc);
                }
            }
        };
        if span > 1 {
            split(&mut t.rows[r], c);
        }
        if vm == VMerge::Restart {
            t.rows[r].cells[c].props.v_merge = VMerge::None;
            for rr in r + 1..t.rows.len() {
                let cols = t.cell_cols(rr);
                let Some(i) = cols.iter().position(|&x| x == g) else { break };
                if t.rows[rr].cells[i].props.v_merge != VMerge::Continue {
                    break;
                }
                t.rows[rr].cells[i].props.v_merge = VMerge::None;
                if span > 1 {
                    split(&mut t.rows[rr], i);
                }
            }
        }
        t.touch();
    }
}

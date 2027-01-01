//! Microsoft Word field evaluation engine (`w:fldSimple` and complex `begin`/`separate`/`end`
//! fields): `PAGE`, `NUMPAGES`, `SECTION`, `SECTIONPAGES`, `STYLEREF`, `PAGEREF`, `REF`, `SEQ`,
//! `TITLE`, `AUTHOR`, `SUBJECT`, `KEYWORDS`, `COMMENTS`, `DOCPROPERTY`, `NUMWORDS`, `NUMCHARS`,
//! `IF`, `= <formula>`, `DATE`/`TIME`/`CREATEDATE`/`SAVEDATE`, `FILENAME`, plus Word `\*`, `\#`,
//! and `\@` switches.
//!
//! Designed for zero overhead on documents without fields: [`FieldState::prepare`] short-circuits
//! immediately when no story contains any [`Inline::Field`].

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use quire_model::*;
use rustc_hash::{FxHashMap, FxHasher};

use crate::LineBox;
use crate::math::Piece;

/// Per-page context passed when laying out headers, footers, or updating fields.
#[derive(Clone, Copy, Debug)]
pub struct PageInfo<'a> {
    pub page: &'a str,
    /// The chapter `page` starts with, and its separator.
    pub chapter: &'a str,
    pub num_pages: &'a str,
    pub page_num: u32,
    pub total_pages: u32,
    pub section: u32,
    pub section_pages: u32,
    pub page_idx: usize,
}

impl<'a> PageInfo<'a> {
    pub fn hash_value(&self) -> u64 {
        let mut h = FxHasher::default();
        self.page.hash(&mut h);
        self.num_pages.hash(&mut h);
        self.section.hash(&mut h);
        self.section_pages.hash(&mut h);
        self.page_idx.hash(&mut h);
        h.finish() | 1
    }
}

/// What a `STYLEREF` to one paragraph can show (measured in Word): its text; with `\n` its
/// number, which is the label without a full stop at its end, or `0` if it has none; with `\r` or
/// `\w` that after its ancestors' numbers in the list; each also with `\t`, which leaves out the
/// words around the numbers (see `suppressed_number`).
#[derive(Clone, Debug, Default, Hash)]
pub struct StyleRefText {
    pub text: String,
    pub number: String,
    pub context: String,
    pub suppressed: String,
    pub context_suppressed: String,
}

impl StyleRefText {
    fn plain(text: String) -> Self {
        StyleRefText { number: "0".into(), context: "0".into(), suppressed: "0".into(), context_suppressed: "0".into(), text }
    }
}

/// Precomputed document-level state for evaluating Word fields during layout.
#[derive(Default)]
pub struct FieldState {
    pub active: bool,
    pub has_styleref: bool,
    pub has_pageref: bool,
    pub hash: u64,
    /// Bookmark name (lowercased) -> plain text inside bookmark range.
    pub bookmarks: FxHashMap<String, String>,
    /// Bookmark name (lowercased) -> 1-based rendered page number.
    pub bookmark_pages: FxHashMap<String, u32>,
    /// Bookmark name (lowercased) -> the page number as its section formats it (`pgNumType`).
    pub bookmark_labels: FxHashMap<String, String>,
    /// `(para.rev, obj_idx)` -> sequence number (`None` if hidden with `\h`).
    pub seq_values: FxHashMap<(u64, u16), Option<u32>>,
    /// Core & custom document properties (lowercased key -> value).
    pub doc_props: FxHashMap<String, String>,
    pub num_words: usize,
    pub num_chars: usize,
    /// Per rendered page (0-based): lowercased style id/name -> `(first_on_page, last_on_page)`.
    pub page_stylerefs: Vec<FxHashMap<String, (StyleRefText, StyleRefText)>>,
    /// The styles (lowercased ids and names) of the text in the body, when `STYLEREF` fields need them.
    pub used_styles: rustc_hash::FxHashSet<String>,
    /// Every bookmark name (lowercased) in the body, when `REF` fields need them.
    pub bookmark_names: rustc_hash::FxHashSet<String>,
    /// Bookmarks (lowercased) whose text is known in full: within a paragraph, without objects or
    /// tracked changes. `REF` shows it whatever result was saved.
    pub plain_bookmarks: FxHashMap<String, String>,
    /// `bookmark_pages` holds the rendered pages: `PAGEREF` shows them (as Word does on printing).
    pub pages_ready: bool,
}

impl FieldState {
    pub fn clear(&mut self) {
        self.active = false;
        self.has_styleref = false;
        self.has_pageref = false;
        self.hash = 0;
        self.bookmarks.clear();
        self.bookmark_names.clear();
        self.plain_bookmarks.clear();
        self.pages_ready = false;
        self.bookmark_pages.clear();
        self.bookmark_labels.clear();
        self.seq_values.clear();
        self.doc_props.clear();
        self.num_words = 0;
        self.num_chars = 0;
        self.page_stylerefs.clear();
        self.used_styles.clear();
    }

    /// Scans the document once to populate field evaluation state. Does virtually no work when
    /// the document contains no fields.
    pub fn prepare(&mut self, doc: &Document) {
        self.clear();
        let mut need_bookmarks = false;
        let mut need_seq = false;
        let mut need_props = false;
        let mut need_counts = false;

        fn scan_blocks(
            blocks: &[Block],
            active: &mut bool,
            has_styleref: &mut bool,
            has_pageref: &mut bool,
            need_bookmarks: &mut bool,
            need_seq: &mut bool,
            need_props: &mut bool,
            need_counts: &mut bool,
        ) {
            for b in blocks {
                match b {
                    Block::Para(p) => {
                        for o in &p.objects {
                            if let Inline::Shape(d) = o {
                                for part in &d.parts {
                                    scan_blocks(&part.text, active, has_styleref, has_pageref, need_bookmarks, need_seq, need_props, need_counts);
                                }
                            }
                            if let Inline::Field(f) = o {
                                *active = true;
                                let cmd = field_cmd(&f.instr);
                                match cmd.as_str() {
                                    "STYLEREF" => *has_styleref = true,
                                    "PAGEREF" => {
                                        *has_pageref = true;
                                        *need_bookmarks = true;
                                    }
                                    "REF" => *need_bookmarks = true,
                                    "SEQ" => *need_seq = true,
                                    "TITLE" | "AUTHOR" | "SUBJECT" | "KEYWORDS" | "COMMENTS"
                                    | "DOCPROPERTY" | "CREATEDATE" | "SAVEDATE" | "FILENAME" => *need_props = true,
                                    "NUMWORDS" | "NUMCHARS" => *need_counts = true,
                                    _ => {}
                                }
                            }
                        }
                    }
                    Block::Table(t) => {
                        for r in &t.rows {
                            for c in &r.cells {
                                scan_blocks(&c.blocks, active, has_styleref, has_pageref, need_bookmarks, need_seq, need_props, need_counts);
                            }
                        }
                    }
                }
            }
        }

        for story in doc.stories() {
            if let Some(blocks) = doc.story(story) {
                scan_blocks(
                    blocks,
                    &mut self.active,
                    &mut self.has_styleref,
                    &mut self.has_pageref,
                    &mut need_bookmarks,
                    &mut need_seq,
                    &mut need_props,
                    &mut need_counts,
                );
            }
        }
        if !self.active {
            return;
        }

        if need_props {
            self.load_doc_props(doc);
        }
        if need_bookmarks {
            // Bookmarks anywhere a REF can point: every story and text boxes inside drawings.
            fn names(blocks: &[Block], out: &mut rustc_hash::FxHashSet<String>) {
                for b in blocks {
                    match b {
                        Block::Para(p) => {
                            for m in &p.markers {
                                if let MarkerKind::BookmarkStart { name, .. } = &m.kind {
                                    out.insert(name.to_ascii_lowercase());
                                }
                            }
                            for o in &p.objects {
                                if let Inline::Shape(d) = o {
                                    for part in &d.parts {
                                        names(&part.text, out);
                                    }
                                }
                            }
                        }
                        Block::Table(t) => {
                            for r in &t.rows {
                                for c in &r.cells {
                                    names(&c.blocks, out);
                                }
                            }
                        }
                    }
                }
            }
            for story in doc.stories() {
                if let Some(blocks) = doc.story(story) {
                    names(blocks, &mut self.bookmark_names);
                }
            }
        }
        if self.has_styleref {
            fn used<'a>(blocks: &'a [Block], doc: &'a Document, out: &mut rustc_hash::FxHashSet<&'a str>) {
                for b in blocks {
                    match b {
                        Block::Para(p) if !p.plain_text().trim().is_empty() => {
                            out.extend(doc.styles.para_style_id(&p.props));
                            out.extend(p.runs.iter().filter_map(|r| r.props.style.as_deref()));
                        }
                        Block::Para(_) => {}
                        Block::Table(t) => t.rows.iter().flat_map(|r| &r.cells).for_each(|c| used(&c.blocks, doc, out)),
                    }
                }
            }
            let mut ids = Default::default();
            used(&doc.body, doc, &mut ids);
            self.used_styles = ids.into_iter().flat_map(|id| style_keys(doc, id)).collect();
        }
        if need_seq {
            self.number_sequences(&doc.body, doc, &mut FxHashMap::default());
        }
        if need_bookmarks || need_counts {
            let mut open_bm: Vec<(u32, String, String)> = Vec::new();
            self.walk_body(&doc.body, need_bookmarks, need_counts, &mut open_bm);
            for (_, name, text) in open_bm {
                if !text.is_empty() {
                    self.bookmarks.entry(name.to_ascii_lowercase()).or_insert(text);
                }
            }
        }
        self.rehash();
    }

    /// Populates rendered-page lookups (`STYLEREF`, `PAGEREF`) after body pagination finishes
    /// and before headers/footers are stamped.
    /// `labels[i]` is page `i`'s number as printed (see [`page_number_text`]).
    pub fn finish_pages(&mut self, doc: &Document, pages: &[crate::Page], labels: &[String]) {
        if !self.active || (!self.has_styleref && !self.has_pageref) {
            return;
        }
        self.bookmark_pages.clear();
        self.bookmark_labels.clear();
        self.page_stylerefs.clear();
        self.pages_ready = self.has_pageref;
        if self.has_styleref {
            self.page_stylerefs.resize_with(pages.len(), FxHashMap::default);
        }
        // The last label at each level of each list, whole and without its words, for
        // `STYLEREF \r` and `\w`.
        let mut ancestors: FxHashMap<(i32, u8), (String, String)> = FxHashMap::default();
        for (pi, page) in pages.iter().enumerate() {
            for it in &page.items {
                let crate::Item::Para(pp) = it else { continue };
                if pp.story != Story::Body {
                    continue;
                }
                let Some(para) = doc.para(pp.story, &pp.path) else { continue };
                if self.has_pageref {
                    for m in &para.markers {
                        if let MarkerKind::BookmarkStart { name, .. } = &m.kind
                            && bookmark_line(&para.text, &pp.layout.lines, m.at as usize).is_some_and(|i| pp.lines.contains(&(i as u32)))
                        {
                            let key = name.to_ascii_lowercase();
                            self.bookmark_pages.entry(key.clone()).or_insert(page.number);
                            self.bookmark_labels.entry(key).or_insert_with(|| labels.get(pi).cloned().unwrap_or_else(|| page.number.to_string()));
                        }
                    }
                }
                if self.has_styleref {
                    // This paragraph's number and context, from its label. The context puts the
                    // nearest ancestor's number before it, and so on up, leaving out the levels
                    // a number already there shows (`%1.%2` needs none, `%2` alone does).
                    let numbered = pp.layout.label.as_ref().and_then(|label| {
                        let nr = doc.styles.resolve_para(&para.props, &doc.numbering).numbering.flatten()?;
                        let template = |level: u8| doc.numbering.level(nr.num_id, level).map(|l| l.text.to_string()).unwrap_or_default();
                        let full = label.0.text.to_string();
                        let own = template(nr.level);
                        let suppressed = suppressed_number(&full, &own);
                        let list = doc.numbering.abstract_of(nr.num_id);
                        let (mut context, mut context_suppressed) = (full.clone(), suppressed.clone());
                        let mut shown = own;
                        for level in (0..nr.level).rev() {
                            if !shown.contains(&format!("%{}", level + 1)) && let Some((n, s)) = ancestors.get(&(list, level)) {
                                // A full stop goes before punctuation: `1.` and `(a)` give `1(a)`.
                                for (to, n) in [(&mut context, n), (&mut context_suppressed, s)] {
                                    let n = n.strip_suffix('.').filter(|_| to.starts_with(|c: char| c.is_ascii_punctuation())).unwrap_or(n);
                                    to.insert_str(0, n);
                                }
                                shown += &template(level);
                            }
                        }
                        let own = (full.clone(), suppressed.clone());
                        // Only the last full stop goes.
                        let [number, context, suppressed, context_suppressed] = [full, context, suppressed, context_suppressed].map(|t| t.strip_suffix('.').map(str::to_owned).unwrap_or(t));
                        Some((list, nr.level, own, StyleRefText { text: String::new(), number, context, suppressed, context_suppressed }))
                    });
                    if let Some(sid) = doc.styles.para_style_id(&para.props) {
                        let text = para.plain_text().trim().to_owned();
                        if !text.is_empty() {
                            let mut entry = numbered.as_ref().map(|(.., e)| e.clone()).unwrap_or_else(|| StyleRefText::plain(text.clone()));
                            entry.text = text;
                            let map = &mut self.page_stylerefs[pi];
                            for k in style_keys(doc, sid) {
                                map.entry(k)
                                    .and_modify(|e| e.1 = entry.clone())
                                    .or_insert_with(|| (entry.clone(), entry.clone()));
                            }
                        }
                    }
                    if let Some((list, level, own, _)) = numbered
                        && pp.lines.start == 0
                    {
                        ancestors.retain(|&(l, lv), _| l != list || lv <= level);
                        ancestors.insert((list, level), own);
                    }
                }
                // Character styles: the text of each stretch of runs in the style.
                if self.has_styleref && pp.lines.start < pp.lines.end {
                    let on_page = pp.layout.lines[pp.lines.start as usize].bytes.start as usize..pp.layout.lines[pp.lines.end as usize - 1].bytes.end as usize;
                    let mut i = 0;
                    while i < para.runs.len() {
                        let Some(cs) = para.runs[i].props.style.clone() else {
                            i += 1;
                            continue;
                        };
                        let start = para.run_range(i).start;
                        let mut end = para.run_range(i).end;
                        while i + 1 < para.runs.len() && para.runs[i + 1].props.style.as_ref() == Some(&cs) {
                            i += 1;
                            end = para.run_range(i).end;
                        }
                        i += 1;
                        let (start, end) = (start.max(on_page.start), end.min(on_page.end));
                        if start >= end {
                            continue;
                        }
                        let text: String = para.text[start..end].chars().filter(|c| *c != OBJ).collect::<String>().trim().to_owned();
                        if text.is_empty() {
                            continue;
                        }
                        let entry = StyleRefText::plain(text);
                        let map = &mut self.page_stylerefs[pi];
                        for k in style_keys(doc, &cs) {
                            map.entry(k)
                                .and_modify(|e| e.1 = entry.clone())
                                .or_insert_with(|| (entry.clone(), entry.clone()));
                        }
                    }
                }
            }
        }
        self.rehash();
    }

    fn rehash(&mut self) {
        // A field's own paragraph revision need not change when its source
        // changes. Include the resolved values, even for same-size edits.
        fn entries<T: Hash>(h: &mut FxHasher, values: impl ExactSizeIterator<Item = T>) {
            values.len().hash(h);
            for value in values {
                value.hash(h);
            }
        }
        let mut h = FxHasher::default();
        self.num_words.hash(&mut h);
        self.num_chars.hash(&mut h);
        entries(&mut h, self.bookmarks.iter());
        entries(&mut h, self.bookmark_names.iter());
        let mut plain: Vec<_> = self.plain_bookmarks.iter().collect();
        plain.sort();
        plain.hash(&mut h);
        entries(&mut h, self.bookmark_pages.iter());
        entries(&mut h, self.bookmark_labels.iter());
        let mut numbers: Vec<_> = self.seq_values.iter().collect();
        numbers.sort();
        numbers.hash(&mut h);
        entries(&mut h, self.doc_props.iter());
        entries(&mut h, self.used_styles.iter());
        self.page_stylerefs.len().hash(&mut h);
        for page in &self.page_stylerefs {
            entries(&mut h, page.iter());
        }
        self.pages_ready.hash(&mut h);
        self.hash = h.finish() | 1;
    }

    fn load_doc_props(&mut self, doc: &Document) {
        if let Some(t) = &doc.title {
            self.doc_props.insert("title".into(), t.to_string());
        }
        if let Some(part) = doc.preserved.parts.iter().find(|p| &*p.path == "docProps/core.xml")
            && let Ok(xml) = std::str::from_utf8(part.data.bytes())
        {
            for (tag, key) in [
                ("dc:title", "title"),
                ("dc:creator", "author"),
                ("dc:subject", "subject"),
                ("cp:keywords", "keywords"),
                ("dc:description", "comments"),
                ("cp:lastModifiedBy", "lastsavedby"),
                ("dcterms:created", "createdate"),
                ("dcterms:modified", "savedate"),
            ] {
                if let Some(val) = extract_xml_text(xml, tag)
                    && !val.is_empty()
                {
                    self.doc_props.insert(key.into(), val);
                }
            }
        }
        if let Some(part) = doc.preserved.parts.iter().find(|p| &*p.path == "docProps/custom.xml")
            && let Ok(xml) = std::str::from_utf8(part.data.bytes())
        {
            parse_custom_props(xml, &mut self.doc_props);
        }
    }

    /// The numbers of the `SEQ` fields in reading order, those in text boxes where the box is
    /// anchored. Deleted ones don't count, and one with `\s` starts anew after each heading up to
    /// its level (measured in Word).
    fn number_sequences(&mut self, blocks: &[Block], doc: &Document, counters: &mut FxHashMap<String, (u32, u32)>) {
        for b in blocks {
            match b {
                Block::Para(p) => {
                    if let Some(level) = heading_level(doc, p) {
                        counters.values_mut().for_each(|c| c.1 = c.1.min(level));
                    }
                    let at = p.text.char_indices().filter(|c| c.1 == OBJ).map(|c| c.0);
                    for (oi, (o, at)) in p.objects.iter().zip(at).enumerate() {
                        match o {
                            Inline::Shape(d) => d.parts.iter().for_each(|part| self.number_sequences(&part.text, doc, counters)),
                            Inline::Field(f) if field_cmd(&f.instr) == "SEQ" && !p.props_at(at + 1).rev.as_ref().is_some_and(|r| r.kind == RevKind::Delete) => {
                                if let Some(val) = eval_seq_step(&f.instr, counters) {
                                    self.seq_values.insert((p.rev, oi as u16), val);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Block::Table(t) => t.rows.iter().flat_map(|r| &r.cells).for_each(|c| self.number_sequences(&c.blocks, doc, counters)),
            }
        }
    }

    fn walk_body(
        &mut self,
        blocks: &[Block],
        need_bookmarks: bool,
        need_counts: bool,
        open_bm: &mut Vec<(u32, String, String)>,
    ) {
        for b in blocks {
            match b {
                Block::Para(p) => {
                    if need_counts {
                        let plain = p.plain_text();
                        self.num_words += plain.split_whitespace().count();
                        self.num_chars += plain.chars().filter(|c| !c.is_whitespace()).count();
                    }
                    if need_bookmarks && (!p.markers.is_empty() || !open_bm.is_empty()) {
                        let mut events: Vec<(usize, &MarkerKind)> = p.markers.iter().map(|m| (m.at as usize, &m.kind)).collect();
                        events.sort_by_key(|(at, _)| *at);
                        let mut prev = 0usize;
                        for (at, kind) in events {
                            let at = at.min(p.text.len());
                            if at > prev && !open_bm.is_empty() {
                                let chunk: String = p.text[prev..at].chars().filter(|&c| c != OBJ).collect();
                                for (_, _, buf) in open_bm.iter_mut() {
                                    buf.push_str(&chunk);
                                }
                            }
                            prev = at;
                            match kind {
                                MarkerKind::BookmarkStart { id, name } => {
                                    open_bm.push((*id, name.to_string(), String::new()));
                                }
                                MarkerKind::BookmarkEnd { id } => {
                                    if let Some(pos) = open_bm.iter().position(|(bid, _, _)| bid == id) {
                                        let (_, name, text) = open_bm.remove(pos);
                                        self.bookmarks.insert(name.to_ascii_lowercase(), text);
                                    }
                                }
                                _ => {}
                            }
                        }
                        if prev < p.text.len() && !open_bm.is_empty() {
                            let chunk: String = p.text[prev..].chars().filter(|&c| c != OBJ).collect();
                            for (_, _, buf) in open_bm.iter_mut() {
                                buf.push_str(&chunk);
                            }
                        }
                    }
                    if need_bookmarks {
                        for m in &p.markers {
                            let MarkerKind::BookmarkStart { id, name } = &m.kind else { continue };
                            let Some(end) = p.markers.iter().find(|e| matches!(&e.kind, MarkerKind::BookmarkEnd { id: end } if end == id)) else { continue };
                            let (a, b) = (m.at as usize, (end.at as usize).min(p.text.len()));
                            let changed = |i: usize| p.runs[i].props.rev.is_some() && p.run_range(i).start < b && p.run_range(i).end > a;
                            if a < b && !p.text[a..b].contains(OBJ) && !(0..p.runs.len()).any(changed) {
                                self.plain_bookmarks.entry(name.to_ascii_lowercase()).or_insert_with(|| p.text[a..b].to_owned());
                            }
                        }
                    }
                }
                Block::Table(t) => {
                    for r in &t.rows {
                        for c in &r.cells {
                            self.walk_body(&c.blocks, need_bookmarks, need_counts, open_bm);
                        }
                    }
                }
            }
        }
    }
}

/// Evaluates `field` to its display text.
///
/// - Page-dependent fields (`PAGE`, `NUMPAGES`, `SECTION`, `SECTIONPAGES`, `STYLEREF`) always
///   evaluate live when `page` is supplied.
/// - Other fields evaluate live when `force` is true or `field.result` is empty, preserving Word's
///   saved cached result otherwise. Formula (`=`) fields always preserve the cached result, even
///   when it is empty: Word does not calculate them while opening or printing.
pub fn eval_field(
    field: &Field,
    para_rev: u64,
    obj_idx: u16,
    state: &FieldState,
    page: Option<&PageInfo>,
    force: bool,
) -> Arc<str> {
    let instr = field.instr.trim();
    if instr.is_empty() {
        return match (&field.kind, page) {
            (FieldKind::Page, Some(p)) => p.page.into(),
            (FieldKind::NumPages, Some(p)) => p.num_pages.into(),
            _ => field.result.clone(),
        };
    }

    let parsed = parse_instr(instr);
    let cmd = parsed.cmd.as_str();

    // Word preserves the cached result of formula fields when it opens or prints a document,
    // including an empty cached result. Unlike IF, references, and date fields, a formula field
    // with no saved result is not evaluated as part of layout.
    if cmd == "=" && !force {
        return field.result.clone();
    }

    // 1. Always-live page-dependent fields.
    if let Some(p) = page {
        match cmd {
            "PAGE" => {
                let raw = if let Some(sw) = &parsed.format_switch {
                    format_number_switch(p.page_num, sw).map_or_else(|| p.page.to_owned(), |n| format!("{}{n}", p.chapter))
                } else {
                    p.page.to_owned()
                };
                return apply_case_switch(raw, parsed.format_switch.as_deref()).into();
            }
            "NUMPAGES" => {
                let raw = if let Some(sw) = &parsed.format_switch {
                    format_number_switch(p.total_pages, sw).unwrap_or_else(|| p.num_pages.to_owned())
                } else {
                    p.num_pages.to_owned()
                };
                return apply_case_switch(raw, parsed.format_switch.as_deref()).into();
            }
            "SECTION" => {
                let raw = parsed
                    .format_switch
                    .as_deref()
                    .and_then(|sw| format_number_switch(p.section, sw))
                    .unwrap_or_else(|| p.section.to_string());
                return apply_case_switch(raw, parsed.format_switch.as_deref()).into();
            }
            "SECTIONPAGES" => {
                let raw = parsed
                    .format_switch
                    .as_deref()
                    .and_then(|sw| format_number_switch(p.section_pages, sw))
                    .unwrap_or_else(|| p.section_pages.to_string());
                return apply_case_switch(raw, parsed.format_switch.as_deref()).into();
            }
            "STYLEREF" => {
                if let Some(style_arg) = parsed.args.first() {
                    let last = parsed.has_flag('l');
                    if let Some(found) = lookup_styleref(state, p.page_idx, style_arg, last) {
                        // `\n` the number, `\r`/`\w` the number in context, `\t` with either
                        // drops the non-delimiter text; `\t` alone leaves the text.
                        let found = match (parsed.has_flag('n'), parsed.has_flag('r') || parsed.has_flag('w'), parsed.has_flag('t')) {
                            (_, true, true) => found.context_suppressed,
                            (_, true, false) => found.context,
                            (true, false, true) => found.suppressed,
                            (true, false, false) => found.number,
                            _ => found.text,
                        };
                        return apply_case_switch(found, parsed.format_switch.as_deref()).into();
                    }
                    // No text in that style anywhere: Word's message.
                    if !state.page_stylerefs.is_empty() || state.active && !state.used_styles.contains(&style_arg.trim().to_ascii_lowercase()) {
                        return format!("Error! Use the Home tab to apply {} to the text that you want to appear here.", style_arg.trim()).into();
                    }
                }
                return field.result.clone();
            }
            _ => {}
        }
    } else if field.kind == FieldKind::Page || field.kind == FieldKind::NumPages {
        return field.result.clone();
    }

    // Fields that only assign a bookmark's text, mark an entry or instruct the printer show
    // nothing, whatever result was saved (measured in Word; it stays in the model).
    if matches!(cmd, "SET" | "ASK" | "TC" | "XE" | "TA" | "RD" | "PRIVATE" | "PRINT") {
        return "".into();
    }
    // { MACROBUTTON macro display text }: Word shows the display text, not a saved result.
    if matches!(cmd, "MACROBUTTON" | "GOTOBUTTON") {
        let rest = field.instr.trim_start().trim_start_matches(|c: char| !c.is_whitespace()).trim_start();
        let display = rest.trim_start_matches(|c: char| !c.is_whitespace()).trim_start();
        if !display.is_empty() {
            return display.into();
        }
    }
    // A drop-down shows the list entry it's set to (its result, else its default, else the first),
    // whatever result text was saved (measured in Word).
    if cmd == "FORMDROPDOWN"
        && let Some(form) = field.form.as_deref()
    {
        let entries = list_entries(form);
        let idx = ff_tag(form, "<w:result").or_else(|| ff_tag(form, "<w:default")).and_then(|t| ff_attr(t, "w:val")).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        if let Some(e) = entries.get(idx) {
            return e.as_str().into();
        }
    }

    // 2. Word refreshes cross-references when it prints (and exports): page references from the
    //    laid-out pages, and either kind to its error when the bookmark is gone.
    if cmd == "PAGEREF"
        && state.pages_ready
        && let Some(bm) = parsed.args.first()
        && !state.bookmark_names.contains(&bm.to_ascii_lowercase())
    {
        return "Error! Bookmark not defined.".into();
    }
    if cmd == "REF"
        && let Some(bm) = parsed.args.first()
        && !state.bookmark_names.contains(&bm.to_ascii_lowercase())
    {
        return "Error! Reference source not found.".into();
    }
    if cmd == "REF"
        && parsed.flags.iter().all(|(c, _)| c.eq_ignore_ascii_case(&'h'))
        && let Some(text) = parsed.args.first().and_then(|bm| state.plain_bookmarks.get(&bm.to_ascii_lowercase()))
    {
        return apply_case_switch(text.clone(), parsed.format_switch.as_deref()).into();
    }
    let force = force || (cmd == "PAGEREF" && state.pages_ready) || (cmd == "SEQ" && state.seq_values.contains_key(&(para_rev, obj_idx)));

    // 3. Document / expression / metadata fields: preserve Word's saved result unless empty or forced.
    if !force && !field.result.is_empty() {
        return field.result.clone();
    }

    let computed: Option<String> = match cmd {
        "=" => {
            let expr = strip_switches(instr.strip_prefix('=').unwrap_or("").trim());
            eval_formula(&expr).map(|v| {
                if let Some(pic) = &parsed.num_pic {
                    format_num_picture(v, pic)
                } else {
                    format_plain_number(v)
                }
            })
        }
        "IF" => eval_if(&parsed.args),
        "REF" => parsed.args.first().and_then(|bm| state.bookmarks.get(&bm.to_ascii_lowercase()).cloned()),
        "PAGEREF" => parsed.args.first().and_then(|bm| {
            let key = bm.to_ascii_lowercase();
            let pnum = *state.bookmark_pages.get(&key)?;
            let mut s = parsed
                .format_switch
                .as_deref()
                .and_then(|sw| format_number_switch(pnum, sw))
                .or_else(|| state.bookmark_labels.get(&key).cloned())
                .unwrap_or_else(|| pnum.to_string());
            if parsed.has_flag('p') && let Some(cur) = page {
                if pnum < cur.page_num {
                    s = "above".into();
                } else if pnum > cur.page_num {
                    s = "below".into();
                }
            }
            Some(s)
        }),
        "SEQ" => match state.seq_values.get(&(para_rev, obj_idx)) {
            Some(Some(n)) => Some(
                parsed
                    .format_switch
                    .as_deref()
                    .and_then(|sw| format_number_switch(*n, sw))
                    .unwrap_or_else(|| n.to_string()),
            ),
            Some(None) => Some(String::new()),
            None => None,
        },
        "TITLE" => state.doc_props.get("title").cloned(),
        "AUTHOR" => state.doc_props.get("author").cloned(),
        "SUBJECT" => state.doc_props.get("subject").cloned(),
        "KEYWORDS" => state.doc_props.get("keywords").cloned(),
        "COMMENTS" => state.doc_props.get("comments").cloned(),
        "FILENAME" => state.doc_props.get("title").cloned(),
        "DOCPROPERTY" => parsed.args.first().and_then(|k| state.doc_props.get(&k.to_ascii_lowercase()).cloned()),
        "NUMWORDS" => Some(format_int_with_switches(state.num_words as u32, &parsed)),
        "NUMCHARS" => Some(format_int_with_switches(state.num_chars as u32, &parsed)),
        "CREATEDATE" => state.doc_props.get("createdate").map(|iso| format_iso_date(iso, parsed.date_pic.as_deref())),
        "SAVEDATE" => state.doc_props.get("savedate").map(|iso| format_iso_date(iso, parsed.date_pic.as_deref())),
        "DATE" | "TIME" => {
            let default_pic = if cmd == "TIME" { "h:mm AM/PM" } else { "M/d/yyyy" };
            let pic = parsed.date_pic.as_deref().unwrap_or(default_pic);
            Some(format_now_utc(pic))
        }
        _ => None,
    };

    match computed {
        Some(s) => apply_case_switch(s, parsed.format_switch.as_deref()).into(),
        None => field.result.clone(),
    }
}

/// What a page number says where its section's format is `none`.
pub const UNPRINTABLE: &str = "Error! Number cannot be represented in specified format.";

/// How many lines of a header's or footer's paragraph show. From the one with a page number that
/// can't be printed on, none do, and they take no room (measured in Word).
pub(crate) fn printable_lines(para: &Paragraph, lines: &[LineBox], page: Option<&PageInfo>) -> usize {
    if page.is_none_or(|p| p.page != UNPRINTABLE) {
        return lines.len();
    }
    let numbers = |o: &Inline| matches!(o, Inline::Field(f) if f.kind == FieldKind::Page && parse_instr(&f.instr).format_switch.is_none());
    let field = para.text.char_indices().filter(|c| c.1 == OBJ).zip(&para.objects).find(|(_, o)| numbers(o));
    field.and_then(|((at, _), _)| lines.iter().position(|l| l.bytes.contains(&(at as u32)))).unwrap_or(lines.len())
}

/// What goes before the number of each of the `pages` as its section has it (`w:chapStyle`): the
/// number of the last heading of a level up to its end, or else of the document's first, without
/// what's around it, and a separator (measured in Word).
pub fn page_chapters(doc: &Document, pages: &[crate::Page]) -> Vec<String> {
    let sections = doc.sections();
    let wanted = |p: &crate::Page| sections.get(p.section as usize).and_then(|s| s.1.page_num_chapter);
    let mut out = vec![String::new(); pages.len()];
    let mut levels: Vec<u8> = pages.iter().filter_map(|p| wanted(p).map(|c| c.0)).collect();
    levels.sort_unstable();
    levels.dedup();
    for level in levels {
        let name = format!("heading {level}");
        let number = |pp: &crate::ParaPlace| {
            let (label, _) = pp.layout.label.as_ref().filter(|_| pp.story == Story::Body && pp.lines.start == 0)?;
            let props = &doc.para(pp.story, &pp.path)?.props;
            let style = doc.styles.get(doc.styles.para_style_id(props)?)?;
            if !style.name.eq_ignore_ascii_case(&name) {
                return None;
            }
            let nr = doc.styles.resolve_para(props, &doc.numbering).numbering.flatten()?;
            let around = &doc.numbering.level(nr.num_id, nr.level)?.text;
            let after = around.len() - around.rfind('%')? - 2;
            let number = label.text.get(around.find('%')?..label.text.len().checked_sub(after)?)?;
            Some(number.to_owned()).filter(|n| !n.is_empty())
        };
        let last: Vec<Option<String>> = pages.iter().map(|p| p.items.iter().rev().find_map(|it| if let crate::Item::Para(pp) = it { number(pp) } else { None })).collect();
        let mut current = pages.iter().flat_map(|p| &p.items).find_map(|it| if let crate::Item::Para(pp) = it { number(pp) } else { None });
        for ((page, last), out) in pages.iter().zip(last).zip(&mut out) {
            current = last.or(current);
            if let (Some((_, sep)), Some(chapter)) = (wanted(page).filter(|c| c.0 == level), &current) {
                *out = format!("{chapter}{sep}");
            }
        }
    }
    out
}

/// Page `n` as a section with page-number format `fmt` prints it (`w:pgNumType/@w:fmt`).
pub fn page_number_text(n: u32, fmt: NumberFormatKind) -> String {
    use quire_model::numbering::NumFormat;
    match fmt {
        NumberFormatKind::Decimal => n.to_string(),
        NumberFormatKind::LowerRoman => NumFormat::LowerRoman.format(n),
        NumberFormatKind::UpperRoman => NumFormat::UpperRoman.format(n),
        NumberFormatKind::LowerLetter => NumFormat::LowerLetter.format(n),
        NumberFormatKind::UpperLetter => NumFormat::UpperLetter.format(n),
        NumberFormatKind::None => UNPRINTABLE.into(),
    }
}

/// Index of the line a bookmark at byte `at` of `text` sits on. A line holding only page or column
/// breaks is passed over: the bookmark is on the text after the break, which Word puts on the
/// next page.
fn bookmark_line(text: &str, lines: &[LineBox], at: usize) -> Option<usize> {
    let last = lines.len().checked_sub(1)?;
    lines.iter().enumerate().find_map(|(i, l)| {
        let (s, e) = (l.bytes.start as usize, l.bytes.end as usize);
        let hit = if s == e { s == at || (i == last && at >= s) } else { at < e || i == last };
        let breaks_only = s < e && text.get(s..e).is_some_and(|t| t.chars().all(|c| c == PAGE_BREAK || c == COLUMN_BREAK));
        (hit && !(breaks_only && i != last)).then_some(i)
    })
}

fn style_keys(doc: &Document, sid: &str) -> Vec<String> {
    let mut keys = vec![sid.to_ascii_lowercase()];
    if let Some(st) = doc.styles.get(sid) {
        let nm = st.name.to_ascii_lowercase();
        if !keys.contains(&nm) {
            keys.push(nm);
        }
    }
    // Word allows numeric shorthand `STYLEREF 1` for Heading 1.
    if let Some(n) = sid.strip_prefix("Heading").or_else(|| sid.strip_prefix("heading"))
        && n.trim().chars().all(|c| c.is_ascii_digit())
    {
        keys.push(n.trim().to_owned());
    }
    keys
}

/// A label without the words of its template (`STYLEREF \t`): of the text around the numbers only
/// the punctuation stays (`Chapter 1:` to `1:`, `§ C.` to `C.`, `Sec. 1.2` to `.1.2`, `(1)` stays).
fn suppressed_number(label: &str, template: &str) -> String {
    let mut out = String::new();
    let mut rest = label;
    for (i, piece) in template.split('%').enumerate() {
        // After `%` comes the level's digit.
        let literal = if i == 0 { piece } else { piece.get(1..).unwrap_or("") };
        // The number before this literal: all up to it, or to the end for an empty one.
        let at = if i == 0 { 0 } else if literal.is_empty() { rest.len() } else { rest.find(literal).unwrap_or(rest.len()) };
        out += &rest[..at];
        rest = rest.get(at + literal.len()..).unwrap_or("");
        out.extend(literal.chars().filter(char::is_ascii_punctuation));
    }
    out + rest
}

fn lookup_styleref(state: &FieldState, page_idx: usize, style_arg: &str, last_on_page: bool) -> Option<StyleRefText> {
    let key = style_arg.trim().to_ascii_lowercase();
    if state.page_stylerefs.is_empty() {
        return None;
    }
    // 1. Current page (first or last occurrence depending on \l).
    if let Some(m) = state.page_stylerefs.get(page_idx)
        && let Some((first, last)) = m.get(&key)
    {
        return Some(if last_on_page { last.clone() } else { first.clone() });
    }
    // 2. Search backwards for nearest preceding page with the style (takes its last occurrence).
    for pi in (0..page_idx.min(state.page_stylerefs.len())).rev() {
        if let Some((_, last)) = state.page_stylerefs[pi].get(&key) {
            return Some(last.clone());
        }
    }
    // 3. Search forwards if none occurred yet.
    for pi in (page_idx + 1)..state.page_stylerefs.len() {
        if let Some((first, _)) = state.page_stylerefs[pi].get(&key) {
            return Some(first.clone());
        }
    }
    None
}

/// The start tag beginning with `tag` (`<w:name`) in a legacy form field's `w:ffData` XML.
fn ff_tag<'a>(form: &'a str, tag: &str) -> Option<&'a str> {
    let at = form.match_indices(tag).map(|(i, _)| i).find(|&i| matches!(form[i + tag.len()..].chars().next(), Some(' ' | '/' | '>')))?;
    let rest = &form[at..];
    Some(&rest[..rest.find('>')?])
}

/// The value of attribute `attr` in a start tag.
fn ff_attr(tag: &str, attr: &str) -> Option<String> {
    let key = format!(" {attr}=\"");
    let i = tag.find(&key)? + key.len();
    let j = i + tag[i..].find('"')?;
    Some(tag[i..j].replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
}

/// A drop-down's entries, in order.
fn list_entries(form: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = form;
    while let Some(i) = rest.find("<w:listEntry") {
        rest = &rest[i..];
        let end = rest.find('>').unwrap_or(rest.len());
        out.push(ff_attr(&rest[..end], "w:val").unwrap_or_default());
        rest = &rest[end..];
    }
    out
}

/// Whether a field is a legacy checkbox (`FORMCHECKBOX`).
pub fn is_checkbox(field: &Field) -> bool {
    field_cmd(&field.instr) == "FORMCHECKBOX"
}

/// A legacy checkbox in the default Calibri metrics. Layout uses the actual font's metrics.
pub fn checkbox_box(form: &str, font_size: f32) -> (f32, f32, Vec<(f32, f32, Piece)>) {
    let size = checkbox_size(form, font_size);
    let em = (size * 2.0).round() / 2.0;
    let w = em * 2500.0 / 2048.0;
    (size, w, checkbox_parts(form, w, em * 550.0 / 2048.0))
}

pub(crate) fn checkbox_size(form: &str, font_size: f32) -> f32 {
    ff_tag(form, "<w:size").and_then(|t| ff_attr(t, "w:val")).and_then(|v| v.parse::<f32>().ok()).map_or(font_size, |h| h / 2.0)
}

/// Word draws the square one font line high and wide with the stroke centred about
/// 1.15pt inside each edge (measured in Arial, Calibri and Times New Roman).
pub(crate) fn checkbox_parts(form: &str, w: f32, desc: f32) -> Vec<(f32, f32, Piece)> {
    let b = (w - 2.3).max(0.0);
    let t = 0.72;
    let bottom = desc - 1.15;
    let top = bottom - b;
    let (left, right) = (1.16, 1.16 + b);
    let mut parts = vec![
        (left - t / 2.0, top - t / 2.0, Piece::Rule(b + t, t)),
        (left - t / 2.0, bottom - t / 2.0, Piece::Rule(b + t, t)),
        (left - t / 2.0, top - t / 2.0, Piece::Rule(t, b + t)),
        (right - t / 2.0, top - t / 2.0, Piece::Rule(t, b + t)),
    ];
    // Checked: `w:checked` (its state, unless off) else the default.
    let checked = match ff_tag(form, "<w:checked") {
        Some(tag) => ff_attr(tag, "w:val").is_none_or(|v| !matches!(v.as_str(), "0" | "false" | "off")),
        None => ff_tag(form, "<w:default").and_then(|t| ff_attr(t, "w:val")).is_some_and(|v| v == "1"),
    };
    if checked {
        let (e, lw) = (0.12, 0.48);
        parts.push((0.0, 0.0, Piece::Line(vec![[left - e, top - e], [right + e, bottom + e]], lw)));
        parts.push((0.0, 0.0, Piece::Line(vec![[right + e, top - e], [left - e, bottom + e]], lw)));
    }
    parts
}

fn field_cmd(instr: &str) -> String {
    let s = instr.trim_start();
    if s.starts_with('=') {
        return "=".into();
    }
    s.split_whitespace().next().unwrap_or("").to_ascii_uppercase()
}

struct ParsedInstr {
    cmd: String,
    args: Vec<String>,
    flags: Vec<(char, Option<String>)>,
    format_switch: Option<String>,
    num_pic: Option<String>,
    date_pic: Option<String>,
}

impl ParsedInstr {
    fn has_flag(&self, ch: char) -> bool {
        self.flags.iter().any(|(c, _)| c.eq_ignore_ascii_case(&ch))
    }

    fn flag_val(&self, ch: char) -> Option<&str> {
        self.flags.iter().find(|(c, _)| c.eq_ignore_ascii_case(&ch)).and_then(|(_, v)| v.as_deref())
    }
}

fn tokenize_instr(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    let mut in_quotes = false;
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '\\' && chars.peek() == Some(&'"') {
                cur.push(chars.next().unwrap());
            } else if c == '"' {
                in_quotes = false;
                out.push(std::mem::take(&mut cur));
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            in_quotes = true;
        } else if c.is_whitespace() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn parse_instr(instr: &str) -> ParsedInstr {
    let s = instr.trim();
    if s.starts_with('=') {
        let mut p = ParsedInstr {
            cmd: "=".into(),
            args: Vec::new(),
            flags: Vec::new(),
            format_switch: None,
            num_pic: None,
            date_pic: None,
        };
        let toks = tokenize_instr(s);
        let mut i = 0;
        while i < toks.len() {
            if toks[i] == "\\#" && i + 1 < toks.len() {
                p.num_pic = Some(toks[i + 1].clone());
                i += 2;
            } else if toks[i] == "\\*" && i + 1 < toks.len() {
                let sw = toks[i + 1].clone();
                if !sw.eq_ignore_ascii_case("MERGEFORMAT") && !sw.eq_ignore_ascii_case("CHARFORMAT") {
                    p.format_switch = Some(sw);
                }
                i += 2;
            } else {
                i += 1;
            }
        }
        return p;
    }

    let toks = tokenize_instr(s);
    let cmd = toks.first().map(|t| t.to_ascii_uppercase()).unwrap_or_default();
    let mut args = Vec::new();
    let mut flags = Vec::new();
    let mut format_switch = None;
    let mut num_pic = None;
    let mut date_pic = None;

    let mut i = 1;
    while i < toks.len() {
        let t = &toks[i];
        if let Some(rest) = t.strip_prefix('\\')
            && rest.len() == 1
        {
            let ch = rest.chars().next().unwrap();
            match ch {
                '*' if i + 1 < toks.len() => {
                    let sw = toks[i + 1].clone();
                    if !sw.eq_ignore_ascii_case("MERGEFORMAT") && !sw.eq_ignore_ascii_case("CHARFORMAT") {
                        format_switch = Some(sw);
                    }
                    i += 2;
                }
                '#' if i + 1 < toks.len() => {
                    num_pic = Some(toks[i + 1].clone());
                    i += 2;
                }
                '@' if i + 1 < toks.len() => {
                    date_pic = Some(toks[i + 1].clone());
                    i += 2;
                }
                'r' | 'R' | 's' | 'S' if i + 1 < toks.len() && !toks[i + 1].starts_with('\\') => {
                    flags.push((ch, Some(toks[i + 1].clone())));
                    i += 2;
                }
                _ => {
                    flags.push((ch, None));
                    i += 1;
                }
            }
        } else {
            args.push(t.clone());
            i += 1;
        }
    }

    ParsedInstr { cmd, args, flags, format_switch, num_pic, date_pic }
}

/// The level of the heading `p` is, by its style's name.
fn heading_level(doc: &Document, p: &Paragraph) -> Option<u32> {
    let style = doc.styles.get(doc.styles.para_style_id(&p.props)?)?;
    let name = style.name.to_ascii_lowercase();
    name.strip_prefix("heading ")?.parse().ok()
}

/// Steps the counter of a `SEQ` field: its number and the level of the highest heading since. The
/// number it shows, with nothing inside for a hidden one. One that refers to a bookmark isn't
/// counted.
fn eval_seq_step(instr: &str, counters: &mut FxHashMap<String, (u32, u32)>) -> Option<Option<u32>> {
    let p = parse_instr(instr);
    let id = p.args.first()?.to_ascii_lowercase();
    if p.args.len() > 1 {
        return None;
    }
    let number = |s: Option<&str>| s.and_then(|s| s.parse::<u32>().ok());
    let (n, heading) = counters.entry(id).or_insert((0, u32::MAX));
    if let Some(r) = number(p.flag_val('r')) {
        *n = r;
    } else if !p.has_flag('c') {
        *n = if number(p.flag_val('s')).is_some_and(|s| *heading <= s) { 1 } else { *n + 1 };
    }
    *heading = u32::MAX;
    Some(Some(*n).filter(|_| !p.has_flag('h') || p.format_switch.is_some()))
}

fn format_int_with_switches(n: u32, p: &ParsedInstr) -> String {
    if let Some(pic) = &p.num_pic {
        return format_num_picture(n as f64, pic);
    }
    if let Some(sw) = &p.format_switch
        && let Some(s) = format_number_switch(n, sw)
    {
        return s;
    }
    n.to_string()
}

fn format_number_switch(n: u32, sw: &str) -> Option<String> {
    use quire_model::numbering::NumFormat;
    match sw.to_ascii_lowercase().as_str() {
        "arabic" => Some(n.to_string()),
        "roman" => Some(
            (if sw.chars().all(|c| c.is_ascii_uppercase()) { NumFormat::UpperRoman } else { NumFormat::LowerRoman }).format(n),
        ),
        "alphabetic" => Some(
            (if sw.chars().all(|c| c.is_ascii_uppercase()) { NumFormat::UpperLetter } else { NumFormat::LowerLetter }).format(n),
        ),
        "ordinal" => Some(format_ordinal(n)),
        "cardtext" => Some(cardinal_text(n)),
        "ordtext" => Some(ordinal_text(n)),
        _ => None,
    }
}

fn apply_case_switch(s: String, sw: Option<&str>) -> String {
    let Some(sw) = sw else { return s };
    match sw.to_ascii_lowercase().as_str() {
        "upper" => s.to_uppercase(),
        "lower" => s.to_lowercase(),
        "firstcap" => {
            let mut chars = s.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                None => s,
            }
        }
        "caps" => {
            let mut out = String::with_capacity(s.len());
            let mut start = true;
            for c in s.chars() {
                if c.is_whitespace() || c == '-' {
                    out.push(c);
                    start = true;
                } else if start {
                    for u in c.to_uppercase() {
                        out.push(u);
                    }
                    start = false;
                } else {
                    out.push(c);
                }
            }
            out
        }
        _ => s,
    }
}

fn format_ordinal(n: u32) -> String {
    let suffix = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

fn cardinal_text(n: u32) -> String {
    const ONES: &[&str] = &[
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
    ];
    const TENS: &[&str] = &["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    if n < 20 {
        return ONES[n as usize].into();
    }
    if n < 100 {
        let t = TENS[(n / 10) as usize];
        let o = n % 10;
        return if o == 0 { t.into() } else { format!("{t}-{}", ONES[o as usize]) };
    }
    if n < 1000 {
        let h = format!("{} hundred", ONES[(n / 100) as usize]);
        let r = n % 100;
        return if r == 0 { h } else { format!("{h} {}", cardinal_text(r)) };
    }
    if n < 1_000_000 {
        let th = format!("{} thousand", cardinal_text(n / 1000));
        let r = n % 1000;
        return if r == 0 { th } else { format!("{th} {}", cardinal_text(r)) };
    }
    n.to_string()
}

fn ordinal_text(n: u32) -> String {
    let c = cardinal_text(n);
    if let Some(prefix) = c.strip_suffix("one") {
        format!("{prefix}first")
    } else if let Some(prefix) = c.strip_suffix("two") {
        format!("{prefix}second")
    } else if let Some(prefix) = c.strip_suffix("three") {
        format!("{prefix}third")
    } else if let Some(prefix) = c.strip_suffix("five") {
        format!("{prefix}fifth")
    } else if let Some(prefix) = c.strip_suffix("eight") {
        format!("{prefix}eighth")
    } else if let Some(prefix) = c.strip_suffix("nine") {
        format!("{prefix}ninth")
    } else if let Some(prefix) = c.strip_suffix("twelve") {
        format!("{prefix}twelfth")
    } else if let Some(prefix) = c.strip_suffix('y') {
        format!("{prefix}ieth")
    } else {
        format!("{c}th")
    }
}

fn eval_if(args: &[String]) -> Option<String> {
    if args.len() < 4 {
        return None;
    }
    let lhs = &args[0];
    let op = args[1].as_str();
    let rhs = &args[2];
    let t_branch = &args[3];
    let f_branch = args.get(4).map(String::as_str).unwrap_or("");
    let cond = if let (Ok(a), Ok(b)) = (lhs.parse::<f64>(), rhs.parse::<f64>()) {
        match op {
            "=" | "==" => (a - b).abs() < 1e-9,
            "<>" | "!=" => (a - b).abs() >= 1e-9,
            "<" => a < b,
            "<=" => a <= b,
            ">" => a > b,
            ">=" => a >= b,
            _ => return None,
        }
    } else {
        match op {
            "=" | "==" => glob_match(rhs, lhs),
            "<>" | "!=" => !glob_match(rhs, lhs),
            "<" => lhs < rhs,
            "<=" => lhs <= rhs,
            ">" => lhs > rhs,
            ">=" => lhs >= rhs,
            _ => return None,
        }
    };
    Some(if cond { t_branch.clone() } else { f_branch.to_owned() })
}

fn glob_match(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_p, mut star_t) = (None, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            star_t = ti;
            pi += 1;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn strip_switches(s: &str) -> String {
    let mut out = String::new();
    let mut in_q = false;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            in_q = !in_q;
            out.push('"');
            i += 1;
        } else if !in_q && bytes[i] == b'\\' && i + 1 < bytes.len() && matches!(bytes[i + 1], b'#' | b'*' | b'@') {
            break;
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out.trim().to_owned()
}

/// Evaluates a Word `= <expr>` arithmetic/function formula.
pub fn eval_formula(expr: &str) -> Option<f64> {
    let mut p = FormulaParser { s: expr.as_bytes(), i: 0 };
    let v = p.parse_cmp()?;
    p.ws();
    if p.i == p.s.len() && v.is_finite() { Some(v) } else { None }
}

struct FormulaParser<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> FormulaParser<'a> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn parse_cmp(&mut self) -> Option<f64> {
        let mut lhs = self.parse_add()?;
        self.ws();
        if self.i < self.s.len() {
            let op = if self.s[self.i..].starts_with(b"<>") || self.s[self.i..].starts_with(b"!=") {
                self.i += 2;
                Some("<>")
            } else if self.s[self.i..].starts_with(b"<=") {
                self.i += 2;
                Some("<=")
            } else if self.s[self.i..].starts_with(b">=") {
                self.i += 2;
                Some(">=")
            } else if self.s[self.i..].starts_with(b"==") {
                self.i += 2;
                Some("=")
            } else if matches!(self.peek(), Some(b'=' | b'<' | b'>')) {
                let c = self.s[self.i];
                self.i += 1;
                Some(match c {
                    b'=' => "=",
                    b'<' => "<",
                    _ => ">",
                })
            } else {
                None
            };
            if let Some(op) = op {
                let rhs = self.parse_add()?;
                lhs = match op {
                    "=" => ((lhs - rhs).abs() < 1e-9) as u8 as f64,
                    "<>" => ((lhs - rhs).abs() >= 1e-9) as u8 as f64,
                    "<" => (lhs < rhs) as u8 as f64,
                    "<=" => (lhs <= rhs) as u8 as f64,
                    ">" => (lhs > rhs) as u8 as f64,
                    ">=" => (lhs >= rhs) as u8 as f64,
                    _ => 0.0,
                };
            }
        }
        Some(lhs)
    }

    fn parse_add(&mut self) -> Option<f64> {
        let mut v = self.parse_mul()?;
        loop {
            self.ws();
            match self.peek() {
                Some(b'+') => {
                    self.i += 1;
                    v += self.parse_mul()?;
                }
                Some(b'-') => {
                    self.i += 1;
                    v -= self.parse_mul()?;
                }
                _ => break,
            }
        }
        Some(v)
    }

    fn parse_mul(&mut self) -> Option<f64> {
        let mut v = self.parse_pow()?;
        loop {
            self.ws();
            match self.peek() {
                Some(b'*') => {
                    self.i += 1;
                    v *= self.parse_pow()?;
                }
                Some(b'/') => {
                    self.i += 1;
                    let d = self.parse_pow()?;
                    if d == 0.0 {
                        return None;
                    }
                    v /= d;
                }
                _ => break,
            }
        }
        Some(v)
    }

    fn parse_pow(&mut self) -> Option<f64> {
        let mut v = self.parse_unary()?;
        self.ws();
        if self.peek() == Some(b'^') {
            self.i += 1;
            let e = self.parse_pow()?;
            v = v.powf(e);
        }
        Some(v)
    }

    fn parse_unary(&mut self) -> Option<f64> {
        self.ws();
        match self.peek() {
            Some(b'-') => {
                self.i += 1;
                Some(-self.parse_unary()?)
            }
            Some(b'+') => {
                self.i += 1;
                self.parse_unary()
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Option<f64> {
        self.ws();
        if self.peek() == Some(b'(') {
            self.i += 1;
            let v = self.parse_cmp()?;
            self.ws();
            if self.peek() == Some(b')') {
                self.i += 1;
            }
            return Some(v);
        }
        if self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            let start = self.i;
            while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'_') {
                self.i += 1;
            }
            let name = std::str::from_utf8(&self.s[start..self.i]).ok()?.to_ascii_uppercase();
            self.ws();
            if self.peek() == Some(b'(') {
                self.i += 1;
                let mut args = Vec::new();
                self.ws();
                if self.peek() != Some(b')') {
                    loop {
                        args.push(self.parse_cmp()?);
                        self.ws();
                        if matches!(self.peek(), Some(b',' | b';')) {
                            self.i += 1;
                        } else {
                            break;
                        }
                    }
                }
                if self.peek() == Some(b')') {
                    self.i += 1;
                }
                return eval_func(&name, &args);
            }
            return match name.as_str() {
                "TRUE" => Some(1.0),
                "FALSE" => Some(0.0),
                _ => None,
            };
        }
        let start = self.i;
        let mut saw_digit = false;
        let mut saw_dot = false;
        while self.i < self.s.len() {
            let b = self.s[self.i];
            if b.is_ascii_digit() {
                saw_digit = true;
                self.i += 1;
            } else if b == b'.' && !saw_dot {
                saw_dot = true;
                self.i += 1;
            } else {
                break;
            }
        }
        if !saw_digit {
            return None;
        }
        let mut val: f64 = std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok()?;
        if self.peek() == Some(b'%') {
            self.i += 1;
            val /= 100.0;
        }
        Some(val)
    }
}

fn eval_func(name: &str, args: &[f64]) -> Option<f64> {
    match name {
        "SUM" => Some(args.iter().sum()),
        "AVERAGE" if !args.is_empty() => Some(args.iter().sum::<f64>() / args.len() as f64),
        "MIN" => args.iter().copied().reduce(f64::min),
        "MAX" => args.iter().copied().reduce(f64::max),
        "COUNT" => Some(args.len() as f64),
        "PRODUCT" => Some(args.iter().product()),
        "ABS" if args.len() == 1 => Some(args[0].abs()),
        "INT" if args.len() == 1 => Some(args[0].floor()),
        "SIGN" if args.len() == 1 => Some(if args[0] > 0.0 { 1.0 } else if args[0] < 0.0 { -1.0 } else { 0.0 }),
        "ROUND" if !args.is_empty() => {
            let digits = args.get(1).copied().unwrap_or(0.0) as i32;
            let f = 10f64.powi(digits);
            Some((args[0] * f).round() / f)
        }
        "MOD" if args.len() == 2 && args[1] != 0.0 => Some(args[0] % args[1]),
        "IF" if args.len() >= 2 => Some(if args[0] != 0.0 { args[1] } else { args.get(2).copied().unwrap_or(0.0) }),
        "AND" => Some(args.iter().all(|&x| x != 0.0) as u8 as f64),
        "OR" => Some(args.iter().any(|&x| x != 0.0) as u8 as f64),
        "NOT" if args.len() == 1 => Some((args[0] == 0.0) as u8 as f64),
        "DEFINED" => Some(1.0),
        _ => None,
    }
}

fn format_plain_number(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// Formats a number using a Word `\#` numeric picture (e.g. `#,##0.00`, `$#,##0.00`, `0%`).
fn format_num_picture(v: f64, pic: &str) -> String {
    // Word supports `positive;negative;zero` sections separated by `;`.
    let parts: Vec<&str> = pic.split(';').collect();
    let (fmt, val, neg_prefix) = if v < 0.0 {
        if let Some(neg) = parts.get(1) {
            (*neg, -v, "")
        } else {
            (parts[0], -v, "-")
        }
    } else if v == 0.0 && parts.len() >= 3 {
        (parts[2], 0.0, "")
    } else {
        (parts[0], v, "")
    };

    let is_pct = fmt.contains('%');
    let scaled = if is_pct { val * 100.0 } else { val };
    let grouping = fmt.contains(',');

    // Split into prefix literal, numeric pattern, suffix literal.
    let first_num = fmt.find(['0', '#', '.']);
    let last_num = fmt.rfind(['0', '#', '.']);
    let (Some(a), Some(b)) = (first_num, last_num) else {
        return fmt.to_owned();
    };
    let prefix = &fmt[..a];
    let core = &fmt[a..=b];
    let suffix = &fmt[b + 1..];

    let decimals = core.split_once('.').map_or(0usize, |(_, f)| f.chars().filter(|&c| c == '0' || c == '#').count());
    let fixed_dec = core.split_once('.').map_or(0usize, |(_, f)| f.chars().filter(|&c| c == '0').count());

    let formatted = format!("{scaled:.decimals$}");
    let (int_part, frac_part) = formatted.split_once('.').unwrap_or((&formatted, ""));
    let grouped_int = if grouping { add_thousands_sep(int_part) } else { int_part.to_owned() };
    let trimmed_frac = if decimals > fixed_dec {
        let mut f = frac_part;
        while f.len() > fixed_dec && f.ends_with('0') {
            f = &f[..f.len() - 1];
        }
        f
    } else {
        frac_part
    };

    if trimmed_frac.is_empty() {
        format!("{neg_prefix}{prefix}{grouped_int}{suffix}")
    } else {
        format!("{neg_prefix}{prefix}{grouped_int}.{trimmed_frac}{suffix}")
    }
}

fn add_thousands_sep(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn format_iso_date(iso: &str, pic: Option<&str>) -> String {
    // ISO 8601: `YYYY-MM-DDTHH:MM:SSZ`
    let (date_s, time_s) = iso.split_once('T').unwrap_or((iso, ""));
    let d: Vec<u32> = date_s.split('-').filter_map(|p| p.parse().ok()).collect();
    if d.len() < 3 {
        return iso.to_owned();
    }
    let t: Vec<u32> = time_s.trim_end_matches('Z').split(':').filter_map(|p| p.parse().ok()).collect();
    let (y, mo, day) = (d[0] as i32, d[1], d[2]);
    let (h, mi, s) = (t.first().copied().unwrap_or(0), t.get(1).copied().unwrap_or(0), t.get(2).copied().unwrap_or(0));
    format_date_picture(y, mo, day, h, mi, s, pic.unwrap_or("M/d/yyyy"))
}

fn format_now_utc(pic: &str) -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = (secs % 86_400) as u32;
    let (h, mi, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let (y, mo, day) = civil_from_days(days);
    format_date_picture(y, mo, day, h, mi, s, pic)
}

/// Howard Hinnant's civil date from Unix day count.
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m, d)
}

fn format_date_picture(y: i32, mo: u32, day: u32, h: u32, mi: u32, s: u32, pic: &str) -> String {
    const MONTHS: &[&str] = &[
        "", "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
    ];
    let mut out = String::new();
    let bytes = pic.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            i += 1;
            while i < bytes.len() && bytes[i] != b'\'' {
                out.push(bytes[i] as char);
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            continue;
        }
        let rest = &pic[i..];
        if rest.starts_with("yyyy") || rest.starts_with("YYYY") {
            out.push_str(&format!("{y:04}"));
            i += 4;
        } else if rest.starts_with("yy") || rest.starts_with("YY") {
            out.push_str(&format!("{:02}", y.rem_euclid(100)));
            i += 2;
        } else if rest.starts_with("MMMM") {
            out.push_str(MONTHS.get(mo as usize).copied().unwrap_or(""));
            i += 4;
        } else if rest.starts_with("MMM") {
            let m = MONTHS.get(mo as usize).copied().unwrap_or("");
            out.push_str(&m[..m.len().min(3)]);
            i += 3;
        } else if rest.starts_with("MM") {
            out.push_str(&format!("{mo:02}"));
            i += 2;
        } else if rest.starts_with('M') {
            out.push_str(&mo.to_string());
            i += 1;
        } else if rest.starts_with("dd") {
            out.push_str(&format!("{day:02}"));
            i += 2;
        } else if rest.starts_with('d') {
            out.push_str(&day.to_string());
            i += 1;
        } else if rest.starts_with("HH") {
            out.push_str(&format!("{h:02}"));
            i += 2;
        } else if rest.starts_with('H') {
            out.push_str(&h.to_string());
            i += 1;
        } else if rest.starts_with("hh") {
            let h12 = if h % 12 == 0 { 12 } else { h % 12 };
            out.push_str(&format!("{h12:02}"));
            i += 2;
        } else if rest.starts_with('h') {
            let h12 = if h % 12 == 0 { 12 } else { h % 12 };
            out.push_str(&h12.to_string());
            i += 1;
        } else if rest.starts_with("mm") {
            out.push_str(&format!("{mi:02}"));
            i += 2;
        } else if rest.starts_with('m') {
            out.push_str(&mi.to_string());
            i += 1;
        } else if rest.starts_with("ss") {
            out.push_str(&format!("{s:02}"));
            i += 2;
        } else if rest.starts_with("AM/PM") || rest.starts_with("am/pm") {
            let pm = h >= 12;
            out.push_str(if rest.starts_with("AM") { if pm { "PM" } else { "AM" } } else if pm { "pm" } else { "am" });
            i += 5;
        } else {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn extract_xml_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let after = &xml[start + open.len()..];
    let gt = after.find('>')?;
    if after[..gt].ends_with('/') {
        return None;
    }
    let body = &after[gt + 1..];
    let close = format!("</{tag}>");
    let end = body.find(&close)?;
    Some(unescape_basic(body[..end].trim()))
}

fn parse_custom_props(xml: &str, out: &mut FxHashMap<String, String>) {
    let mut rest = xml;
    while let Some(pos) = rest.find("<property ") {
        rest = &rest[pos + 10..];
        let Some(end) = rest.find("</property>") else { break };
        let chunk = &rest[..end];
        rest = &rest[end + 11..];
        if let Some(n_pos) = chunk.find("name=\"") {
            let n_rest = &chunk[n_pos + 6..];
            if let Some(n_end) = n_rest.find('"') {
                let name = unescape_basic(&n_rest[..n_end]).to_ascii_lowercase();
                if let Some(v_start) = chunk.find("<vt:") {
                    let v_rest = &chunk[v_start..];
                    if let Some(gt) = v_rest.find('>') {
                        let inner = &v_rest[gt + 1..];
                        if let Some(lt) = inner.find("</vt:") {
                            out.insert(name, unescape_basic(inner[..lt].trim()));
                        }
                    }
                }
            }
        }
    }
}

fn unescape_basic(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(instr: &str) -> Field {
        Field {
            kind: FieldKind::Other,
            instr: instr.into(),
            result: "".into(),
            form: None,
        }
    }

    #[test]
    fn macrobutton_shows_its_display_text() {
        let state = FieldState::default();
        let shown = |instr: &str| eval_field(&field(instr), 0, 0, &state, None, false).to_string();
        assert_eq!(shown(" MACROBUTTON  AllCaps Hello World "), "Hello World ");
        assert_eq!(shown(" MACROBUTTON  AllCaps "), "");
    }
}

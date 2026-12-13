//! Pagination: sections into pages, paragraphs into lines on pages, with Word's spacing, keep and
//! widow rules; headers and footers; and unpaged flows for table cells and header/footer content.

use std::sync::Arc;

use quire_model::*;

use crate::para::{Label, ParaLayout};
use crate::{DocLayout, Engine, Item, Page, ParaPlace};

const EPS: f32 = 0.01;

/// What the previous paragraph left for spacing decisions.
#[derive(Clone, Default)]
pub(crate) struct Prev {
    style: Option<Arc<str>>,
    contextual: bool,
    after: f32,
}

/// The gap above a paragraph given the one before: `max(prev after, before)`, with contextual
/// spacing between same-style paragraphs dropping both.
pub(crate) fn gap_before(prev: Option<&Prev>, pl: &ParaLayout) -> f32 {
    let g = &pl.geom;
    let mut before = g.before;
    let Some(prev) = prev else { return before };
    let same = prev.style == g.style;
    if g.contextual && same {
        before = 0.0;
    }
    let after = if prev.contextual && same { 0.0 } else { prev.after };
    after.max(before)
}

/// The list label for a paragraph, advancing the counter.
pub(crate) fn label_for(eng: &mut Engine, doc: &Document, para: &Paragraph, counter: &mut Counter) -> Option<Label> {
    let props = doc.styles.resolve_para(&para.props, &doc.numbering);
    let nr = props.numbering.flatten()?;
    let text = counter.next(&doc.numbering, nr)?;
    let level = doc.numbering.level(nr.num_id, nr.level)?;
    let para_style = doc.styles.para_style_id(&para.props).map(str::to_owned);
    let mut chars = (*para.mark).clone();
    chars.link = None;
    chars.underline = None;
    chars.highlight = None;
    chars.merge_from(&level.chars);
    let (style, _) = eng.shaper.draw_style(doc, para_style.as_deref(), &chars);
    let width = eng.shaper.measure(&text, &style);
    let (ascent, descent) = eng.shaper.mark_metrics(&style);
    Some(Label { text: text.into(), style, width, align: level.align, suffix: level.suffix, ascent, descent })
}

/// Shading and borders drawn around a placed chunk of a paragraph.
fn para_decor(pl: &ParaLayout, x: f32, top: f32, bottom: f32, first: bool, last: bool, out: &mut Vec<Item>) {
    let g = &pl.geom;
    let left = x + g.left;
    let w = (pl.width - g.left - g.right).max(0.0);
    if let Some(c) = g.shading {
        out.push(Item::Rect { x: left, y: top, w, h: bottom - top, color: c });
    }
    let b = &g.borders;
    let color = |c: Color| match c {
        Color::Rgb(r) => r,
        Color::Auto => Rgb::BLACK,
    };
    if first && let Some(t) = b.top.filter(|t| t.style != BorderStyle::None) {
        let tw = t.width_pt();
        out.push(Item::Line { x: left, y: top - t.space as f32 - tw, w, h: tw, color: color(t.color), style: t.style });
    }
    if last && let Some(t) = b.bottom.filter(|t| t.style != BorderStyle::None) {
        let tw = t.width_pt();
        out.push(Item::Line { x: left, y: bottom + t.space as f32, w, h: tw, color: color(t.color), style: t.style });
    }
    if let Some(t) = b.left.filter(|t| t.style != BorderStyle::None) {
        let tw = t.width_pt();
        out.push(Item::Line { x: left - t.space as f32 - tw, y: top, w: tw, h: bottom - top, color: color(t.color), style: t.style });
    }
    if let Some(t) = b.right.filter(|t| t.style != BorderStyle::None) {
        let tw = t.width_pt();
        out.push(Item::Line { x: left + w + t.space as f32, y: top, w: tw, h: bottom - top, color: color(t.color), style: t.style });
    }
}

/// Floating images anchored in a paragraph chunk, positioned on the page.
fn floating_images(pl: &ParaLayout, para: &Paragraph, x: f32, top: f32, page: (f32, f32, f32, f32), out: &mut Vec<Item>) {
    for (k, obj) in para.objects.iter().enumerate() {
        let Inline::Image(img) = obj else { continue };
        let Some(a) = &img.anchor else { continue };
        if a.wrap != Wrap::None {
            continue;
        }
        let (margin_left, margin_top, _, _) = page;
        let ox = match a.rel_x {
            AnchorRel::Page => 0.0,
            AnchorRel::Margin | AnchorRel::Column => margin_left,
            AnchorRel::Paragraph => x,
        };
        let oy = match a.rel_y {
            AnchorRel::Page => 0.0,
            AnchorRel::Margin => margin_top,
            _ => top,
        };
        let _ = (pl, k);
        out.push(Item::Image {
            x: ox + units::emu_to_pt(a.x),
            y: oy + units::emu_to_pt(a.y),
            w: units::emu_to_pt(img.cx),
            h: units::emu_to_pt(img.cy),
            media: img.media.clone(),
        });
    }
}

/// Lays `blocks` out in a box `width` wide with no page breaks. Items are relative to the
/// box's top-left. Returns the height.
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_unpaged(
    eng: &mut Engine,
    doc: &Document,
    blocks: &[Block],
    story: Story,
    prefix: &Path,
    width: f32,
    counter: &mut Counter,
    page_text: Option<(&str, &str)>,
    items: &mut Vec<Item>,
) -> f32 {
    let mut y = 0.0f32;
    let mut prev: Option<Prev> = None;
    let mut pending_after = 0.0f32;
    for (i, b) in blocks.iter().enumerate() {
        let mut path = prefix.clone();
        path.push(i as u32);
        match b {
            Block::Para(p) => {
                let label = label_for(eng, doc, p, counter);
                let pl = eng.para_layout(doc, p, width, label, page_text);
                let gap = if i == 0 { pl.geom.before } else { gap_before(prev.as_ref(), &pl) };
                y += gap;
                let top = y;
                let n = pl.lines.len() as u32;
                let mut decor = Vec::new();
                para_decor(&pl, 0.0, top, top + pl.height, true, true, &mut decor);
                items.extend(decor);
                items.push(Item::Para(ParaPlace { story, path, layout: pl.clone(), lines: 0..n, x: 0.0, oy: top }));
                y += pl.height;
                pending_after = pl.geom.after;
                prev = Some(Prev { style: pl.geom.style.clone(), contextual: pl.geom.contextual, after: pl.geom.after });
            }
            Block::Table(t) => {
                y += pending_after;
                pending_after = 0.0;
                let tl = crate::table::layout_table(eng, doc, t, story, &path, width, counter, page_text);
                for row in &tl.rows {
                    for it in &row.items {
                        items.push(offset(it, tl.x, y));
                    }
                    y += row.height;
                }
                prev = None;
            }
        }
    }
    y + pending_after
}

pub(crate) fn offset(it: &Item, dx: f32, dy: f32) -> Item {
    match it {
        Item::Para(p) => Item::Para(ParaPlace { x: p.x + dx, oy: p.oy + dy, ..p.clone() }),
        Item::Rect { x, y, w, h, color } => Item::Rect { x: x + dx, y: y + dy, w: *w, h: *h, color: *color },
        Item::Line { x, y, w, h, color, style } => Item::Line { x: x + dx, y: y + dy, w: *w, h: *h, color: *color, style: *style },
        Item::Image { x, y, w, h, media } => Item::Image { x: x + dx, y: y + dy, w: *w, h: *h, media: media.clone() },
    }
}

/// Which header/footer a page shows.
fn pick(refs: &HfRefs, first_of_section: bool, title_page: bool, even: bool, even_odd: bool) -> Option<u32> {
    if first_of_section && title_page {
        return refs.first;
    }
    if even && even_odd {
        return refs.even.or(refs.default);
    }
    refs.default
}

struct Paginator<'a> {
    doc: &'a Document,
    out: DocLayout,
    sect: Arc<Section>,
    section_index: u32,
    headers: HfRefs,
    footers: HfRefs,
    /// Page number for the next page.
    next_number: u32,
    page_in_section: u32,
    col_x: f32,
    col_w: f32,
    top: f32,
    bottom: f32,
    y: f32,
    /// Nothing placed on this page yet.
    at_top: bool,
    /// The page began at an explicit break (keeps space before).
    explicit_top: bool,
    prev: Option<Prev>,
    pending_after: f32,
    footnote_h: f32,
    footnotes: Vec<u32>,
    /// Column boxes (x, width) on the current page, the current column, where the column set
    /// starts on this page, and the lowest point any column reached.
    cols: Vec<(f32, f32)>,
    col: usize,
    region_top: f32,
    max_y: f32,
    overflowed: bool,
}

struct Checkpoint {
    pages: usize,
    items: usize,
    heading_pages: usize,
    y: f32,
    at_top: bool,
    explicit_top: bool,
    prev: Option<Prev>,
    pending_after: f32,
    footnote_h: f32,
    footnotes: Vec<u32>,
    next_number: u32,
    page_in_section: u32,
    region_top: f32,
    max_y: f32,
    bottom: f32,
    counter: Counter,
}

impl<'a> Paginator<'a> {
    fn set_columns(&mut self) {
        let pt = units::twips_to_pt;
        let left = pt(self.sect.margin_left + self.sect.gutter);
        self.cols = self.sect.column_boxes().into_iter().map(|(x, w)| (left + pt(x), pt(w))).collect();
        if self.cols.is_empty() {
            self.cols.push((left, pt(self.sect.text_width())));
        }
        self.col = 0;
        self.col_x = self.cols[0].0;
        self.col_w = self.cols[0].1;
    }

    /// Moves on to the next column, or the next page after the last.
    fn advance(&mut self, eng: &mut Engine, explicit: bool) {
        self.max_y = self.max_y.max(self.y);
        if self.col + 1 < self.cols.len() {
            self.col += 1;
            self.col_x = self.cols[self.col].0;
            self.col_w = self.cols[self.col].1;
            self.y = self.region_top;
            self.at_top = true;
            self.explicit_top = explicit;
            self.prev = None;
            self.pending_after = 0.0;
        } else {
            self.overflowed = true;
            self.new_page(eng, explicit);
        }
    }

    fn page(&mut self) -> &mut Page {
        self.out.pages.last_mut().expect("a page")
    }

    fn page_no(&self) -> u32 {
        (self.out.pages.len() - 1) as u32
    }

    fn push(&mut self, it: Item) {
        self.page().items.push(it);
    }

    fn checkpoint(&self, counter: &Counter) -> Checkpoint {
        Checkpoint {
            pages: self.out.pages.len(),
            items: self.out.pages.last().map_or(0, |p| p.items.len()),
            heading_pages: self.out.heading_pages.len(),
            y: self.y,
            at_top: self.at_top,
            explicit_top: self.explicit_top,
            prev: self.prev.clone(),
            pending_after: self.pending_after,
            footnote_h: self.footnote_h,
            footnotes: self.footnotes.clone(),
            next_number: self.next_number,
            page_in_section: self.page_in_section,
            region_top: self.region_top,
            max_y: self.max_y,
            bottom: self.bottom,
            counter: counter.clone(),
        }
    }

    fn restore(&mut self, c: &Checkpoint, counter: &mut Counter) {
        self.out.pages.truncate(c.pages);
        if let Some(p) = self.out.pages.last_mut() {
            p.items.truncate(c.items);
        }
        if self.out.heading_pages.len() != c.heading_pages {
            // Headings placed after the checkpoint get placed again.
            let pages = c.pages as u32;
            self.out.heading_pages.retain(|_, pg| *pg < pages);
        }
        self.y = c.y;
        self.at_top = c.at_top;
        self.explicit_top = c.explicit_top;
        self.prev = c.prev.clone();
        self.pending_after = c.pending_after;
        self.footnote_h = c.footnote_h;
        self.footnotes = c.footnotes.clone();
        self.next_number = c.next_number;
        self.page_in_section = c.page_in_section;
        self.region_top = c.region_top;
        self.max_y = c.max_y;
        self.bottom = c.bottom;
        self.set_columns();
        *counter = c.counter.clone();
    }

    fn place_range(&mut self, eng: &mut Engine, range: std::ops::Range<usize>, counter: &mut Counter) {
        let doc = self.doc;
        for i in range {
            let path: Path = [i as u32].into_iter().collect();
            match &doc.body[i] {
                Block::Para(para) => self.place_para(eng, para, path, counter, doc.body.get(i + 1)),
                Block::Table(t) => self.place_table(eng, t, path, counter),
            }
        }
    }

    /// Places a multi-column section that ends at a continuous break with its columns balanced:
    /// the shortest column height that keeps it on this page.
    fn place_balanced(&mut self, eng: &mut Engine, range: std::ops::Range<usize>, counter: &mut Counter) {
        let start = self.checkpoint(counter);
        self.place_range(eng, range.clone(), counter);
        let fits_page = self.out.pages.len() == start.pages;
        if !fits_page || self.cols.len() < 2 {
            return;
        }
        let full_bottom = start.bottom;
        let (mut lo, mut hi) = (0.0f32, (full_bottom - start.region_top).max(1.0));
        for _ in 0..10 {
            let mid = (lo + hi) / 2.0;
            self.restore(&start, counter);
            self.bottom = start.region_top + mid;
            self.place_range(eng, range.clone(), counter);
            let ok = self.out.pages.len() == start.pages && self.col < self.cols.len() && !self.overflowed;
            if ok {
                hi = mid;
            } else {
                lo = mid;
            }
            self.overflowed = false;
        }
        self.restore(&start, counter);
        self.bottom = start.region_top + hi + 0.5;
        self.place_range(eng, range, counter);
        self.overflowed = false;
        self.bottom = full_bottom;
        self.max_y = self.max_y.max(self.y);
    }

    fn new_page(&mut self, eng: &mut Engine, explicit: bool) {
        self.finish_footnotes(eng);
        let s = self.sect.clone();
        let pt = units::twips_to_pt;
        let number = self.next_number;
        self.next_number += 1;
        let first_of_section = self.page_in_section == 0;
        self.page_in_section += 1;
        let even = number % 2 == 0;
        let even_odd = self.doc.settings.even_and_odd_headers;
        let header = pick(&self.headers, first_of_section, s.title_page, even, even_odd);
        let footer = pick(&self.footers, first_of_section, s.title_page, even, even_odd);
        let (w, h) = (pt(s.page_w), pt(s.page_h));
        let text_w = pt(s.text_width());
        let (mut top, mut bottom) = (pt(s.margin_top), h - pt(s.margin_bottom));
        let mut page = Page {
            w,
            h,
            number,
            section: self.section_index,
            margin_left: pt(s.margin_left + s.gutter),
            margin_right: pt(s.margin_right),
            margin_top: pt(s.margin_top),
            margin_bottom: pt(s.margin_bottom),
            header,
            footer,
            ..Default::default()
        };
        // Headers and footers push the body in when they outgrow the margins.
        let hf_h = |eng: &mut Engine, idx: Option<u32>| -> f32 {
            let Some(i) = idx else { return 0.0 };
            let Some(hf) = self.doc.header_footers.get(i as usize) else { return 0.0 };
            let mut tmp = Vec::new();
            layout_unpaged(eng, self.doc, &hf.blocks, Story::HeaderFooter(i), &Path::new(), text_w, &mut Counter::default(), Some(("1", "1")), &mut tmp)
        };
        let hh = hf_h(eng, header);
        let fh = hf_h(eng, footer);
        page.header_bottom = pt(s.header_dist) + hh;
        page.footer_top = h - pt(s.footer_dist) - fh;
        top = top.max(page.header_bottom);
        bottom = bottom.min(page.footer_top);
        self.out.pages.push(page);
        let _ = text_w;
        self.set_columns();
        self.top = top;
        self.bottom = bottom.max(top + 36.0);
        self.y = top;
        self.region_top = top;
        self.max_y = top;
        self.at_top = true;
        self.explicit_top = explicit;
        self.pending_after = 0.0;
        self.prev = None;
        self.footnote_h = 0.0;
    }

    fn begin_section(&mut self, eng: &mut Engine, i: u32, sect: &Arc<Section>) {
        let continuous = sect.start == SectionStart::Continuous && !self.out.pages.is_empty();
        self.sect = sect.clone();
        self.section_index = i;
        // Missing header/footer kinds inherit from the previous section ("link to previous").
        let inherit = |cur: &mut HfRefs, new: &HfRefs| {
            if new.default.is_some() {
                cur.default = new.default;
            }
            if new.first.is_some() {
                cur.first = new.first;
            }
            if new.even.is_some() {
                cur.even = new.even;
            }
        };
        inherit(&mut self.headers, &sect.headers);
        inherit(&mut self.footers, &sect.footers);
        if let Some(n) = sect.page_num_start {
            self.next_number = n;
        }
        if continuous {
            // The new column set starts below everything placed so far on this page, after the
            // previous paragraph's space after.
            if !self.at_top {
                self.y += self.pending_after;
            }
            self.pending_after = 0.0;
            self.prev = None;
            self.max_y = self.max_y.max(self.y);
            self.y = self.max_y;
            self.region_top = self.y;
            self.set_columns();
            return;
        }
        self.page_in_section = 0;
        if matches!(sect.start, SectionStart::EvenPage | SectionStart::OddPage) && !self.out.pages.is_empty() {
            let want_even = sect.start == SectionStart::EvenPage;
            if (self.next_number % 2 == 0) != want_even {
                self.new_page(eng, true);
            }
        }
        self.new_page(eng, true);
    }

    fn footnote_height(&mut self, eng: &mut Engine, id: u32) -> f32 {
        let Some(note) = self.doc.footnotes.iter().find(|n| n.id == id) else { return 0.0 };
        let mut tmp = Vec::new();
        layout_unpaged(eng, self.doc, &note.blocks, Story::Footnote(id), &Path::new(), self.col_w, &mut Counter::default(), None, &mut tmp)
    }

    fn line_footnotes(pl: &ParaLayout, para: &Paragraph, li: usize) -> Vec<u32> {
        let mut v = Vec::new();
        for o in &pl.objs {
            if o.line as usize == li
                && let Some(Inline::FootnoteRef(id)) = para.objects.get(o.index as usize)
            {
                v.push(*id);
            }
        }
        v
    }

    /// Draws this page's footnotes above the bottom margin.
    fn finish_footnotes(&mut self, eng: &mut Engine) {
        if self.footnotes.is_empty() || self.out.pages.is_empty() {
            self.footnotes.clear();
            return;
        }
        let ids = std::mem::take(&mut self.footnotes);
        let mut y = self.bottom - self.footnote_h + 6.0;
        let x = self.col_x;
        self.push(Item::Line { x, y: y - 4.0, w: 144.0, h: 0.5, color: Rgb::BLACK, style: BorderStyle::Single });
        for id in ids {
            let Some(note) = self.doc.footnotes.iter().find(|n| n.id == id) else { continue };
            let mut tmp = Vec::new();
            let h = layout_unpaged(eng, self.doc, &note.blocks, Story::Footnote(id), &Path::new(), self.col_w, &mut Counter::default(), None, &mut tmp);
            for it in &tmp {
                self.push(offset(it, x, y));
            }
            y += h;
        }
    }

    fn place_para(&mut self, eng: &mut Engine, para: &Paragraph, path: Path, counter: &mut Counter, next: Option<&Block>) {
        let doc = self.doc;
        let label = label_for(eng, doc, para, counter);
        let pl = eng.para_layout(doc, para, self.col_w, label, None);
        let g = pl.geom.clone();
        if g.page_break_before && !self.at_top {
            self.new_page(eng, true);
        }
        let n = pl.lines.len();
        let gap = |s: &Self| -> f32 {
            if s.at_top {
                // Space before is dropped at the top of a page the text flowed onto.
                if s.explicit_top { pl.geom.before } else { 0.0 }
            } else {
                gap_before(s.prev.as_ref(), &pl)
            }
        };
        // Keep rules decide whether to start on the next page.
        if !self.at_top {
            let before = gap(self);
            let mut need = before
                + if g.keep_lines {
                    pl.height
                } else {
                    let k = if g.widow_control { n.min(2) } else { 1 };
                    pl.lines[..k].iter().map(|l| l.height).sum()
                };
            if g.keep_next
                && let Some(Block::Para(np)) = next
            {
                let nl = eng.para_layout(doc, np, self.col_w, None, None);
                need = before + pl.height + nl.geom.before.max(g.after) + nl.lines.first().map_or(0.0, |l| l.height);
            }
            let page_h = self.bottom - self.top;
            if self.y + need > self.bottom + EPS && need <= page_h + EPS {
                self.advance(eng, false);
            }
        }
        let before = gap(self);
        self.y += before;
        let mut start = 0usize;
        loop {
            // Fit as many lines as the page holds.
            let mut end = start;
            let mut yy = self.y;
            let mut notes_h = 0.0;
            let mut notes: Vec<u32> = Vec::new();
            while end < n {
                let h = pl.lines[end].height;
                let ids = Self::line_footnotes(&pl, para, end);
                let mut extra = 0.0;
                for id in &ids {
                    extra += self.footnote_height(eng, *id);
                }
                if !ids.is_empty() && self.footnotes.is_empty() && notes.is_empty() {
                    extra += 12.0;
                }
                let fits = yy + h <= self.bottom - self.footnote_h - notes_h - extra + EPS;
                if !fits && !(end == start && self.at_top) {
                    break;
                }
                yy += h;
                notes_h += extra;
                notes.extend(ids);
                end += 1;
                if pl.lines[end - 1].page_break_after || pl.lines[end - 1].column_break_after {
                    break;
                }
            }
            // Widow and orphan control.
            let broke_on_char = end > start && (pl.lines[end - 1].page_break_after || pl.lines[end - 1].column_break_after);
            if end < n && g.widow_control && !broke_on_char && n >= 2 {
                if start == 0 && end == 1 && !self.at_top {
                    end = 0;
                } else if n - end == 1 && end - start >= 2 && !(start == 0 && end - start == 2 && self.at_top) {
                    end -= 1;
                }
            }
            if end > start {
                let oy = self.y - pl.lines[start].top;
                let bottom_y = oy + pl.lines[end - 1].top + pl.lines[end - 1].height;
                let mut decor = Vec::new();
                para_decor(&pl, self.col_x, self.y, bottom_y, start == 0, end == n, &mut decor);
                for d in decor {
                    self.push(d);
                }
                let page = self.out.pages.last().map(|p| (p.margin_left, p.margin_top, p.w, p.h)).unwrap_or_default();
                if start == 0 {
                    let mut imgs = Vec::new();
                    floating_images(&pl, para, self.col_x, self.y, page, &mut imgs);
                    for it in imgs {
                        self.push(it);
                    }
                }
                self.push(Item::Para(ParaPlace { story: Story::Body, path: path.clone(), layout: pl.clone(), lines: start as u32..end as u32, x: self.col_x, oy }));
                if start == 0 && (g.outline_level.is_some()) {
                    let pg = self.page_no();
                    self.out.heading_pages.insert(path.clone(), pg);
                }
                self.y = bottom_y;
                self.footnote_h += notes_h;
                self.footnotes.extend(notes);
                self.at_top = false;
            }
            if end >= n {
                if pl.lines[n - 1].page_break_after {
                    self.new_page(eng, true);
                    self.prev = None;
                    return;
                }
                if pl.lines[n - 1].column_break_after {
                    self.advance(eng, true);
                    return;
                }
                break;
            }
            let page_break = end > 0 && pl.lines[end - 1].page_break_after;
            let col_break = end > 0 && pl.lines[end - 1].column_break_after;
            if page_break {
                self.new_page(eng, true);
            } else {
                self.advance(eng, col_break);
            }
            // The rest of the paragraph may now be in a narrower or wider column.
            start = end;
        }
        self.prev = Some(Prev { style: g.style.clone(), contextual: g.contextual, after: g.after });
        self.pending_after = g.after;
    }

    fn place_table(&mut self, eng: &mut Engine, t: &Table, path: Path, counter: &mut Counter) {
        let doc = self.doc;
        if !self.at_top {
            self.y += self.pending_after;
        }
        self.pending_after = 0.0;
        self.prev = None;
        let tl = crate::table::layout_table(eng, doc, t, Story::Body, &path, self.col_w, counter, None);
        let header_rows: Vec<usize> = tl.rows.iter().take_while(|r| r.header).enumerate().map(|(i, _)| i).collect();
        for (ri, row) in tl.rows.iter().enumerate() {
            if self.y + row.height > self.bottom + EPS && !self.at_top {
                self.advance(eng, false);
                // Repeat header rows.
                if !header_rows.contains(&ri) {
                    for &hr in &header_rows {
                        let r = &tl.rows[hr];
                        for it in &r.items {
                            let it = offset(it, self.col_x + tl.x, self.y);
                            self.push(it);
                        }
                        self.y += r.height;
                    }
                }
            }
            for it in &row.items {
                let it = offset(it, self.col_x + tl.x, self.y);
                self.push(it);
            }
            self.y += row.height;
            self.at_top = false;
        }
    }

    /// Lays out headers and footers on every page with real page numbers.
    fn finish(mut self, eng: &mut Engine) -> DocLayout {
        self.finish_footnotes(eng);
        for (pi, page) in self.out.pages.iter().enumerate() {
            for (k, it) in page.items.iter().enumerate() {
                if let Item::Para(pp) = it {
                    self.out.index.entry((pp.story, pp.path.clone())).or_default().push((pi as u32, k as u32, false));
                }
            }
        }
        let total = self.out.pages.len().to_string();
        let doc = self.doc;
        for pi in 0..self.out.pages.len() {
            let page = &self.out.pages[pi];
            let (number, header, footer) = (page.number.to_string(), page.header, page.footer);
            let sect = doc.sections().get(page.section as usize).map(|s| s.1.clone()).unwrap_or_else(|| doc.final_section.clone());
            let pt = units::twips_to_pt;
            let x = pt(sect.margin_left + sect.gutter);
            let w = pt(sect.text_width());
            let mut hf_items = Vec::new();
            if let Some(i) = header
                && let Some(hf) = doc.header_footers.get(i as usize)
            {
                let mut tmp = Vec::new();
                layout_unpaged(eng, doc, &hf.blocks, Story::HeaderFooter(i), &Path::new(), w, &mut Counter::default(), Some((&number, &total)), &mut tmp);
                hf_items.extend(tmp.iter().map(|it| offset(it, x, pt(sect.header_dist))));
            }
            if let Some(i) = footer
                && let Some(hf) = doc.header_footers.get(i as usize)
            {
                let mut tmp = Vec::new();
                let h = layout_unpaged(eng, doc, &hf.blocks, Story::HeaderFooter(i), &Path::new(), w, &mut Counter::default(), Some((&number, &total)), &mut tmp);
                let top = self.out.pages[pi].h - pt(sect.footer_dist) - h;
                hf_items.extend(tmp.iter().map(|it| offset(it, x, top)));
            }
            for (k, it) in hf_items.iter().enumerate() {
                if let Item::Para(pp) = it {
                    self.out.index.entry((pp.story, pp.path.clone())).or_default().push((pi as u32, k as u32, true));
                }
            }
            self.out.pages[pi].hf_items = hf_items;
        }
        self.out
    }
}

pub(crate) fn layout_document(eng: &mut Engine, doc: &Document) -> DocLayout {
    let mut p = Paginator {
        doc,
        out: DocLayout::default(),
        sect: doc.final_section.clone(),
        section_index: 0,
        headers: HfRefs::default(),
        footers: HfRefs::default(),
        next_number: 1,
        page_in_section: 0,
        col_x: 0.0,
        col_w: 0.0,
        top: 0.0,
        bottom: 0.0,
        y: 0.0,
        at_top: true,
        explicit_top: true,
        prev: None,
        pending_after: 0.0,
        footnote_h: 0.0,
        footnotes: Vec::new(),
        cols: Vec::new(),
        col: 0,
        region_top: 0.0,
        max_y: 0.0,
        overflowed: false,
    };
    let mut counter = Counter::default();
    let sections = doc.sections();
    for (si, (range, sect)) in sections.iter().enumerate() {
        p.begin_section(eng, si as u32, sect);
        let next_continuous = sections.get(si + 1).is_some_and(|(_, n)| n.start == SectionStart::Continuous);
        if p.cols.len() > 1 && next_continuous {
            p.place_balanced(eng, range.clone(), &mut counter);
        } else {
            p.place_range(eng, range.clone(), &mut counter);
        }
    }
    if p.out.pages.is_empty() {
        let s = doc.final_section.clone();
        p.begin_section(eng, 0, &s);
    }
    p.finish(eng)
}

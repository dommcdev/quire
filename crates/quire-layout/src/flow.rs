//! Pagination: sections into pages, paragraphs into lines on pages, with Word's spacing, keep and
//! widow rules; headers and footers; and unpaged flows for table cells and header/footer content.

use std::sync::Arc;

use quire_place::snap_points;
use quire_model::symbols;
use quire_model::*;

use crate::art_border::art_border;
use crate::para::{Band, Label, ParaGeom, ParaLayout};
use crate::table::{Fit, InnerRow, RowOut, compound, relief, edge_width};
use crate::{DocLayout, Engine, Item, Page, ParaPlace, ShapeText};

/// Less than the 1/4096 pt that heights are whole numbers of: whether text fits on a page has no
/// tolerance. It only takes up what `f32` loses.
const EPS: f32 = 0.5 / 4096.0;

/// What the previous paragraph left for spacing decisions.
#[derive(Clone, Default)]
pub(crate) struct Prev {
    style: Option<Arc<str>>,
    contextual: bool,
    after: f32,
    boxed: Option<ParaBox>,
    /// The list definition it's an item of, and whether its space after is HTML auto spacing.
    list: Option<i32>,
    after_auto: bool,
}

impl Prev {
    /// The mark ending a table row, for the text after the table: contextual spacing goes by the
    /// paragraph before in the document, and row marks have the default style (measured in Word).
    fn row_mark(doc: &Document) -> Prev {
        Prev { style: row_mark_style(doc), ..Default::default() }
    }
}

/// The box of a paragraph's borders and shading. Paragraphs in a row with the same borders, or shaded
/// ones without any, share one if its sides are the same (measured in Word).
#[derive(Clone)]
struct ParaBox {
    borders: Borders,
    /// Its sides' indents.
    sides: [f32; 2],
    shaded: bool,
    div: Option<i64>,
}

impl ParaBox {
    fn of(g: &ParaGeom) -> ParaBox {
        // (A hanging first line is inside it.)
        let hang = g.first.min(0.0);
        let sides = if g.bidi { [g.left, g.right + hang] } else { [g.left + hang, g.right] };
        // A side that isn't given is the same as one of `none` with no size, space or colour (measured in Word).
        let b = g.borders;
        let given = |b: Option<Border>| Some(b.map_or(Border::NONE, |b| Border { color: b.color.plain(), ..b }));
        let borders = Borders { top: given(b.top), left: given(b.left), bottom: given(b.bottom), right: given(b.right), between: given(b.between), ..b };
        ParaBox { borders, sides, shaded: g.shading.is_some(), div: g.div }
    }

    fn goes_on(&self, o: &ParaBox) -> bool {
        let same = match (has_borders(&self.borders), has_borders(&o.borders)) {
            (false, false) => self.shaded && o.shaded,
            _ => self.borders == o.borders,
        };
        // (Nor does one go on into another HTML block.)
        same && self.div == o.div && self.sides.iter().zip(o.sides).all(|(a, b)| (a - b).abs() < EPS)
    }
}

/// The style of the mark that ends each table row: the default paragraph style.
pub(crate) fn row_mark_style(doc: &Document) -> Option<Arc<str>> {
    doc.styles.para_style_id(&ParaProps::default()).map(Into::into)
}

/// The style of a block's first paragraph, a table's being its first cell's.
pub(crate) fn first_style(doc: &Document, b: Option<&Block>) -> Option<Arc<str>> {
    match b? {
        Block::Para(p) => doc.styles.para_style_id(&p.props).map(Into::into),
        Block::Table(t) => first_style(doc, t.rows.first()?.cells.first()?.blocks.first()),
    }
}

/// The style of a block's last paragraph, a table's being the mark of its last row.
pub(crate) fn last_style(doc: &Document, b: Option<&Block>) -> Option<Arc<str>> {
    match b? {
        Block::Para(p) => doc.styles.para_style_id(&p.props).map(Into::into),
        Block::Table(_) => row_mark_style(doc),
    }
}

/// How a bordered paragraph sits in its box: Word draws one box around consecutive paragraphs
/// with the same borders, `between` lines inside it, and keeps each border's width and padding
/// clear of the text. `gap_above` is the spacing to the previous paragraph of the box, which its
/// side borders and shading run through.
#[derive(Clone, Copy, Default)]
pub(crate) struct BorderJoin {
    top: Option<Border>,
    bottom: Option<Border>,
    top_pad: f32,
    /// From the top of the text up to the top of the top (or between) line.
    top_line: f32,
    bottom_pad: f32,
    /// What it has of the space between it and the paragraph before in its box, and the one after:
    /// their space after is the upper one's and any more the lower one's (measured in Word).
    gap_above: f32,
    gap_below: f32,
    /// The paragraph shares its box with the one before: `top` is the line between them.
    joined: bool,
    /// The paragraph shares its box with the one after.
    joined_next: bool,
    /// Room a shadowed box takes above its top line and below its bottom line.
    shadow: [f32; 2],
}

impl BorderJoin {
    /// The box's own room above the paragraph's text. Objects count from its top (measured in Word).
    fn above(&self) -> f32 {
        if self.joined { 0.0 } else { self.top_pad }
    }

    /// Keeps that room below what's above and below the text only, too, not just the first line.
    fn clear(&self, bands: &mut [Band], pl: &ParaLayout) {
        let line = pl.lines[0].height - pl.lines[0].gap;
        for b in bands.iter_mut().filter(|b| b.left <= -10_000.0 && b.right >= 10_000.0 && b.top < line) {
            b.bottom += self.above();
        }
    }
}

/// A side that takes room: one of no line keeps its space (`none`; `nil` has none, measured in Word).
fn takes_room(b: Option<Border>) -> Option<Border> {
    b.filter(|b| b.style != BorderStyle::None || b.space > 0)
}

fn has_borders(b: &Borders) -> bool {
    [b.top, b.bottom, b.left, b.right, b.between].into_iter().any(|x| takes_room(x).is_some())
}

/// `gap` is what's left of the space above when the paragraph before has had its space after.
fn border_join(doc: &Document, pl: &ParaLayout, prev: Option<&ParaBox>, next: Option<&Block>, gap: f32) -> BorderJoin {
    if !boxed(&pl.geom) {
        return BorderJoin::default();
    }
    let this = ParaBox::of(&pl.geom);
    let own = &this.borders;
    let joined_prev = prev.is_some_and(|p| p.goes_on(&this));
    let after = next_box(doc, pl, next).filter(|(b, _)| this.goes_on(b)).map(|(_, after)| after);
    let joined_next = after.is_some();
    let gap_above = if joined_prev { gap.max(0.0) } else { 0.0 };
    // (With the room above a line between them.)
    let gap_below = after.map_or(0.0, |a| a + takes_room(own.between).map_or(0.0, |b| b.space as f32));
    if !has_borders(own) {
        return BorderJoin { gap_above, gap_below, joined: joined_prev, joined_next, ..Default::default() };
    }
    let top = if joined_prev { takes_room(own.between) } else { takes_room(own.top) };
    let bottom = if joined_next { None } else { takes_room(own.bottom) };
    let pad = |b: Option<Border>| b.map_or(0.0, |b| b.space as f32 + edge_width(b));
    // A between line keeps its padding both above and below it (measured in Word).
    let top_pad = match (joined_prev, top) {
        (true, Some(b)) => edge_width(b) + 2.0 * b.space as f32,
        _ => pad(top),
    };
    // A shadow adds its width below the box and, though it draws nothing there, above it (measured
    // in Word).
    let shade = |b: Option<Border>| b.filter(|_| own.shadow).map_or(0.0, edge_width);
    let shadow = [if joined_prev { 0.0 } else { shade(top) }, shade(bottom)];
    BorderJoin { top, bottom, top_pad: snap_points(top_pad + shadow[0]), top_line: snap_points(pad(top)), bottom_pad: snap_points(pad(bottom) + shadow[1]), gap_above, gap_below, joined: joined_prev, joined_next, shadow }
}

/// The shadow of a box with outer edges `[x0, y0, x1, y1]` and these sides: black, as wide as the
/// line casting it, right of the box from its top line down and below it from its left line on.
fn box_shadow([x0, y0, x1, y1]: [f32; 4], [l, t, r, b]: [Option<Border>; 4], grid: bool, out: &mut Vec<Item>) {
    let to_pt = crate::print::dots_to_points;
    let width = |b: Option<Border>| b.map_or(0.0, |b| if grid { to_pt(border_ink_dots(b)) } else { edge_width(b) });
    let (rw, bw) = (width(r), width(b));
    let mut push = |x: f32, y: f32, w: f32, h: f32| out.push(Item::Line { x, y, w, h, color: Rgb::BLACK, style: crate::print::Rule::Plain(BorderStyle::Single), grid });
    if r.is_some() {
        let top = y0 + width(t);
        push(x1, top, rw, y1 + bw - top);
    }
    if b.is_some() {
        let left = x0 + width(l);
        push(left, y1, x1 - left, bw);
    }
}

/// A solid page box of one colour. Word floors the stroke width and page-edge gap
/// to dots, but snaps text-relative inner edges after applying the gap.
fn solid_page_box(pb: &PageBorders, page: &mut Page) -> bool {
    let b = pb.borders;
    let sides = [b.left, b.top, b.right, b.bottom].map(|side| {
        side.filter(|b| b.style != BorderStyle::None)
    });
    let rgb = |b: Border| b.color.rgb().unwrap_or(Rgb::BLACK);
    let Some(color) = sides.iter().flatten().copied().next().map(rgb) else { return true };
    if !sides.iter().flatten().all(|b| matches!(b.style, BorderStyle::Single | BorderStyle::Thick) && rgb(*b) == color)
        || (b.shadow && sides.contains(&None))
    {
        return false;
    }
    let [lw, tw, rw, bw] = sides.map(|b| b.map_or(0, border_ink_dots));
    let dot = |p: f32| (f64::from(p) * 25.0 / 3.0).round() as i32;
    let [l, t, r, bt] = sides;
    let text_edge = |margin: f32, side: Option<Border>, direction: f32| match side {
        Some(side) => dot(margin + direction * f32::from(side.space)),
        // An open side ends at the laid-out text margin, already in page units.
        None => quire_place::dots(quire_place::from_points(margin)),
    };
    let [left, top, right, bottom] = match pb.offset_from {
        PageBorderOffset::Page => {
            // An open side contributes no gap: the adjoining rule goes to the paper edge.
            let [l, t, r, bt] = sides.map(|side| side.map_or(0, |side| {
                border_gap_dots(side) + if b.shadow { border_ink_dots(side) } else { 0 }
            }));
            [l, t, dot(page.w) - r, dot(page.h) - bt]
        }
        PageBorderOffset::Text => [
            text_edge(page.margin_left, l, -1.0) - lw,
            text_edge(page.margin_top, t, -1.0) - tw,
            text_edge(page.w - page.margin_right, r, 1.0) + rw,
            text_edge(page.h - page.margin_bottom, bt, 1.0) + bw,
        ],
    };
    let (inner_l, inner_t, inner_r, inner_b) = (left + lw, top + tw, right - rw, bottom - bw);
    let pt = crate::print::dots_to_points;
    let out = if pb.back { &mut page.hf_items } else { &mut page.border_items };
    let mut rect = |x0, y0, x1, y1, color| {
        if x1 > x0 && y1 > y0 {
            out.push(Item::Line { x: pt(x0), y: pt(y0), w: pt(x1 - x0), h: pt(y1 - y0), color, style: crate::print::Rule::Plain(BorderStyle::Single), grid: true });
        }
    };
    // Word prints the corners separately where the two sides have equal widths.
    for (from, to, width, lower) in [(top, inner_t, tw, false), (inner_b, bottom, bw, true)] {
        if lower {
            rect(left, inner_t, inner_l, inner_b, color);
            if b.shadow {
                rect(right, inner_t, right + rw, inner_b, Rgb::BLACK);
            }
            rect(inner_r, inner_t, right, inner_b, color);
        }
        if lw == width {
            rect(left, from, inner_l, to, color);
            rect(left, from, inner_l, to, color);
        }
        let start = if lw == width { inner_l } else { left };
        if lower && b.shadow {
            rect(start, bottom, inner_r, bottom + bw, Rgb::BLACK);
        }
        rect(start, from, inner_r, to, color);
        if lower && b.shadow {
            rect(right, inner_b, right + rw, bottom + bw, Rgb::BLACK);
            rect(inner_r, bottom, right + rw, bottom + bw, Rgb::BLACK);
        }
        rect(inner_r, from, right, to, color);
        if rw == width {
            rect(inner_r, from, right, to, color);
        }
    }
    true
}

/// The borders a following block's paragraph resolves to, if it's a paragraph.
fn boxed(g: &ParaGeom) -> bool {
    g.shading.is_some() || has_borders(&g.borders)
}

/// The box of the paragraph after `pl`, and what of `pl`'s space after is between them.
fn next_box(doc: &Document, pl: &ParaLayout, next: Option<&Block>) -> Option<(ParaBox, f32)> {
    match next {
        // A paragraph opening with a break has a bare line there, outside its borders.
        Some(Block::Para(np)) if !np.text.starts_with([PAGE_BREAK, COLUMN_BREAK]) => {
            let props = crate::para_props(doc, np, pl.geom.char_space, pl.geom.line_pitch);
            // Nor does it go on to one that starts a page.
            if props.page_break_before == Some(true) {
                return None;
            }
            let below = ParaGeom::from_props_settings(&props, &doc.settings);
            let g = &pl.geom;
            let list = || pl.label.as_ref().is_some_and(|l| props.numbering.flatten().map(|n| doc.numbering.abstract_of(n.num_id)) == Some(l.0.list));
            let none = g.contextual && below.style == g.style || g.after_auto && list();
            Some((ParaBox::of(&below), if none { 0.0 } else { g.after }))
        }
        _ => None,
    }
}

/// Whether line `i` holds nothing but a page or column break.
fn only_break(pl: &ParaLayout, i: usize) -> bool {
    let l = &pl.lines[i];
    (l.page_break_after || l.column_break_after)
        && pl.shaped.clusters[l.clusters.start as usize..l.clusters.end as usize]
            .iter()
            .all(|c| matches!(c.kind, crate::shape::Kind::PageBreak | crate::shape::Kind::ColumnBreak | crate::shape::Kind::Space) || crate::para::is_floating(&pl.shaped, c))
}

/// Whether line `i` stays on a full page: one that is only a break does, but not a page break ending
/// its paragraph, whose mark needs room too (measured in Word, modes 11, 14 and 15).
fn break_stays(pl: &ParaLayout, i: usize) -> bool {
    only_break(pl, i) && (pl.lines[i].column_break_after || i + 1 < pl.lines.len())
}

/// Whether section `next` goes on the page `sect` ends on. One with pages of another size doesn't
/// (measured in Word).
fn runs_on(sect: &Section, next: &Section) -> bool {
    let size = |s: &Section| (s.page_w, s.page_h, s.landscape);
    next.start == SectionStart::Continuous && size(sect) == size(next)
}

/// Whether the document lays out as before Word 2013 (compatibility mode under 15, or none).
fn legacy(doc: &Document) -> bool {
    doc.settings.no_compat_mode || (1..15).contains(&doc.settings.compat_mode)
}

/// Before Word 2013 (`compatMode < 15`), a paragraph's last line checks float overlap using its
/// effective space after (unless suppressed by contextual spacing or HTML auto-spacing rules).
fn legacy_wrap_after(doc: &Document, pl: &ParaLayout, next: Option<&Block>, in_cell_last: bool, style_after: Option<&Arc<str>>) -> f32 {
    if legacy(doc) { space_after(doc, pl, next, in_cell_last, style_after) } else { 0.0 }
}

/// A paragraph's space after, unless contextual or HTML auto spacing drops it.
fn space_after(doc: &Document, pl: &ParaLayout, next: Option<&Block>, in_cell_last: bool, style_after: Option<&Arc<str>>) -> f32 {
    if pl.geom.after <= 0.0 || (in_cell_last && pl.geom.after_auto && pl.label.is_none()) {
        return 0.0;
    }
    if pl.geom.contextual {
        let next_style = if let Some(b) = next {
            Some(first_style(doc, Some(b)))
        } else {
            style_after.map(|s| Some(s.clone()))
        };
        if next_style.is_some_and(|s| s == pl.geom.style) {
            return 0.0;
        }
    }
    if pl.geom.after_auto
        && let Some(label) = &pl.label
        && let Some(Block::Para(np)) = next
        && doc.styles.resolve_para(&np.props, &doc.numbering).numbering.flatten().is_some_and(|nr| doc.numbering.abstract_of(nr.num_id) == label.0.list)
    {
        return 0.0;
    }
    pl.geom.after
}

/// Whether a height is a whole number of 1/4096 pt, as those of the flow of text are. (Past 4,096 pt,
/// on a page without end, an `f32` isn't that exact.)
fn whole(pt: f32) -> bool {
    pt.abs() >= 4096.0 || snap_points(pt) == pt
}

/// What's left of a paragraph's space before under the space after of the one above, which Word
/// subtracts in twips and rounds once.
fn space_left(before: f32, after: f32) -> f32 {
    if after == 0.0 || before <= after {
        return if before > after { before } else { 0.0 };
    }
    let exact = |v: f32| Some((v * 20.0).round() / 20.0).filter(|&t| snap_points(t) == v).unwrap_or(v);
    snap_points(exact(before) - exact(after))
}

/// The gap above a paragraph given the one before: `max(prev after, before)`, with contextual
/// spacing between same-style paragraphs dropping both.
pub(crate) fn gap_before(prev: Option<&Prev>, pl: &ParaLayout) -> f32 {
    gap_with(prev, pl, pl.geom.before)
}

fn gap_with(prev: Option<&Prev>, pl: &ParaLayout, mut before: f32) -> f32 {
    let g = &pl.geom;
    let Some(prev) = prev else { return before };
    let same = prev.style == g.style;
    if g.contextual && same {
        before = 0.0;
    }
    // HTML auto spacing vanishes between items of one list definition (measured in Word).
    let list = pl.label.as_ref().is_some_and(|l| prev.list == Some(l.0.list));
    if list && g.before_auto {
        before = 0.0;
    }
    // The space after that contextual spacing leaves out still takes from the space before (measured
    // in Word).
    if prev.contextual && same && !(list && prev.after_auto) {
        return if g.cumulative_spacing { before } else { space_left(before, prev.after) };
    }
    let after = if list && prev.after_auto { 0.0 } else { prev.after };
    if g.cumulative_spacing { after + before } else { after + space_left(before, after) }
}

/// The list label for a paragraph, advancing the counter.
pub(crate) fn label_for(eng: &mut Engine, doc: &Document, para: &Paragraph, counter: &mut Counter) -> Option<Label> {
    let props = doc.styles.resolve_para(&para.props, &doc.numbering);
    label_with_props(eng, doc, para, counter, &props)
}

fn label_with_props(eng: &mut Engine, doc: &Document, para: &Paragraph, counter: &mut Counter, props: &ParaProps) -> Option<Label> {
    let nr = props.numbering.flatten()?;
    // An empty paragraph that ends a section (its mark holds the section break) shows no number
    // and takes none: the next paragraph is the section's first (Word).
    if para.section.is_some() && para.is_empty() {
        return None;
    }
    // A level that isn't defined has an empty number, though with a tab (measured in Word).
    let undefined = numbering::Level::new(nr.level, numbering::NumFormat::None, "", 0, 0);
    let text = counter.next(&doc.numbering, nr).unwrap_or_default();
    let level = doc.numbering.level(nr.num_id, nr.level).unwrap_or(&undefined);
    let para_style = doc.styles.para_style_id(&para.props).map(str::to_owned);
    let mut chars = (*para.mark).clone();
    chars.link = None;
    chars.underline = None;
    // The level's character style does nothing (measured in Word).
    chars.merge_from(&CharProps { style: None, ..level.chars.clone() });
    // A bullet is bold or italic only if its level says so, whatever the paragraph's mark and style are
    // (all 185 such bullets in Word's PDFs of 40 real documents; a number takes both from them).
    if level.format == numbering::NumFormat::Bullet {
        chars.bold = Some(level.chars.bold == Some(true));
        chars.italic = Some(level.chars.italic == Some(true));
    }
    // A bullet in a private-use code, or in a symbol font, takes the font Word sets it in:
    // the level's own when Word has it, else its stand-in by the font table (a missing font
    // listed with the symbol character set takes Wingdings, or Symbol for a roman family;
    // any other missing font takes the usual stand-in), which `draw_style` already resolves
    // for ordinary text. Only when that font is Symbol or Wingdings is the bullet a symbol
    // glyph; in any other font Word draws that font's box for the code, at its advance
    // (measured in Word for Arial, Georgia, Cambria, Calibri and missing fonts alike).
    let symbol = level.symbol.as_ref();
    if let Some((font, _)) = symbol.filter(|(font, _)| !font.is_empty()) {
        chars.fonts = Fonts::all(font);
    }
    let ink = eng.shaper.ink;
    eng.shaper.ink = props.shading.flatten().map_or(ink, crate::shape::ink_on);
    let (mut style, _) = eng.shaper.draw_style(doc, para_style.as_deref(), &chars);
    // The symbol font Word sets the bullet in, if it is one.
    let drawn = symbol.and_then(|_| {
        let name = style.font_name();
        symbols::is_symbol_font(name).then_some(name)
    });
    // Only fit a Unicode stand-in when that symbol font isn't installed here.
    let native = drawn.is_some_and(|f| eng.shaper.fonts.is_installed(f));
    if drawn.is_some() && !native {
        chars.fonts = Fonts::all("Arial");
        (style, _) = eng.shaper.draw_style(doc, para_style.as_deref(), &chars);
    }
    eng.shaper.ink = ink;
    let mut text = text;
    if let Some((_, raw)) = symbol {
        text = match drawn {
            // In the symbol font itself a code it has no glyph for stays that code, so Word's
            // box is drawn in that font; a stand-in shows a box instead.
            Some(font) if native => raw.chars().map(|c| symbols::symbol_to_unicode(font, c).unwrap_or(c)).collect(),
            Some(font) => symbols::symbol_text(font, raw),
            None => raw.to_string(),
        };
    }
    style.code = drawn.and(symbol).and_then(|(_, raw)| raw.chars().next().filter(|_| raw.chars().count() == 1));
    // The paragraph's highlight goes behind its number too, but only the level's own shading does
    // (measured in Word).
    if style.shaded && level.chars.shading.is_none() {
        (style.highlight, style.shaded) = (None, false);
    }
    // Nor does the highlight of the mark's character style, and only the level underlines or hides
    // the number (measured in Word).
    if chars.highlight.is_none() && !style.shaded && chars.style.is_some() {
        let plain = CharProps { style: None, ..chars.clone() };
        style.highlight = doc.styles.resolve_char(para_style.as_deref(), &plain).highlight.and_then(|h| h.shown(&doc.settings));
    }
    style.underline = level.chars.underline.unwrap_or_default().drawn();
    // (A paragraph hidden down to its mark shows nothing.)
    let hidden = |c: &CharProps| doc.styles.resolve_char(para_style.as_deref(), c).hidden == Some(true);
    style.hidden = level.chars.hidden == Some(true) || hidden(&para.mark) && para.runs.iter().all(|r| hidden(&r.props));
    if level.symbol.is_none() && !text.is_empty() && text.chars().all(|ch| eng.shaper.takes_from_times(&style, ch)) {
        style = eng.shaper.times_style(&style);
    }
    // The label's Chinese, Japanese and Korean characters take the East Asian font of the
    // document too (its mixed letters are tried after the label's own font).
    let east_style = if text.chars().any(crate::shape::is_east_asian) {
        let c = doc.styles.resolve_char(para_style.as_deref(), &chars);
        eng.shaper.east_asian_style(doc, &c, &style)
    } else {
        None
    };
    if let Some(east) = &east_style {
        style.ea_family = Some(east.family);
    }
    // A symbol-font bullet shown with a Unicode stand-in takes the original glyph's room.
    let width = match drawn.zip(symbol).and_then(|(f, (_, raw))| {
        // The two default bullets, in design units (list probes 9802). Rounding to
        // thousandths of an em can put the following text one printer dot out.
        match (f, raw.as_ref()) {
            ("symbol", "\u{F0B7}") => Some(942.0 / 2048.0),
            ("wingdings", "\u{F0A7}") => Some(937.0 / 2048.0),
            _ => symbols::symbol_text_width(f, raw),
        }
    }) {
        Some(em) => em * style.size,
        None => eng.shaper.measure(&text, &style),
    };
    let width = if style.hidden { 0.0 } else { width };
    // An empty label (`w:lvlText w:val=""`) draws nothing and adds no height to the line.
    // A label sizes its line by its ascent alone (measured in Word).
    let of_symbol = |f: &str| if eng.shaper.wp_line_height { Some(1.0 + 2.0 / style.size - symbols::symbol_descent(f)?) } else { symbols::symbol_ascent(f) };
    let (ascent, descent) = match drawn.and_then(of_symbol) {
        _ if text.is_empty() || style.hidden => (0.0, 0.0),
        Some(a) => (a * style.size, 0.0),
        _ => {
            // Its Chinese, Japanese and Korean characters count in their own font (measured in Word).
            // (A stand-in's own font doesn't.)
            let (mut asc, mut desc) = if symbol.is_some() { (eng.shaper.mark_metrics(&style).0, 0.0) } else { eng.shaper.label_metrics(&text, &style) };
            if let Some(east) = &east_style {
                let (a, d) = eng.shaper.label_metrics(&text, east);
                (asc, desc) = (asc.max(a), desc.max(d));
            }
            (asc, desc)
        }
    };
    let bullet = level.picture.as_ref().filter(|_| !style.hidden).map(|p| (p, p.scale.map(|s| s * numbering::PictureBullet::base(style.size))));
    let (text, width, ascent, descent) = match bullet {
        Some((_, [w, h])) => (String::new(), w, h, 0.0),
        None => (text, width, ascent, descent),
    };
    let picture = bullet.and_then(|(p, [_, h])| Some((p.media.clone()?, h)));
    let bounds = eng.shaper.mark_metrics(&style);
    let room = style.border_room();
    // Word uses an Arial space at the label's size, even for other label fonts.
    let space = if level.suffix == numbering::Suffix::Space { style.size * (569.0 / 2048.0) } else { 0.0 };
    let (ascent, descent) = if room > 0.0 { (bounds.0.max(ascent) + room, descent) } else { (ascent, descent) };
    // The stand-in is where the symbol font has its glyph, and as large.
    let ink = drawn.zip(symbol).filter(|_| !native && picture.is_none() && style.highlight.is_none() && style.underline == Underline::None && !style.strike && text.chars().count() == 1).and_then(|(f, (_, raw))| symbols::symbol_ink(f, raw.chars().next()?));
    // (So is the box Word draws for a code another font lacks.)
    let code = symbol.filter(|_| drawn.is_none() && picture.is_none()).and_then(|(_, raw)| raw.chars().next().filter(|_| raw.chars().count() == 1));
    let boxed = code.and_then(|c| style.outline_box(c));
    let letter = if boxed.is_some() { "■" } else { &text };
    let dx = ink.or(boxed).map_or(0.0, |ink| {
        let size = style.size;
        eng.shaper.fit_ink(letter, &mut style, ink.map(|v| v * size))
    });
    let doc_tabs = if doc.preserved.format == SourceFormat::Doc { para.props.tabs.clone() } else { None };
    Some(Label { list: doc.numbering.abstract_of(nr.num_id), text: text.into(), picture, style, width, align: level.align, suffix: level.suffix, doc_tabs, ascent, descent, bounds, room, space, span: width, dx, rise: 0.0 })
}

/// Room Word leaves between a paragraph's text and the sides of its shading and borders, in dots.
const SIDE_ROOM_DOTS: i32 = 12;

/// Room Word leaves between a paragraph's text and the sides of its shading and borders, on top
/// of the borders' own spacing, in points (measured in Word).
const SIDE_ROOM: f32 = 1.5;

/// A border's gap to the text, in printer dots: `floor(space * 25 / 3)`.
fn border_gap_dots(b: Border) -> i32 {
    (b.space as f64 * 25.0 / 3.0 + 1e-9).floor() as i32
}

/// A border's drawn thickness in printer dots: `floor(sz * 25 / 24)`.
fn border_ink_dots(b: Border) -> i32 {
    if b.style == BorderStyle::None {
        return 0;
    }
    if b.style.is_art() {
        return quire_place::dots(quire_place::from_points(b.width_pt())).max(1);
    }
    if compound(b).is_some() {
        return quire_place::dots(quire_place::from_points(edge_width(b))).max(1);
    }
    ((b.size as f64 * 25.0 / 24.0) + 1e-9).floor().max(1.0) as i32
}

/// How far a paragraph's box reaches past its text to its side borders' outer edges (left,
/// right). In a text frame a side with no border reaches no further than the frame's own
/// horizontal space allows, which the frame clip applies.
fn side_reach(b: &Borders, framed: bool) -> (f32, f32) {
    let side = |b: Option<Border>| match takes_room(b) {
        Some(b) => SIDE_ROOM + b.space as f32 + edge_width(b),
        None if framed => 0.0,
        None => SIDE_ROOM,
    };
    (side(b.left), side(b.right))
}

/// How far text wrapped around a text frame `width` wide keeps clear of it for its paragraphs'
/// side borders (left, right).
fn frame_reach(items: &[Item], width: f32) -> (f32, f32) {
    items.iter().fold((0.0f32, 0.0f32), |(l, r), it| match it {
        Item::Para(pp) if pp.path.len() == 1 => {
            let g = &pp.layout.geom;
            let (rl, rr) = side_reach(&g.borders, true);
            let hang = g.first.min(0.0);
            let (hl, hr) = if g.bidi { (0.0, hang) } else { (hang, 0.0) };
            (l.max(rl - g.left - hl), r.max(rr + pp.layout.width - g.right - hr - width))
        }
        _ => (l, r),
    })
}

/// Shading and borders drawn around a placed chunk of a paragraph whose lines run from `top`
/// to `bottom`; the box reaches past them by the borders' padding (and, joined to the paragraph
/// above, through the gap between them). Beside a wrapped object they end at its edge, with no
/// border there (measured in Word).
#[allow(clippy::too_many_arguments)]
fn para_decor(pl: &ParaLayout, lines: std::ops::Range<usize>, x: f32, top: f32, bottom: f32, first: bool, last: bool, framed: Option<f32>, exact_frame: bool, grid: (f32, f32), join: &BorderJoin, before_after: [f32; 2], out: &mut Vec<Item>) {
    const FREE: (f32, f32) = (f32::NEG_INFINITY, f32::INFINITY);
    let chunk = &pl.lines[lines.clone()];
    if chunk.iter().all(|l| l.beside.is_empty() && l.gap == 0.0) || pl.geom.shading.is_none() && !has_borders(&pl.geom.borders) {
        return decor_box(pl, lines, FREE, x, [top, bottom], [first, last], framed, exact_frame, grid, join, before_after, out);
    }
    // The part with a line's first text, and others with more of it.
    let parts = |l: &crate::LineBox| {
        let mut parts = l.beside.iter().copied().skip_while(|s| s.1 < l.left).collect::<Vec<_>>();
        let used = parts.iter().filter(|s| s.0 < l.right).count().max(1);
        parts.truncate(used);
        parts
    };
    let main = |l: &crate::LineBox| parts(l).first().copied().unwrap_or(FREE);
    // (The first line's gap may have been dropped at the page's top.)
    let dropped = chunk.iter().map(|l| l.height).sum::<f32>() > bottom - top + EPS;
    let mut y = top - if dropped { chunk[0].gap } else { 0.0 };
    let mut start = (top, true);
    let mut start_line = lines.start;
    for (k, l) in chunk.iter().enumerate() {
        let li = lines.start + k;
        let below = y + l.height;
        // Nor are they above a line that went below an object.
        if l.gap > 0.0 && !(k == 0 && dropped) {
            if k > 0 && start.0 < y {
                decor_box(pl, start_line..li, main(&chunk[k - 1]), x, [start.0, y], [first && start.1, false], framed, exact_frame, grid, join, before_after, out);
            }
            start = (y + l.gap, k == 0);
            start_line = li;
        }
        for &part in parts(l).iter().skip(1) {
            decor_box(pl, li..li + 1, part, x, [y + l.gap, below], [false; 2], framed, exact_frame, grid, join, before_after, out);
        }
        let end = k + 1 == chunk.len();
        if end || main(&chunk[k + 1]) != main(l) {
            let to = if end { bottom } else { below };
            decor_box(pl, start_line..li + 1, main(l), x, [start.0, to], [first && start.1, last && end], framed, exact_frame, grid, join, before_after, out);
            start = (to, false);
            start_line = li + 1;
        }
        y = below;
    }
}

/// The `decor` of a paragraph at `top` in text turned to run upwards: each line's shading starts
/// where its text does (measured in Word).
fn shade_from_text(pl: &ParaLayout, top: f32, decor: Vec<Item>) -> Vec<Item> {
    let g = &pl.geom;
    let left = g.left + if g.bidi { 0.0 } else { g.first.min(0.0) };
    let mut out = Vec::new();
    for it in decor {
        let (Item::Rect { x, y, w, h, .. } | Item::Pattern { x, y, w, h, .. }) = it else {
            out.push(it);
            continue;
        };
        let mut from = y;
        for (k, l) in pl.lines.iter().enumerate() {
            let to = pl.lines.get(k + 1).map_or(y + h, |next| (top + next.top).min(y + h));
            let start = (l.left - left).clamp(0.0, w);
            if to > from {
                out.push(it.reshaped(x + start, from, w - start, to - from));
                from = to;
            }
        }
    }
    out
}

/// [`para_decor`] for lines from `top` to `bottom` between the objects at `beside`, being the
/// paragraph's `first` or `last`.
#[allow(clippy::too_many_arguments)]
fn decor_box(pl: &ParaLayout, lines: std::ops::Range<usize>, beside: (f32, f32), x: f32, [top, bottom]: [f32; 2], [first, last]: [bool; 2], framed: Option<f32>, exact_frame: bool, grid: (f32, f32), join: &BorderJoin, before_after: [f32; 2], out: &mut Vec<Item>) {
    // Header and footer paragraphs lay out at (0, 0) and are moved to the margin and
    // header/footer top later; snap their edges at the final page place, then store
    // the local place back.
    let (grid_x, grid_y) = grid;
    let x = x + grid_x;
    let (top, bottom) = (top + grid_y, bottom + grid_y);
    let first_new = out.len();
    let g = &pl.geom;
    // A hanging first line (and its label) sits inside the box (Word).
    let hang = g.first.min(0.0);
    let left = g.left + if g.bidi { 0.0 } else { hang };
    let right = left + (pl.width - g.left - g.right - hang).max(0.0);
    let mut b = g.borders;
    if beside.0.is_finite() {
        b.left = None;
    }
    if beside.1.is_finite() {
        b.right = None;
    }
    let local_left = if beside.0.is_finite() { beside.0 } else { left };
    let w = (if beside.1.is_finite() { beside.1 } else { right } - local_left).max(0.0);
    let (left, b) = (x + local_left, &b);
    let dot = |pt: f32| quire_place::dots(quire_place::from_points(pt));
    let to_pt = crate::print::dots_to_points;
    let gap = |side: Option<Border>| takes_room(side).map_or(0, border_gap_dots);
    let ink = |side: Option<Border>| takes_room(side).map_or(0, border_ink_dots);
    let (l, r) = (takes_room(b.left), takes_room(b.right));
    let (top_line, bottom_line) = (join.top.filter(|_| first), join.bottom.filter(|_| last));
    let between = top_line.filter(|_| join.joined);
    let first_line = lines.start.min(pl.lines.len().saturating_sub(1));
    let parts = pl.lines[first_line].parts;
    let text_top = if !first {
        dot(top)
    } else if join.joined || join.gap_above != 0.0 {
        dot(top - join.gap_above)
    } else {
        // The shading top is the line's highlight top (measured in Word: exact line spacing
        // 400/280 twips tops at dot 600/1151, where baseline minus ascent gave 601/1152).
        // The space before the paragraph rounds with it, a border's room doesn't.
        let before = (before_after[0] - join.top_pad).max(0.0);
        let after = quire_place::from_points(if last && lines.len() == 1 { (before_after[1] - join.bottom_pad).max(0.0) } else { 0.0 });
        let parts = quire_place::LineBox { before: quire_place::from_points(before), ..parts };
        let top = quire_place::from_points(top - before);
        parts.highlight(top, parts.baseline(top, after), after).0
    };
    // A top border hangs from the first line's highlight top, with the
    // border's room counted in the space before: the space above the text
    // and any lead from "at least" spacing round together in whole dots
    // from the exact start, capped at the printed baseline less the ascent
    // without the lead, and the border sits its gap and thickness above
    // that. The lead itself is above the border, not inside it (measured
    // in Word: all 180 top borders in the reviewer's random documents,
    // modes 15 and 14, line spacing 220-360 and "at least" 330, exact;
    // the earlier printed-box inset put "at least" borders up to 61 dots
    // too high and five others a dot too high).
    let box_text_top = {
        let after = quire_place::from_points(if pl.lines.len() == 1 { before_after[1] } else { 0.0 });
        let parts = quire_place::LineBox { before: quire_place::from_points(before_after[0]), ..parts };
        let top = quire_place::from_points(top - before_after[0]);
        // The highlight top, without its one-dot shortening when nothing
        // follows the line: a border does not take that (measured in Word:
        // a preceding paragraph's space after stepped by one twip, with no
        // space after the bordered paragraph, was exact only without it).
        let above = quire_place::dots(parts.before + parts.lead);
        if above == 0 {
            quire_place::dots(top)
        } else {
            (quire_place::dots(top) + above)
                .min(parts.baseline(top, after) - quire_place::dots(parts.ascent - parts.lead))
        }
    };
    let last_line = lines.end.saturating_sub(1).min(pl.lines.len().saturating_sub(1));
    let last_top = top + (pl.lines[last_line].top - pl.lines[first_line].top);
    let at_line_bottom = (last_top + pl.lines[last_line].height - bottom).abs() < 0.01;
    let last_parts = pl.lines[last_line].parts;
    // A bottom border stands on the last line's printed box end, inset by
    // the extra from multiple spacing and the space after (the border's
    // room included) rounded together in whole dots, then let back down
    // by the extra alone in whole dots, and a dot lower when the line's
    // parts in whole dots exceed its height in whole dots; its gap and
    // thickness go below that. The extra is inside the border, unlike
    // "at least" lead at the top (measured in Word: 88 of 88 bottom
    // borders in the even-numbered review documents and 92 of 94 in the
    // odd ones, modes 15 and 14, exact; the one document missed, in both
    // modes, is a dot too high here. The earlier rule, with rule 14's
    // baseline adjustment copied in, put 11 of them a dot too low).
    let pbot = {
        let before = if last_line == pl.lead { before_after[0] } else { 0.0 };
        let after = quire_place::from_points(if last { before_after[1] } else { 0.0 });
        let parts = quire_place::LineBox { before: quire_place::from_points(before), ..last_parts };
        let height = parts.height() + quire_place::snap(after);
        let end = quire_place::dots(quire_place::from_points(last_top - before) + height);
        let below = quire_place::dots(parts.extra + after);
        let over = quire_place::dots(height) < quire_place::dots(parts.before + parts.lead)
            + quire_place::dots(parts.ascent - parts.lead) + quire_place::dots(parts.descent) + below;
        end - below + over as i32 + quire_place::dots(parts.extra)
    };
    let bottom_dot = if last && at_line_bottom { pbot } else { dot(bottom) };
    let text_bottom = if last { dot(bottom + join.gap_below) } else { dot(bottom) };
    // Framed paragraphs get the same 12 dots of side room; the frame's horizontal space
    // clips it (measured in Word in modes 11, 12, 14 and 15: hSpace 142 twips shows the
    // full 12 dots, hSpace 0 none of it, hSpace 14 about 6 dots, for exact, at-least, auto
    // and no-height frames alike).
    let room = |_side: Option<Border>| SIDE_ROOM_DOTS;
    let (l_dot, r_dot) = if framed.is_none() && !exact_frame && !g.bidi && grid_x == 0.0 && !beside.0.is_finite() && !beside.1.is_finite() {
        // Round from the column origin. The left offset rounds in its own
        // direction; the right edge subtracts the independently snapped indent
        // from the snapped column width (para-box-x, para-confirm, para-signed).
        let origin = dot(x);
        let start = if local_left < 0.0 { -dot(-local_left) } else { dot(local_left) };
        let snap = quire_place::snap_points;
        let end = dot(snap(pl.width) - snap(g.right)).max(start);
        (origin + start, origin + end)
    } else if framed.is_none() && grid_x == 0.0 && (beside.0.is_finite() || beside.1.is_finite()) {
        // Beside a wrapped object the lane's edges round as offsets from the column origin,
        // like the box above (measured in Word: origin 472 dots + lane 3580 dots + 12 room).
        let origin = dot(x);
        let off = |v: f32| if v < 0.0 { -dot(-v) } else { dot(v) };
        (origin + off(local_left), origin + off(local_left + w))
    } else {
        (dot(left), dot(left + w))
    };
    let left_inner = l_dot - room(b.left) - gap(b.left);
    let mut right_inner = r_dot + room(b.right) + gap(b.right);
    // Shading fills the border space on the top, right and bottom. Beside a left border it reaches
    // as far out as the *right* border's space, whatever the left one's, and with only one of the
    // two it stays at the text's side room (measured in Word: all shaded paragraphs of `p58.py`
    // with 15 combinations of borders, and `para-shade-gap*.docx`).
    let mut shade_left = l_dot - room(b.left) - if b.left.is_some() { gap(b.right) } else { 0 };
    if let Some(h_space) = framed {
        // The frame's horizontal space clips a borderless side's room (measured in Word).
        if takes_room(b.left).is_none() {
            shade_left = shade_left.max(dot(x - h_space));
        }
        if takes_room(b.right).is_none() {
            right_inner = right_inner.min(dot(x + pl.width + h_space));
        }
    }
    if let Some(c) = g.shading {
        // Word draws paragraph shading on the 600 dpi printer grid (measured in Word).
        let top_dot = if first && !join.joined { text_top - gap(top_line) } else { text_top };
        let shade_bottom = if last { text_bottom + gap(bottom_line) } else { text_bottom };
        let mut rect = |from: i32, to: i32| {
            if to > from && right_inner > shade_left {
                out.push(Item::grid_shading(to_pt(shade_left), to_pt(from), to_pt(right_inner - shade_left), to_pt(to - from), c, g.shade_pattern));
            }
        };
        // Word paints paragraph shading one line at a time, in a joined box
        // too; a single rectangle changes the antialiased pixels where
        // lines meet (tdf117988, tdf90906_colAutoB; joined lines measured
        // in Word: every line of the joined boxes is its own rectangle,
        // ending at the between line where there is one).
        let mut from = top_dot;
        for li in lines.start + 1..lines.end {
            let at = dot(top + (pl.lines[li].top - pl.lines[first_line].top));
            if at > from && at < shade_bottom {
                rect(from, at);
                from = at;
            }
        }
        rect(from, shade_bottom);
    }
    let left_outer = left_inner - ink(b.left);
    let right_outer = right_inner + ink(b.right);
    // With no top (or bottom) line of its own, a side runs through the
    // paragraph's own space before (or after), but no further into a
    // neighbour's larger spacing (measured in Word: a sides-only
    // paragraph between 400-twip spacings, its own 100 each way, has
    // sides 2345 to 2498 dots). A shaded paragraph's sides instead end
    // with its shading (measured in Word: the same paragraph shaded has
    // sides 683 to 796 dots, its shading's own extent).
    let box_top = if first && !join.joined && takes_room(top_line).is_some() {
        box_text_top - gap(top_line) - ink(top_line)
    } else if first && !join.joined && takes_room(b.top).is_none() && g.shading.is_some() {
        text_top
    } else if first && !join.joined && takes_room(b.top).is_none() {
        dot(top - (before_after[0] - join.top_pad).max(0.0))
    } else if first {
        dot(top - join.top_pad - join.gap_above)
    } else {
        dot(top)
    };
    let box_bottom = if last && takes_room(bottom_line).is_some() {
        bottom_dot + gap(bottom_line) + ink(bottom_line)
    } else if last && !join.joined_next && takes_room(b.bottom).is_none() && g.shading.is_some() {
        text_bottom
    } else if last && !join.joined_next && takes_room(b.bottom).is_none() {
        dot(bottom + (before_after[1] - join.bottom_pad).max(0.0))
    } else if last {
        dot(bottom + join.bottom_pad + join.gap_below)
    } else {
        dot(bottom)
    };
    // Exact-height text frames place their box by the layout padding, not the dot grid.
    // Missing measurement: how Word snaps paragraph borders and shading inside them.
    let (hx, hw, y0, y1, line_y, grid_box) = if exact_frame {
        let (reach_l, reach_r) = side_reach(b, framed.is_some());
        let hx = left - reach_l;
        let y0 = if first { top - join.top_pad - join.gap_above + join.shadow[0] } else { top };
        let y1 = if last { bottom + join.bottom_pad - join.shadow[1] + join.gap_below } else { bottom };
        (hx, w + reach_l + reach_r, y0, y1, y0 + join.top_pad - join.top_line, false)
    } else {
        let hx = to_pt(left_outer);
        let hw = to_pt(right_outer - left_outer);
        let y0 = to_pt(box_top);
        let y1 = to_pt(box_bottom);
        (hx, hw, y0, y1, to_pt(dot(top - join.gap_above - join.top_line)), true)
    };
    let drawn = |b: Option<Border>| b.filter(|b| b.style != BorderStyle::None);
    let sides = [l, top_line.filter(|_| !join.joined), r, bottom_line].map(drawn);
    if b.shadow {
        box_shadow([hx, y0, hx + hw, y1], [sides[0], sides[1].filter(|_| join.shadow[0] > 0.0), sides[2], sides[3]], grid_box, out);
    }
    // Where Word cuts the sides: at each line after the first.
    let cuts: Vec<f32> = (lines.start + 1..lines.end)
        .map(|li| to_pt(dot(top + (pl.lines[li].top - pl.lines[first_line].top))))
        .collect();
    box_lines([hx, y0, hx + hw, y1], sides, drawn(between).map(|t| (line_y, t)), &cuts, grid_box, out);
    if grid != (0.0, 0.0) {
        for it in &mut out[first_new..] {
            if let Item::Rect { x, y, grid: true, .. } | Item::Pattern { x, y, grid: true, .. } | Item::Line { x, y, grid: true, .. } = it {
                *x -= grid_x;
                *y -= grid_y;
            }
        }
    }
}

/// The lines of a box with outer edges `[x0, y0, x1, y1]` and these sides (left, top, right,
/// bottom), and one across it with its top at `between`. Lines of two strokes make a box inside
/// another; top and bottom lines go over the corners, where dotted and dashed ones are solid, and a
/// line across stays inside the sides (measured in Word).
fn box_lines([x0, y0, mut x1, mut y1]: [f32; 4], sides: [Option<Border>; 4], between: Option<(f32, Border)>, cuts: &[f32], grid: bool, out: &mut Vec<Item>) {
    let to_pt = crate::print::dots_to_points;
    let width = |b: Border| if grid { if compound(b).is_some() { edge_width(b) } else { to_pt(border_ink_dots(b)) } } else { b.width_pt() };
    let spare = |b: Option<Border>| b.map_or(0.0, |b| width(b) - if grid { to_pt(border_ink_dots(b.off_page())) } else { b.off_page().width_pt() });
    (x1, y1) = (x1 - spare(sides[2]), y1 - spare(sides[3]));
    let [l, t, r, b] = sides.map(|b| b.map(Border::off_page));
    let between = between.map(|(y, b)| (y, b.off_page()));
    let parts = |b: Border| if grid { compound(b).unwrap_or([width(b), 0.0, 0.0]) } else { compound(b).unwrap_or([b.width_pt(), 0.0, 0.0]) };
    // From a side's outer edge: where the inner box starts, or the side ends.
    let inner = |b: Option<Border>, near: bool| {
        b.map_or(0.0, |b| match compound(b) {
            Some([a, gap, _]) if near => a + gap,
            Some([_, gap, z]) => gap + z,
            None => width(b),
        })
    };
    let outer = |b: Option<Border>, near: bool| b.map_or(0.0, |b| if near || compound(b).is_none() { parts(b)[0] } else { parts(b)[2] });
    let (ix0, ix1) = (x0 + inner(l, true), x1 - inner(r, false));
    let (iy0, iy1) = (y0 + inner(t, true), y1 - inner(b, false));
    // Simple sides are painted line by line: each side is cut at `cuts`,
    // between the bars, and a bar's corners are squares of their own. At
    // the top and bottom the right corner is always its own square in
    // the bar's colour, and the left one only where side and bar are the
    // same thickness (else the bar runs over it); where they are the
    // same thickness the square is painted in the side's colour first,
    // then the bar's. A between line's corners are their own squares in
    // the side's colour, whatever its thickness. A missing side leaves
    // the bar ending at that side's inner edge (measured in Word: every
    // corner and side segment of the even joined and mixed documents,
    // and a printed probe for between lines thinner, thicker and equal
    // to the sides in another colour). Only simple sides are measured;
    // compound, relief and dotted or dashed boxes keep the general
    // path below.
    let simple = |b: Border| compound(b).is_none() && relief(b).is_none()
        && matches!(b.style.drawn(), BorderStyle::Single | BorderStyle::Thick);
    if grid && [l, t, r, b].into_iter().flatten().all(simple)
        && between.is_none_or(|(_, m)| simple(m))
    {
        let mut rect = |x: f32, y: f32, w: f32, h: f32, b: Border| {
            if w > 0.0 && h > 0.0 {
                out.push(Item::Line { x, y, w, h, color: b.color.rgb().unwrap_or(Rgb::BLACK), style: crate::print::Rule::Plain(BorderStyle::Single), grid });
            }
        };
        // A horizontal bar at `y`, `across` for a between line.
        let bar = |y: f32, bar: Border, across: bool, rect: &mut dyn FnMut(f32, f32, f32, f32, Border)| {
            let h = width(bar);
            let mut from = x0;
            if let Some(l) = l && (across || width(l) == h) {
                rect(x0, y, width(l), h, l);
                if !across {
                    rect(x0, y, width(l), h, bar);
                }
                from = x0 + width(l);
            }
            let to = r.map_or(x1, |r| x1 - width(r));
            rect(from, y, to - from, h, bar);
            if let Some(r) = r {
                if across {
                    rect(to, y, width(r), h, r);
                } else {
                    if width(r) == h {
                        rect(to, y, width(r), h, r);
                    }
                    rect(to, y, width(r), h, bar);
                }
            }
        };
        if let Some(t) = t {
            bar(y0, t, false, &mut rect);
        }
        if let Some((y, m)) = between {
            bar(y, m, true, &mut rect);
        }
        if let Some(b) = b {
            bar(y1 - width(b), b, false, &mut rect);
        }
        let top = match (t, between) {
            (Some(t), _) => y0 + width(t),
            (None, Some((y, m))) => y + width(m),
            (None, None) => y0,
        };
        let bottom = b.map_or(y1, |b| y1 - width(b));
        for (side, x) in [(l, x0), (r, r.map_or(x1, |r| x1 - width(r)))] {
            let Some(side) = side else { continue };
            let mut from = top;
            for &cut in cuts.iter().filter(|&&c| c > top && c < bottom) {
                rect(x, from, width(side), cut - from, side);
                from = cut;
            }
            rect(x, from, width(side), bottom - from, side);
        }
        return;
    }
    let mut push = |horizontal: bool, at: f32, from: f32, to: f32, thick: f32, b: Border, stroke: usize, corners: (f32, f32)| {
        let color = match (relief(b), b.color) {
            (Some(c), _) => c[stroke],
            (_, c) => c.rgb().unwrap_or(Rgb::BLACK),
        };
        let mut line = |from: f32, to: f32, style: BorderStyle| {
            if to > from {
                let (x, y, w, h) = if horizontal { (from, at, to - from, thick) } else { (at, from, thick, to - from) };
                out.push(Item::Line { x, y, w, h, color, style: crate::print::Rule::Plain(style), grid });
            }
        };
        if matches!(b.style.drawn(), BorderStyle::Dotted | BorderStyle::Dashed) {
            line(from, from + corners.0, BorderStyle::Single);
            line(from + corners.0, to - corners.1, b.style);
            line(to - corners.1, to, BorderStyle::Single);
        } else {
            line(from, to, if compound(b).is_some() { BorderStyle::Single } else { b.style });
        }
    };
    let corners = (l.map_or(0.0, width), r.map_or(0.0, width));
    for (side, x, near) in [(l, x0, true), (r, x1, false)] {
        let Some(e) = side else { continue };
        let [a, gap, z] = parts(e);
        let x = if near { x } else { x - a - gap - z };
        let (o, i) = ((y0 + outer(t, true), y1 - outer(b, false)), (iy0, iy1));
        if z > 0.0 {
            let ((ox, ow, os), (ix, iw, is)) = if near { ((x, a, 0), (x + a + gap, z, 2)) } else { ((x + a + gap, z, 2), (x, a, 0)) };
            push(false, ox, o.0, o.1, ow, e, os, (0.0, 0.0));
            if relief(e).is_some() {
                push(false, x + a, o.0, o.1, gap, e, 1, (0.0, 0.0));
            }
            // The inner box stops at a line of two strokes across.
            match between.filter(|(_, m)| compound(*m).is_some()) {
                Some((my, m)) => {
                    let [ma, mgap, _] = parts(m);
                    push(false, ix, i.0, my + ma, iw, e, is, (0.0, 0.0));
                    push(false, ix, my + ma + mgap, i.1, iw, e, is, (0.0, 0.0));
                }
                None => push(false, ix, i.0, i.1, iw, e, is, (0.0, 0.0)),
            }
        } else if matches!(e.style.drawn(), BorderStyle::Dotted | BorderStyle::Dashed)
            && let Some((my, m)) = between
        {
            push(false, x, i.0.min(my), my, a, e, 0, (0.0, 0.0));
            push(false, x, my, i.1, a, e, 0, (edge_width(m), 0.0));
        } else {
            // (A solid one goes on under single lines at its ends.)
            let end = |b: Option<Border>, inside: f32, edge: f32| if matches!(e.style.drawn(), BorderStyle::Dotted | BorderStyle::Dashed) || b.is_some_and(|b| compound(b).is_some()) { inside } else { edge };
            push(false, x, end(t, i.0, y0), end(b, i.1, y1), a, e, 0, (0.0, 0.0));
        }
    }
    for (side, y, near) in [(t, y0, true), (b, y1, false)] {
        let Some(e) = side else { continue };
        let [a, gap, z] = parts(e);
        let y = if near { y } else { y - a - gap - z };
        let (first, second) = if near { ((x0, x1), (ix0, ix1)) } else { ((ix0, ix1), (x0, x1)) };
        if z == 0.0 {
            push(true, y, x0, x1, a, e, 0, corners);
        } else {
            push(true, y, first.0, first.1, a, e, 0, corners);
            if relief(e).is_some() {
                push(true, y + a, x0 + outer(l, true), x1 - outer(r, false), gap, e, 1, corners);
            }
            push(true, y + a + gap, second.0, second.1, z, e, 2, corners);
        }
    }
    if let Some((y, m)) = between {
        let [a, gap, z] = parts(m);
        push(true, y, ix0, ix1, a, m, 0, (0.0, 0.0));
        if relief(m).is_some() {
            push(true, y + a, ix0, ix1, gap, m, 1, (0.0, 0.0));
        }
        if z > 0.0 {
            push(true, y + a + gap, ix0, ix1, z, m, 2, (0.0, 0.0));
        }
    }
}

/// The page a box of content sits on, for positioning floating objects: page size, margins, and
/// the box's origin on the page (unpaged layouts' items are relative to their box).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Frame {
    pub w: f32,
    pub h: f32,
    pub ml: f32,
    pub mr: f32,
    pub mt: f32,
    pub mb: f32,
    /// The body's top and bottom, which its header and footer can push in: drawings placed by the
    /// top and bottom margins go by these, floating tables and frames by the margins (measured in
    /// Word).
    pub body: (f32, f32),
    pub ox: f32,
    pub oy: f32,
    /// Left and right edges of the body column containing a table.
    pub column: Option<(f32, f32)>,
    /// The document grid (`w:docGrid`) the box's paragraphs use.
    pub grid: crate::DocGrid,
    /// The box is a text frame at least this high: its last paragraph's borders and shading reach
    /// its bottom, past the space after (measured in Word).
    pub text_frame: Option<f32>,
    /// The text frame's horizontal space (`w:framePr/@w:hSpace`), which its paragraphs'
    /// shading side room is clipped to.
    pub frame_h_space: f32,
    /// The box is on an even-numbered page (what `inside` and `outside` depend on).
    pub even: bool,
    /// Page x of this box's left edge for horizontal grid snapping in headers and footers;
    /// zero when layout x is already page x or the box is placed later.
    pub grid_x: f32,
    /// Page y of this box's top for vertical grid snapping in headers and footers,
    /// as `grid_x` across.
    pub grid_y: f32,
}

/// The anchor of the object at `at` in one of a text frame's own paragraphs.
fn frame_anchor<'a>(blocks: &'a [Block], at: &Pos) -> Option<&'a Anchor> {
    let [i] = at.path[..] else { return None };
    let Block::Para(p) = blocks.get(i as usize)? else { return None };
    let k = p.text.match_indices(OBJ).position(|(off, _)| off == at.offset as usize)?;
    match p.objects.get(k)? {
        Inline::Image(img) => img.anchor.as_ref(),
        Inline::Shape(d) => d.anchor.as_ref(),
        _ => None,
    }
}

/// How far inside and outside alignment stay from the page's top and bottom (measured in Word).
const INSIDE_PAGE: f32 = 18.0;

impl Frame {
    /// A frame that is just the box itself.
    fn of_box(w: f32) -> Frame {
        Frame { w, h: 100_000.0, ..Default::default() }
    }
}

/// An area text keeps clear of, in page points; `full` clears the whole width (top and bottom).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Excl {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    full: bool,
    side: WrapSide,
    /// Part of a wrap polygon (tight/through): text skips its narrow gaps.
    poly: bool,
    /// How much further down table rows keep clear.
    out: f32,
    /// It's a picture's or shape's, not a frame's or table's.
    drawn: bool,
    /// It's a text frame's (`w:framePr`).
    frame: bool,
}

/// A floating object anchored in a table cell but placed on the page (`layoutInCell="0"` before
/// Word 2013).
#[derive(Clone)]
pub(crate) struct Outside {
    items: Vec<Item>,
    excl: Vec<Excl>,
    /// Its place counts from the top of its row, whichever paragraph it's in (measured in Word),
    /// or else from the page's.
    by_row: bool,
    /// Its place counts from the left of the text column.
    by_column: bool,
    /// The box table rows keep clear of too where text goes by its outline, with its effects but
    /// for those above it (measured in Word).
    room: Option<Excl>,
    /// How far up and down it and its effects reach, if that has to stay on the page.
    stays: Option<[f32; 2]>,
    /// It's anchored in the paragraph its row opens with.
    opens: bool,
    /// It would push rows above its own, but leaves them all no room on the page.
    crowds: bool,
    behind: bool,
}

/// What a page has of something that goes by its cell's height there ([`crate::table::Held`]).
#[derive(Clone)]
struct OnPage {
    /// Its items on the page.
    items: std::ops::Range<usize>,
    /// The first row the cell doesn't reach.
    end: usize,
    /// The table's left edge, and where the cell starts on the page.
    x: f32,
    y: f32,
    fit: Fit,
    /// It started on a page before.
    goes_on: bool,
    /// What goes on on the next page.
    rest: Vec<Item>,
}

impl Excl {
    /// Lines starting above this keep clear. A line whose top is right at the object's bottom still
    /// goes beside it, one a twip lower doesn't (measured in Word).
    fn wrap_bottom(&self) -> f32 {
        if self.full { self.y1 } else { self.y1 + units::twips_to_pt(1) / 2.0 }
    }

    /// The side text from `left` on goes on. Before Word 2013 one with a square wrap that leaves no
    /// room on its left, where text should go, has it on its right (measured in Word).
    fn open_side(&self, left: f32, legacy: bool) -> WrapSide {
        if legacy && self.side == WrapSide::Left && !self.poly && self.x0 - left < 18.0 { WrapSide::Right } else { self.side }
    }

    fn band(&self, left: f32, _width: f32, y: f32, down: f32, legacy: bool) -> Band {
        let mut side = self.open_side(left, legacy);
        // A square wrap's side before Word 2013 is settled in `line_spans`, against
        // the gaps next to the object. From Word 2013 "largest" compares the column
        // gaps including wrap distances, before paragraph indents, ties to the left,
        // and "left"/"right" close the whole other side of the column (measured in
        // Word).
        if side == WrapSide::Largest && !self.poly && !legacy {
            let (l, r) = (self.x0 - left, left + _width - self.x1);
            side = if l >= r { WrapSide::Left } else { WrapSide::Right };
        }
        Band {
            top: self.y0 - y + down,
            bottom: self.wrap_bottom() - y + down,
            left: if self.full || (!legacy || self.poly) && side == WrapSide::Right { -10_000.0 } else { self.x0 - left },
            right: if self.full || (!legacy || self.poly) && side == WrapSide::Left { 10_000.0 } else { self.x1 - left },
            side,
            poly: self.poly,
            frame: self.frame,
            column: if self.drawn { left } else { 0.0 },
        }
    }
}

/// A legacy text frame: paragraphs with `w:framePr` (Word's drop caps too), kept verbatim in the
/// paragraph's `extra` and read here. Lengths in points.
pub(crate) struct TextFrame {
    /// The attributes it's made of: neighbours with the same ones share a frame.
    attrs: std::collections::BTreeMap<String, String>,
    w: f32,
    h: f32,
    h_rule: HeightRule,
    x: Option<f32>,
    y: Option<f32>,
    x_align: String,
    y_align: String,
    h_anchor: String,
    v_anchor: String,
    wrap: String,
    h_space: f32,
    v_space: f32,
    /// Degrees the text turns clockwise (`w:textDirection` tbRl 90, btLr 270; 0 horizontal).
    turn: f32,
    /// Before Word 2013 a frame without a vertical offset or alignment is in line with the text
    /// whatever its anchor; from then on only one anchored to the text is (measured in Word).
    legacy: bool,
}

impl TextFrame {
    /// The frame `para` is in. `styles_have_frames`: whether any paragraph style sets one (so
    /// paragraphs without a direct `w:framePr` can skip resolving their style).
    fn of(doc: &Document, para: &Paragraph, styles_have_frames: bool) -> Option<TextFrame> {
        if !styles_have_frames && !para.props.extra.as_deref().is_some_and(|x| x.contains("<w:framePr")) {
            return None;
        }
        // The paragraph's attributes add to its styles' one by one (measured in Word).
        let chain = doc.styles.para_style_id(&para.props).map(|id| doc.styles.chain(id)).unwrap_or_default();
        let extras = || chain.iter().map(|s| &s.para).chain([&para.props]).filter_map(|p| p.extra.as_deref());
        let mut attrs = std::collections::BTreeMap::new();
        for x in extras() {
            let Some((_, tag)) = x.split_once("<w:framePr") else { continue };
            let mut parts = tag.split('>').next()?.split('"');
            let mut own = std::collections::BTreeMap::new();
            while let (Some(name), Some(value)) = (parts.next(), parts.next()) {
                own.insert(name.trim().trim_end_matches('=').to_owned(), value.to_owned());
            }
            // An offset and an alignment are one property: either replaces an inherited other, and
            // an offset, even of 0, wins over an alignment beside it.
            for [offset, align] in [["w:x", "w:xAlign"], ["w:y", "w:yAlign"]] {
                if own.contains_key(offset) {
                    own.remove(align);
                    attrs.remove(align);
                } else if own.contains_key(align) {
                    attrs.remove(offset);
                }
            }
            attrs.append(&mut own);
        }
        let attr = |name: &str| attrs.get(name).map(String::as_str);
        // Attributes that say no more than the defaults (or nothing Word knows) leave the paragraph
        // in the text (measured in Word).
        let set = |name: &str| attr(name).and_then(|v| v.parse::<i32>().ok()).is_some_and(|v| v != 0);
        let is = |name: &str, values: &[&str]| attr(name).is_some_and(|v| values.contains(&v));
        if !(["w:w", "w:h", "w:x", "w:y"].into_iter().any(set)
            || is("w:xAlign", &["center", "right", "inside", "outside"])
            || is("w:yAlign", &["top", "center", "bottom", "inside", "outside"])
            || is("w:wrap", &["around", "tight", "through", "none"])
            || is("w:hAnchor", &["margin", "page"])
            || is("w:vAnchor", &["text"]))
        {
            return None;
        }
        let tw = |name: &str| attr(name).and_then(|v| v.parse::<i32>().ok()).map_or(0.0, units::twips_to_pt);
        let at = |name: &str, below_text: bool| attr(name).and_then(|v| v.parse::<i32>().ok()).filter(|v| *v != 0).map(|v| units::placed_to_pt(v, below_text));
        let s = |name: &str| attr(name).unwrap_or("").to_owned();
        Some(TextFrame {
            attrs: attrs.clone(),
            w: tw("w:w"),
            h: tw("w:h"),
            h_rule: match attr("w:hRule") {
                Some("exact") => HeightRule::Exact,
                Some("atLeast") => HeightRule::AtLeast,
                Some("auto") => HeightRule::Auto,
                _ if attr("w:h").is_some() => HeightRule::AtLeast,
                _ => HeightRule::Auto,
            },
            x: at("w:x", false),
            y: at("w:y", attr("w:vAnchor") == Some("text")),
            x_align: s("w:xAlign"),
            y_align: s("w:yAlign"),
            h_anchor: attr("w:hAnchor").unwrap_or("text").to_owned(),
            v_anchor: attr("w:vAnchor").unwrap_or("margin").to_owned(),
            wrap: attr("w:wrap").unwrap_or("around").to_owned(),
            // A negative space is no space (measured in Word).
            h_space: tw("w:hSpace").max(0.0),
            v_space: tw("w:vSpace").max(0.0),
            turn: match extras().filter_map(|x| x.split_once("<w:textDirection")?.1.split('"').nth(1)).last() {
                Some("tbRl" | "tbRlV") => 90.0,
                Some("btLr" | "btLrV") => 270.0,
                _ => 0.0,
            },
            legacy: legacy(doc),
        })
    }

    /// Whether the frame goes where the text has got to.
    fn in_line(&self) -> bool {
        self.y.is_none() && self.y_align.is_empty() && (self.legacy || self.v_anchor == "text")
    }

    /// The frame `block` is in: a table's when all its paragraphs are in the same one.
    fn of_block(doc: &Document, block: &Block, styles_have_frames: bool) -> Option<TextFrame> {
        match block {
            Block::Para(p) => TextFrame::of(doc, p, styles_have_frames),
            Block::Table(t) if t.props.float.is_some() => None,
            Block::Table(t) => {
                let mut blocks = t.rows.iter().flat_map(|r| &r.cells).flat_map(|c| &c.blocks);
                let first = TextFrame::of_block(doc, blocks.next()?, styles_have_frames)?;
                blocks.all(|b| TextFrame::of_block(doc, b, styles_have_frames).is_some_and(|f| f.attrs == first.attrs)).then_some(first)
            }
        }
    }

    /// Lays out the frame's `blocks` into `items` (relative to its corner) in a column `col_w`
    /// wide, and returns its width and height.
    #[allow(clippy::too_many_arguments)]
    fn layout(&self, eng: &mut Engine, doc: &Document, blocks: &[Block], story: Story, col_w: f32, counter: &mut Counter, page_info: Option<&crate::fields::PageInfo>, frame: Option<&Frame>, items: &mut Vec<Item>) -> (f32, f32) {
        let mut width = if self.w > 0.0 { self.w } else { col_w };
        // Vertical text in a frame with a height is laid out like a vertical text box: its lines run
        // down the frame's height and stack across its width. Unless the height is exact, it's at
        // least what the text would take level in the width (measured in Word).
        if self.turn != 0.0 && self.h > 0.0 {
            let mut h = self.h;
            if self.h_rule != HeightRule::Exact {
                let before = std::mem::replace(&mut eng.shaper.vertical, true);
                h = h.max(layout_unpaged(eng, doc, blocks, story, &Path::new(), width, &mut counter.clone(), page_info, None, &mut Vec::new()));
                eng.shaper.vertical = before;
            }
            let d = Drawing {
                cx: units::pt_to_emu(width),
                cy: units::pt_to_emu(h),
                anchor: None,
                parts: vec![ShapePart {
                    rect: [0.0, 0.0, 1.0, 1.0],
                    rot: 0.0,
                    flip_h: false,
                    flip_v: false,
                    geom: Geom::Preset("rect".into(), Vec::new()),
                    fill: None,
                    line: None,
                    line_w: 0.0,
                    image: None,
                    text: blocks.to_vec(),
                    insets: [0.0; 4],
                    v_align: VAlign::Top,
                    fit_text: false,
                    no_wrap: false,
                    text_rot: self.turn,
                    warp: None,
                    effects: ShapeEffects::default(),
                }],
                chart_data: None,
                pad: [0.0; 4],
                source_xml: "".into(),
            };
            items.push(drawing_item(eng, doc, &Arc::new(d), 0.0, 0.0, None, (false, 0)));
            return (width, h);
        }
        let least = if self.h_rule == HeightRule::Auto { 0.0 } else { self.h };
        let base = Frame { text_frame: Some(least), frame_h_space: self.h_space, grid_x: 0.0, grid_y: 0.0, ..frame.copied().unwrap_or(Frame::of_box(width)) };
        let mut probe = counter.clone();
        // Page and column breaks do nothing in a frame, as in a cell.
        let in_cell = std::mem::replace(&mut eng.in_cell, true);
        let mut h = layout_unpaged_impl(eng, doc, blocks, story, &Path::new(), width, &mut probe, page_info, Some(&base), items, false, [None, None], None, None, None);
        // A frame with no width takes its table's, or fits a paragraph of a single line; anything
        // longer fills the column (measured in Word).
        if self.w <= 0.0 {
            if blocks.iter().any(|b| matches!(b, Block::Table(_))) {
                let right = |it: &Item| if let Item::Line { x, w, .. } | Item::Rect { x, w, .. } | Item::Pattern { x, w, .. } = it { Some(x + w) } else { None };
                width = items.iter().filter_map(right).reduce(f32::max).unwrap_or(width);
            } else if let [Block::Para(_)] = blocks
                && let Some(pl) = items.iter().find_map(|it| if let Item::Para(pp) = it { Some(pp.layout.clone()) } else { None })
                && let [line] = &pl.lines[..]
            {
                let mut text_w = line.right - line.left;
                if text_w <= 0.0 {
                    // An empty one is as wide as its paragraph mark.
                    text_w = eng.shaper.measure("\u{b6}", &pl.shaped.styles[pl.shaped.mark_style as usize]);
                }
                let left = if pl.geom.align == Align::Left { line.left } else { pl.geom.left };
                // (Up to a whole twip.)
                let fitted = units::twips_to_pt(units::pt_to_twips(left + text_w + pl.geom.right) + 1);
                // (A picture can be wider than the column.)
                if (fitted - width).abs() > EPS {
                    width = fitted;
                    items.clear();
                    probe = counter.clone();
                    h = layout_unpaged_impl(eng, doc, blocks, story, &Path::new(), width, &mut probe, page_info, Some(&base), items, false, [None, None], None, None, None);
                }
            }
        }
        eng.in_cell = in_cell;
        *counter = probe;
        let exact = self.h_rule == HeightRule::Exact && self.h > 0.0;
        // It's cut off at the sides where its horizontal space ends, borders and all, whatever
        // its height rule (measured in Word: a shaded paragraph's 12 dots of side room show
        // only as far as hSpace reaches); an exact height cuts it off there too. Of indents
        // out of it only one at the right with a border there makes it wider (measured in
        // Word). (Not its floating objects, which can change places with others, and in a
        // frame that isn't exact only its shading and borders are cut at the sides.)
        let (left, right) = items.iter().fold((0.0f32, 0.0f32), |(l, r), it| match it {
            Item::Para(pp) if pp.path.len() == 1 => {
                let g = &pp.layout.geom;
                let (rl, rr) = side_reach(&g.borders, true);
                (l.max(rl - g.left.max(0.0)), r.max(if rr > 0.0 { rr - g.right } else { 0.0 }))
            }
            _ => (l, r),
        });
        // Shading already ends on the dot nearest that edge, so the cut leaves it that much.
        let spare = if exact { 0.06 } else { 0.12 };
        let (left, right) = (left + self.h_space + spare, right + self.h_space + spare);
        let area = if exact { [-left, 0.0, left + width + right, self.h] } else { [-left, -100_000.0, left + width + right, 200_000.0] };
        let mut on = false;
        for it in std::mem::take(items) {
            let cut = if exact { !matches!(it, Item::Image { .. } | Item::Shape { .. }) } else { matches!(it, Item::Rect { .. } | Item::Pattern { .. }) };
            if cut != on {
                items.push(Item::Clip(cut.then_some(area)));
                on = cut;
            }
            items.push(it);
        }
        if on {
            items.push(Item::Clip(None));
        }
        (width, if exact { self.h } else { h.max(least) })
    }

    /// Where a frame `w` by `h` goes on page `fr`, for a column at `col` (x, width) with the text
    /// so far ending at `flow_y`.
    fn position(&self, w: f32, h: f32, fr: &Frame, col: (f32, f32), flow_y: f32) -> (f32, f32) {
        let (lo, hi) = match self.h_anchor.as_str() {
            "margin" => (fr.ml, fr.w - fr.mr),
            "page" => (0.0, fr.w),
            _ => (col.0, col.0 + col.1),
        };
        // Inside and outside are a side of the page that depends on its number.
        let side = |align: &str, start: &'static str, end: &'static str| match align {
            "inside" if fr.even => end,
            "outside" if !fr.even => end,
            _ => start,
        };
        let x_align = match self.x_align.as_str() {
            a @ ("inside" | "outside") => side(a, "left", "right"),
            a => a,
        };
        let x = match x_align {
            "center" => lo + (hi - lo - w) / 2.0,
            // On either side of the page, or without an offset from it, a frame stands in the margin
            // beside the text if there's room (measured in Word).
            "right" if self.h_anchor == "page" => (fr.w - fr.mr + self.h_space).min(hi - w),
            "right" => hi - w,
            _ if self.h_anchor == "page" && self.x.is_none() => (fr.ml - w - self.h_space).max(0.0),
            _ => lo + self.x.unwrap_or(0.0),
        };
        let (lo, hi) = match self.v_anchor.as_str() {
            "margin" => (fr.mt, fr.h - fr.mb),
            "page" => (0.0, fr.h),
            _ => (flow_y, flow_y),
        };
        let inset = if self.v_anchor == "page" { INSIDE_PAGE } else { 0.0 };
        let y = match self.y_align.as_str() {
            _ if self.y.is_some() => lo + self.y.unwrap_or(0.0),
            // With a text anchor Word treats the legacy alignment codes as signed twip offsets from
            // the next line (measured in Word, 0.2 pt per code).
            align if self.v_anchor == "text" => {
                let code = ["top", "center", "bottom", "inside", "outside"].iter().position(|a| *a == align);
                flow_y - code.map_or(0.0, |c| 0.2 * (c + 1) as f32)
            }
            "center" => lo + (hi - lo - h) / 2.0,
            a @ ("inside" | "outside") => if side(a, "top", "bottom") == "top" { lo + inset } else { hi - inset - h },
            "bottom" => hi - h,
            "top" => lo,
            _ if self.in_line() => flow_y,
            _ => lo,
        };
        // It stays on the page (measured in Word).
        (x, if y > 0.0 && fr.h > 0.0 { y.min((fr.h - h).max(0.0)) } else { y })
    }
}

/// Bounding box of an already-placed floating object on the current page/cell, used to enforce
/// `wp:anchor/@allowOverlap="0"`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlacedFloat {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    allow_overlap: bool,
    /// Text goes around it, or keeps above and below.
    wrapped: bool,
}

/// What the block being placed put on the page for text to wrap around: a paragraph's floating
/// objects, a frame or a floating table.
#[derive(Clone)]
struct Raised {
    block: usize,
    page: usize,
    /// A frame's or table's corner.
    at: (f32, f32),
    excl: Vec<Excl>,
    /// A paragraph's objects.
    items: Vec<Item>,
    placed: Vec<PlacedFloat>,
}

/// Where layout can start again to have text wrap around a float anchored below it.
#[derive(Clone)]
struct Restart {
    block: usize,
    col: usize,
    carry: Option<Prev>,
    /// The space after of the last paragraph on the page or column before.
    above_after: f32,
    open_box: Option<(ParaBox, f32)>,
    at: Checkpoint,
}

/// The columns of a page being tried at a height.
struct Balance {
    page: usize,
    height: f32,
    /// How high its columns were together when the text went on to the next page.
    placed: f32,
    /// The page's footnotes, if they have their room before the text, and that room.
    notes: Vec<u32>,
    notes_h: f32,
}


/// One line of a page's notes in their stream, or a whole item that isn't a paragraph.
struct NoteUnit {
    /// The paragraph it is a line of, in the stream's sources, and which line.
    src: usize,
    line: usize,
    /// Where the line starts in the stream, and where the next line starts (or the stream
    /// ends): the space after a note is in the height of its last line.
    top: f32,
    end: f32,
    /// Which paragraph of the stream it is in, which of that paragraph's lines on the page
    /// it is, and how many of them there are.
    para: usize,
    at: usize,
    of: usize,
    widow: bool,
    keep: bool,
    /// Anything drawn with this line that isn't a paragraph, at its place in the stream.
    extra: Vec<Item>,
}

/// A page's notes as one stream of lines, to be balanced across the columns of their area.
#[derive(Default)]
struct NoteStream {
    sources: Vec<Item>,
    units: Vec<NoteUnit>,
    total: f32,
}

impl NoteStream {
    /// Where a column starting at unit `at` starts in the stream: the first column keeps
    /// the space above the first note, later ones start at their first line.
    fn start(&self, at: usize) -> f32 {
        if at == 0 { 0.0 } else { self.units[at].top }
    }

    /// The height of units `from..to` in one column.
    fn height(&self, from: usize, to: usize) -> f32 {
        if from >= to { 0.0 } else { self.units[to - 1].end - self.start(from) }
    }

    /// Whether the stream may break before unit `at`: between paragraphs, or inside one
    /// leaving at least two of its lines on each side under widow control, and never
    /// inside a paragraph kept together.
    fn may_break(&self, at: usize) -> bool {
        if at == 0 || at >= self.units.len() {
            return true;
        }
        let (before, unit) = (&self.units[at - 1], &self.units[at]);
        if before.para != unit.para {
            return true;
        }
        if unit.keep {
            // Kept together in the balancing; the caller that fills a fixed
            // height forces a break when nothing else fits.
            return false;
        }
        !unit.widow || (unit.at >= 2 && unit.of - unit.at >= 2)
    }

    /// The stream balanced across `cols` columns: where each column starts, and the height
    /// of the tallest. The columns are filled to nearly the same height, splitting inside
    /// a note where widow control allows; of the ways that keep the tallest column as
    /// short as it can be, the earlier columns are the taller.
    fn balanced(&self, cols: usize) -> (Vec<usize>, f32) {
        let n = self.units.len();
        if n == 0 || cols <= 1 {
            return ((0..=cols).map(|c| if c == 0 { 0 } else { n }).collect(), self.height(0, n));
        }
        // best[c][to]: the shortest tallest column for the first `to` units in `c`
        // columns, the column heights of that choice (for the earlier-taller
        // tie-break), and where its last column starts. Empty columns come last.
        // Heights are copied only when a choice improves, not for every candidate:
        // this runs for every line that refers to a note.
        let mut best: Vec<Vec<Option<(f32, Vec<i32>, usize)>>> = vec![vec![None; n + 1]; cols + 1];
        best[0][0] = Some((0.0, Vec::new(), 0));
        for c in 1..=cols {
            for to in 0..=n {
                let mut choice: Option<(f32, Vec<i32>, usize)> = None;
                for from in 0..=to {
                    if from < to && !self.may_break(from) {
                        continue;
                    }
                    if from == to && to < n {
                        continue;
                    }
                    let Some((tallest, heights, _)) = &best[c - 1][from] else { continue };
                    let height = self.height(from, to);
                    let tallest = tallest.max(height);
                    let better = match &choice {
                        None => true,
                        Some((best_tallest, best_heights, _)) => {
                            tallest < best_tallest - EPS
                                || (tallest <= best_tallest + EPS
                                    && heights.iter().copied().chain([(height * 4096.0).round() as i32]).cmp(best_heights.iter().copied()) == std::cmp::Ordering::Greater)
                        }
                    };
                    if better {
                        let mut heights = heights.clone();
                        heights.push((height * 4096.0).round() as i32);
                        choice = Some((tallest, heights, from));
                    }
                }
                best[c][to] = choice;
            }
        }
        match &best[cols][n] {
            Some((tallest, _, _)) => {
                let mut splits = vec![n];
                let (mut c, mut to) = (cols, n);
                while c > 0 {
                    let from = best[c][to].as_ref().map_or(0, |b| b.2);
                    splits.push(from);
                    to = from;
                    c -= 1;
                }
                splits.reverse();
                (splits, *tallest)
            }
            // A paragraph that may not break at all, and is the whole stream: one column.
            None => ((0..=cols).map(|c| if c == 0 { 0 } else { n }).collect(), self.height(0, n)),
        }
    }

    /// The stream filled into `cols` columns of `room` height each, for a note that runs
    /// over to the next page: where each column starts, and how many units fit.
    fn filled(&self, cols: usize, room: f32) -> (Vec<usize>, usize) {
        let n = self.units.len();
        let mut splits = vec![0];
        let mut at = 0;
        for _ in 0..cols {
            if at >= n {
                splits.push(n);
                continue;
            }
            // The most that fits, breaking where the stream may break; if a paragraph
            // that may not break starts the column and is taller than it, it breaks anyway.
            let mut to = at;
            while to < n && self.height(at, to + 1) <= room + EPS {
                to += 1;
            }
            while to > at && to < n && !self.may_break(to) {
                to -= 1;
            }
            if to == at {
                to = (at + 1).min(n);
                while to < n && self.height(at, to + 1) <= room + EPS {
                    to += 1;
                }
            }
            splits.push(to);
            at = to;
        }
        (splits, at)
    }

    /// Draws units `range` in a column at `x`, its first line at `top`.
    fn draw(&self, page: &mut Paginator, range: std::ops::Range<usize>, x: f32, top: f32) {
        if range.is_empty() {
            return;
        }
        let dy = top - self.start(range.start);
        let mut at = range.start;
        while at < range.end {
            let unit = &self.units[at];
            for it in &unit.extra {
                page.push(offset(it, x, dy));
            }
            // The lines of one paragraph in this column, drawn together.
            let mut to = at + 1;
            while to < range.end && self.units[to].src == unit.src && self.units[to].line == self.units[to - 1].line + 1 {
                to += 1;
            }
            if let Item::Para(pp) = &self.sources[unit.src] {
                let mut piece = pp.clone();
                piece.lines = unit.line as u32..self.units[to - 1].line as u32 + 1;
                piece.x += x;
                piece.oy += dy;
                page.push(Item::Para(piece));
            }
            at = to;
        }
    }

    /// The units from `at` on, as items to go on to the next page with their heights.
    fn rest(&self, at: usize) -> Vec<(Item, f32)> {
        let mut out = Vec::new();
        let mut k = at;
        while k < self.units.len() {
            let unit = &self.units[k];
            let mut to = k + 1;
            while to < self.units.len() && self.units[to].src == unit.src && self.units[to].line == self.units[to - 1].line + 1 {
                to += 1;
            }
            if let Item::Para(pp) = &self.sources[unit.src] {
                let mut piece = pp.clone();
                piece.lines = unit.line as u32..self.units[to - 1].line as u32 + 1;
                piece.x = 0.0;
                piece.oy = -piece.layout.lines[unit.line].top;
                out.push((Item::Para(piece), self.units[to - 1].end - unit.top));
            }
            k = to;
        }
        out
    }
}

/// How wide a text box whose lines don't wrap is with text up to `room` points wide: what's beside
/// its text in the size it's stored with adds to it, and an empty paragraph is as wide as its mark
/// (measured in Word).
fn no_wrap_width(eng: &mut Engine, doc: &Document, d: &Drawing, room: f32) -> Option<f32> {
    let [part] = &d.parts[..] else { return None };
    if !part.no_wrap
        || part.text.is_empty()
        || (part.fit_text && part.warp.is_none())
        || part.follows_path()
        || part.text_rot != 0.0
        || part.rect != [0.0, 0.0, 1.0, 1.0]
    {
        return None;
    }
    let (w, h) = d.size();
    let ins = part.insets[0] + part.insets[2] + crate::geom::text_rect(part, d.is_vml(), w, h).map_or(0.0, |r| (1.0 - (r[2] - r[0])) * w);
    let max = (room - ins).max(4.0);
    let mut probe = Vec::new();
    layout_unpaged(eng, doc, &part.text, Story::Comment(u32::MAX), &Path::new(), max, &mut Counter::default(), None, None, &mut probe);
    let lines = probe.iter().filter_map(|it| if let Item::Para(pp) = it { Some(&pp.layout.lines) } else { None });
    let tw = lines.map(|l| if let [l] = &l[..] { (l.right - l.left).min(max) } else { max }).fold(0.0f32, f32::max);
    let tw = if tw > 0.0 { tw } else { part.text.iter().filter_map(Block::as_para).map(|p| {
        let mark = eng.shaper.draw_style(doc, doc.styles.para_style_id(&p.props), &p.mark).0;
        eng.shaper.measure("¶", &mark)
    }).fold(0.0f32, f32::max) };
    // (A hair more than the text, so it fits when laid out again.)
    (tw > 0.0).then_some(tw + ins + if part.line.is_some() { part.line_w } else { 0.0 } + 0.05)
}

/// The room an object `w`×`h` points large takes beyond its box.
fn object_room(obj: &Inline, w: f32, h: f32) -> [f32; 4] {
    match obj {
        Inline::Image(img) => img.room(w, h),
        Inline::Shape(d) => d.room(w, h),
        _ => [0.0; 4],
    }
}

/// Where something `size` long starts, centred from `lo` to `hi`: Word halves in 65536ths of a point,
/// then rounds to whole twips (35 of the 37 cases a half twip off in `wmpos_*` and watermarks; the
/// other two are on their side).
fn centred(lo: f32, hi: f32, size: f32) -> f32 {
    let fixed = |v: f32| ((v as f64 * 20.0).round() * 3276.8).round();
    let (lo, hi) = (fixed(lo), fixed(hi));
    (((lo + ((hi - lo - fixed(size)) / 2.0).floor()) / 3276.8).round() / 20.0) as f32
}

/// The room an aligned VML shape takes beyond its box, or that box on its side: up to the bounds of
/// what's drawn and its curves' handles, outline included and, but for WordArt, its shadow, in whole
/// pixels of 0.75pt from the box's top left corner (measured in Word).
fn drawn_room(eng: &mut Engine, doc: &Document, d: &Drawing, w: f32, h: f32) -> Option<[f32; 4]> {
    let [part] = &d.parts[..] else { return None };
    if !d.is_vml() {
        return None;
    }
    let mut part = part.clone();
    if let Some(path) = part.effects.text_path.clone() {
        part.geom = eng.shaper.text_path_outlines(doc, &part, &path, w, h)?;
    }
    let (sw, sh) = if d.on_side() { (h, w) } else { (w, h) };
    let half = if part.line.is_some() { part.line_w / 2.0 } else { 0.0 };
    let mut room = [0.0f32; 4];
    for p in crate::geom::part_paths(&part, w, h).iter().flatten().flat_map(|c| c.points.iter().chain(c.curves.iter().flat_map(|c| &c.control))) {
        let past = [(w - sw) / 2.0 - p[0], (h - sh) / 2.0 - p[1], p[0] - (w + sw) / 2.0, p[1] - (h + sh) / 2.0];
        for i in 0..4 {
            let size = [0.0, 0.0, sw, sh][i];
            let edge = past[i] + half - 0.01;
            if edge > 0.0 {
                room[i] = room[i].max(((size + edge) / 0.75).ceil() * 0.75 - size);
            }
        }
    }
    // (But for WordArt, one with nothing beyond its box is as large as the nearest whole pixels.)
    if room == [0.0; 4] && !d.on_side() && part.effects.text_path.is_none() {
        let more = |size: f32| (size / 0.75).round() * 0.75 - size;
        (room[2], room[3]) = (more(sw).max(0.0), more(sh).max(0.0));
    }
    if let Some(s) = part.effects.shadow.filter(|_| part.effects.text_path.is_none()) {
        room = std::array::from_fn(|i| room[i] + s.room()[i]);
    }
    Some(room)
}

/// Whether `blocks` have a table cell keep to its top whatever its alignment: before Word 2013 under
/// `w:doNotVertAlignCellWithSp`, those with a floating object placed in the cell or an in-line shape
/// among them, not in a table of theirs (measured in Word).
pub(crate) fn keeps_cell_top(doc: &Document, blocks: &[Block]) -> bool {
    let set = &doc.settings;
    set.dont_align_cell_with_float && (set.no_compat_mode || set.compat_mode < 15)
        && blocks.iter().filter_map(Block::as_para).flat_map(|p| &p.objects).any(|o| match o {
            Inline::Image(i) => i.anchor.as_ref().is_some_and(|a| in_cell(doc, a)),
            Inline::Shape(d) => d.anchor.as_ref().is_none_or(|a| in_cell(doc, a)),
            _ => false,
        })
}

/// The widest of a paragraph's floats that text wraps around and that stay in its table cell,
/// effects included: an autofit column is at least that wide, wherever they're placed in it
/// (measured in Word).
pub(crate) fn widest_cell_float(eng: &mut Engine, doc: &Document, p: &Paragraph, room: f32) -> f32 {
    let mut widest = 0.0f32;
    for obj in &p.objects {
        let (a, cx, cy) = match obj {
            Inline::Image(Image { anchor: Some(a), cx, cy, .. }) => (a, *cx, *cy),
            Inline::Shape(d) => match &d.anchor {
                Some(a) => (a, d.cx, d.cy),
                None => continue,
            },
            _ => continue,
        };
        if a.wrap == Wrap::None || !in_cell(doc, a) {
            continue;
        }
        let w = match obj {
            Inline::Shape(d) => no_wrap_width(eng, doc, d, room),
            _ => None,
        }
        .unwrap_or(units::emu_to_pt(cx));
        let pad = object_room(obj, w, units::emu_to_pt(cy));
        widest = widest.max(w + pad[0] + pad[2]);
    }
    widest
}

/// An object of a relative size as big as it is on `fr`'s page: the share of the page is its outer
/// box, from which its effects take their room (measured in Word). `None` if it's as it is stored,
/// which is as an odd page has it.
fn rel_sized(eng: &mut Engine, doc: &Document, obj: &Inline, a: &Anchor, fr: &Frame) -> Option<Inline> {
    let on_page = |rel: Option<(RelSizeFrom, u32)>, own: units::Emu, size: f32, start: f32, end: f32, down: bool| {
        let (from, _) = rel.filter(|_| fr.even)?;
        let odd = if doc.settings.mirror_margins && !down { (end, start) } else { (start, end) };
        let odd = from.length(size, odd.0, odd.1, down, false);
        (odd > 0.0).then(|| (own as f32 * (from.length(size, start, end, down, true) / odd)) as units::Emu)
    };
    let (cx, cy, pad) = match obj {
        Inline::Image(i) => (i.cx, i.cy, i.effect_pad()),
        Inline::Shape(d) => {
            let drawn = a.rel_size != [None, None] && a.wrap == Wrap::None;
            let (w, h) = d.size();
            let drawn = drawn.then(|| drawn_room(eng, doc, d, w, h)).flatten();
            (d.cx, d.cy, drawn.unwrap_or(d.pad))
        }
        _ => return None,
    };
    let inner = |rel: Option<_>, outer: units::Emu, pad: f32| if rel.is_some() { units::pt_to_emu(((units::emu_to_pt(outer) - pad) * 20.0).round().max(1.0) / 20.0) } else { outer };
    let w = inner(a.rel_size[0], on_page(a.rel_size[0], cx, fr.w, fr.ml, fr.mr, false).unwrap_or(cx), pad[0] + pad[2]);
    let h = inner(a.rel_size[1], on_page(a.rel_size[1], cy, fr.h, fr.mt, fr.mb, true).unwrap_or(cy), pad[1] + pad[3]);
    if (w, h) == (cx, cy) {
        return None;
    }
    let mut obj = obj.clone();
    match &mut obj {
        Inline::Image(i) => (i.cx, i.cy) = (w, h),
        Inline::Shape(d) => {
            let d = Arc::make_mut(d);
            (d.cx, d.cy) = (w, h);
        }
        _ => {}
    }
    Some(obj)
}

/// Places a paragraph's floating images: items (box-relative) and the areas text wraps around
/// (page points). Only those anchored at `anchors` in its text. `col` is the column's (x, width) and `top` the paragraph's top, on the page.
/// `cell` gives the left inset and full width of the enclosing cell. Floats laid out in it
/// ([`in_cell`]) resolve relative to the cell box `(0..w)`, others relative to the page `fr`.
#[allow(clippy::too_many_arguments)]
fn floating_images(
    eng: &mut Engine,
    doc: &Document,
    para: &Paragraph,
    story: Story,
    path: &Path,
    anchors: std::ops::Range<usize>,
    col: (f32, f32),
    top: f32,
    before_up: f32,
    fr: &Frame,
    cell: Option<(f32, f32)>,
    out: &mut Vec<Item>,
    excl: &mut Vec<Excl>,
    placed: &mut Vec<PlacedFloat>,
) {
    if !para.objects.iter().any(|o| matches!(o, Inline::Image(Image { anchor: Some(_), .. })) || matches!(o, Inline::Shape(d) if d.anchor.is_some())) {
        return;
    }
    let legacy = legacy(doc);
    // Before Word 2013, non-wrapping objects take their column origin from the line
    // after this paragraph's wrapped objects have been placed, in either anchor order.
    let earlier = excl.len();
    let objects = para.text.match_indices(OBJ).zip(para.objects.iter());
    fn anchor(obj: &Inline) -> Option<&Anchor> {
        match obj {
            Inline::Image(i) => i.anchor.as_ref(),
            Inline::Shape(d) => d.anchor.as_ref(),
            _ => None,
        }
    }
    let defer = |obj: &Inline| anchor(obj).is_some_and(|a| a.wrap == Wrap::None);
    let split = legacy && cell.is_none() && para.objects.len() > 1
        && para.objects.iter().filter_map(anchor).any(|a| a.wrap == Wrap::None && a.rel_x == AnchorRel::Column && a.align_x.is_none());
    let first = objects.clone().filter(|(_, o)| !split || !defer(o));
    let last = split.then_some(objects).into_iter().flatten().filter(|(_, o)| defer(o));
    for ((off, _), obj) in first.chain(last) {
        if !anchors.contains(&off) {
            continue;
        }
        // Objects in hidden text don't show (measured in Word).
        if para.runs.get(para.runs.partition_point(|r| r.end as usize <= off)).is_some_and(|r| doc.styles.resolve_char(para.props.style.as_deref(), &r.props).hidden == Some(true)) {
            continue;
        }
        let (a, cx, cy) = match obj {
            Inline::Image(img) => match &img.anchor {
                Some(a) => (a, img.cx, img.cy),
                None => continue,
            },
            Inline::Shape(d) => match &d.anchor {
                Some(a) => (a, d.cx, d.cy),
                None => continue,
            },
            _ => continue,
        };
        let sized = rel_sized(eng, doc, obj, a, fr);
        let (obj, cx, cy) = match &sized {
            Some(o @ Inline::Image(i)) => (o, i.cx, i.cy),
            Some(o @ Inline::Shape(d)) => (o, d.cx, d.cy),
            _ => (obj, cx, cy),
        };
        let by_side = a.rel_x == AnchorRel::Page && matches!(a.align_x, Some(PosAlign::Start | PosAlign::End));
        let page_inset = if a.rel_y == AnchorRel::Page && matches!(a.align_y, Some(PosAlign::Inside | PosAlign::Outside)) { INSIDE_PAGE } else { 0.0 };
        let raw_align_x = a.align_x;
        let rel_y = if legacy && a.rel_y == AnchorRel::OutsideMargin { AnchorRel::InsideMargin } else { a.rel_y };
        let a = &Anchor {
            rel_x: a.rel_x.on_page(fr.even),
            rel_y: rel_y.on_page(fr.even),
            align_x: a.align_x.map(|al| al.on_page(fr.even)),
            align_y: a.align_y.map(|al| al.on_page(fr.even)),
            ..a.clone()
        };
        let fp = match obj {
            Inline::Image(img) => Some(img.floating_picture()),
            _ => None,
        };
        let (mut w, mut h) = match &fp {
            Some(p) => (p.w, p.h),
            None => ((cx / 635) as f32 / 20.0, (cy / 635) as f32 / 20.0),
        };
        // A box fitted to its text is whole twips large too, to the nearest (measured in Word).
        let whole = |v: f32| (v * 20.0).round() / 20.0;
        let mut fitted: Option<Arc<Drawing>> = None;
        // A text box whose lines don't wrap (`bodyPr wrap="none"`) is as wide as its text whatever
        // its stored width. Text of several lines, by a break or because it's wider than the page
        // between its margins (where it does wrap), takes all that width (Word).
        // Its top left corner stays: that of its box on its side when it's turned nearer a quarter.
        let mut turned = (0.0, 0.0);
        // In a table of fixed column widths its cell limits it instead (measured in Word).
        let room = if cell.is_some() && in_cell(doc, a) && eng.fixed_columns { col.1 } else { fr.w - fr.ml - fr.mr };
        if let Inline::Shape(d) = obj
            && let Some(fit) = no_wrap_width(eng, doc, d, room)
        {
            if (d.parts[0].rot.rem_euclid(180.0) - 90.0).abs() <= 45.0 {
                turned = ((w - fit) / 2.0, (fit - w) / 2.0);
            }
            w = whole(fit);
            let mut g = (**d).clone();
            g.cx = units::pt_to_emu(w);
            g.parts[0].no_wrap = false;
            fitted = Some(Arc::new(g));
        }
        // Word fits the box to its laid-out text, even when the saved extent is taller.
        // Inside a VML `v:group`, any child with `mso-fit-shape-to-text:t` causes Word to refit
        // auto-fit children to their text height and tighten the group's bounding box to the union
        // of its children (shifting unaligned offsets, or rescaling to `mso-{width,height}-percent`
        // while keeping auto-fit children at their fitted text height; measured in Word).
        let is_vml_group = matches!(obj, Inline::Shape(d) if d.source_xml
            .split_once("<w:txbxContent")
            .map_or(&*d.source_xml, |(head, _)| head)
            .contains("<v:group"));
        let linked = matches!(obj, Inline::Shape(d) if d.parts.first().is_some_and(|p| eng.chains.linked(p)));
        let fits = |d: &Drawing| {
            !is_vml_group
                && d.parts.len() == 1
                && !d.parts[0].text.is_empty()
                && !linked
                && (d.source_xml.contains("<a:spAutoFit")
                    || d.parts[0].effects.auto_fit_height
                    || d.source_xml.split_once("<v:textbox").and_then(|(_, tail)| tail.split_once('>'))
                        .is_some_and(|(attrs, _)| attrs.contains("mso-fit-shape-to-text:t")))
        };
        if let Inline::Shape(d) = obj
            && is_vml_group
            && !d.parts.is_empty()
            && d.parts.iter().any(|p| p.effects.auto_fit_height)
        {
            let (min_x, max_x) = d.parts.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p.rect[0]), hi.max(p.rect[0] + p.rect[2]))
            });
            let span_x = (max_x - min_x).max(1e-6);
            let w_new = if a.rel_size[0].is_some() { w } else { (w * span_x).max(1.0) };
            if a.rel_size[0].is_none() && a.align_x.is_none() {
                turned.0 += min_x * w;
            }
            let x_rects: Vec<(f32, f32)> = d.parts.iter().map(|p| ((p.rect[0] - min_x) / span_x, p.rect[2] / span_x)).collect();
            let needs: Vec<Option<f32>> = d.parts.iter().enumerate().map(|(i, p)| {
                if !p.effects.auto_fit_height || p.text_rot != 0.0 {
                    return None;
                }
                let ins = p.text_room();
                let iw = (w_new * x_rects[i].1 - ins[0] - ins[2]).max(4.0);
                let th = if p.text.is_empty() {
                    0.0
                } else {
                    layout_unpaged(eng, doc, &p.text, Story::Comment(u32::MAX), &Path::new(), iw, &mut Counter::default(), None, None, &mut Vec::new())
                };
                Some(th + ins[1] + ins[3])
            }).collect();

            let align_y_eff = a.align_y.filter(|_| a.rel_y != AnchorRel::Paragraph);
            let mut g = fitted.as_deref().unwrap_or(d).clone();
            let h_new = if a.rel_size[1].is_none() {
                let mut min_y = f32::INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for (i, p) in d.parts.iter().enumerate() {
                    let y0 = p.rect[1] * h;
                    let ph = needs[i].unwrap_or(p.rect[3] * h);
                    min_y = min_y.min(y0);
                    max_y = max_y.max(y0 + ph);
                }
                let h_new = (max_y - min_y).max(1.0);
                if align_y_eff.is_none() {
                    turned.1 += min_y;
                }
                for (i, p) in g.parts.iter_mut().enumerate() {
                    let y0 = p.rect[1] * h;
                    let ph = needs[i].unwrap_or(p.rect[3] * h);
                    p.rect = [x_rects[i].0, (y0 - min_y) / h_new, x_rects[i].1, ph / h_new];
                }
                h_new
            } else {
                let u_min = d.parts.iter().map(|p| p.rect[1]).fold(f32::INFINITY, f32::min);
                let mut scale = f32::INFINITY;
                for (i, p) in d.parts.iter().enumerate() {
                    let dy = p.rect[1] - u_min;
                    if let Some(nh) = needs[i] {
                        if dy > 1e-6 {
                            scale = scale.min(((h - nh) / dy).max(0.0));
                        }
                    } else {
                        let span = dy + p.rect[3];
                        if span > 1e-6 {
                            scale = scale.min(h / span);
                        }
                    }
                }
                if !scale.is_finite() {
                    scale = h;
                }
                for (i, p) in g.parts.iter_mut().enumerate() {
                    let ry = (p.rect[1] - u_min) * scale / h;
                    let rh = match needs[i] {
                        Some(nh) => nh / h,
                        None => p.rect[3] * scale / h,
                    };
                    p.rect = [x_rects[i].0, ry, x_rects[i].1, rh];
                }
                h
            };
            w = whole(w_new);
            h = whole(h_new);
            g.cx = units::pt_to_emu(w);
            g.cy = units::pt_to_emu(h);
            fitted = Some(Arc::new(g));
        } else if let Inline::Shape(d) = obj
            && fits(d)
            && d.parts[0].text_rot != 0.0
            && d.parts[0].rect == [0.0, 0.0, 1.0, 1.0]
        {
            // Turned text makes its box as wide as its lines need.
            let part = &d.parts[0];
            let ins = part.text_room();
            let lw = (h - ins[1] - ins[3]).max(4.0);
            eng.shaper.vertical = true;
            w = whole(layout_unpaged(eng, doc, &part.text, Story::Comment(u32::MAX), &Path::new(), lw, &mut Counter::default(), None, None, &mut Vec::new()) + ins[0] + ins[2]);
            eng.shaper.vertical = false;
            let mut g = fitted.as_deref().unwrap_or(d).clone();
            g.cx = units::pt_to_emu(w);
            fitted = Some(Arc::new(g));
        } else if let Inline::Shape(d) = obj
            && fits(d)
            && d.parts[0].text_rot == 0.0
        {
            let part = &d.parts[0];
            let ins = part.text_room();
            let iw = (w * part.rect[2] - ins[0] - ins[2]).max(4.0);
            let th = layout_unpaged(eng, doc, &part.text, Story::Comment(u32::MAX), &Path::new(), iw, &mut Counter::default(), None, None, &mut Vec::new());
            let need = th + ins[1] + ins[3];
            let shrink = (!part.no_wrap || fitted.is_some()) && part.text_rot == 0.0;
            let ph = h * part.rect[3];
            if need > ph + 0.5 || (shrink && need < ph - 0.5) {
                let mut g = fitted.as_deref().unwrap_or(d).clone();
                if part.rect[3] < 1.0 {
                    // The only shape of a group bigger than it.
                    g.parts[0].rect[3] = need / h;
                } else {
                    h = whole(need);
                }
                g.cy = units::pt_to_emu(h);
                fitted = Some(Arc::new(g));
            }
        }
        let in_cell_box = cell.filter(|_| in_cell(doc, a)).map(|(_, width)| width);
        let outside = cell.is_some() && in_cell_box.is_none() && eng.outside.is_some();
        let marks = (out.len(), excl.len(), placed.len());
        let (top, para_top) = if outside { (0.0, 0.0) } else { (top, top - before_up) };
        let (rx0, mut rx1) = if a.rel_x == AnchorRel::Paragraph {
            // The left of the character before the anchor on its line, or for VML of the one after
            // it (measured in Word).
            let floats = |i: usize| para.object_index(i).and_then(|k| para.objects.get(k)).is_some_and(|o| match o {
                Inline::Image(o) => o.anchor.is_some(),
                Inline::Shape(o) => o.anchor.is_some(),
                _ => false,
            });
            let vml = matches!(obj, Inline::Shape(d) if d.is_vml());
            let before = para.text[..off].char_indices().rev().map(|(i, _)| i).find(|&i| !floats(i)).filter(|_| !vml);
            let pl = eng.para_layout(doc, para, col.1, None, None);
            let x = if in_cell_box.is_some() { fr.ox } else { col.0 } + {
                let line = pl.line_of(off);
                let start = pl.lines.get(line).map_or(0, |l| l.bytes.start as usize);
                pl.caret_x(line, before.unwrap_or(if vml { off } else { 0 }).max(start))
            };
            (x, x)
        } else if let Some(cw) = in_cell_box {
            // Per [MS-OI29500], `layoutInCell="1"` constrains Page/Margin/Column/Paragraph
            // horizontal references to the enclosing table cell. Which box of the cell
            // depends on the reference (printed anchor-cell-0/108/288.docx,
            // anchor-cell-align-left/center/right.docx and anchor-cell-rel-*.docx, second
            // cell with 288-twip margins): page and the left margin strip count from the
            // cell's left edge, edge to edge for alignment, whatever the cell margin;
            // margin, column and character count from its text area; the right margin
            // strip starts at the text area's right edge.
            let edge = fr.ox - cell.map_or(0.0, |(inset, _)| inset);
            match a.rel_x {
                AnchorRel::Page => (edge, edge + cw),
                AnchorRel::StartMargin => (edge, edge),
                AnchorRel::EndMargin => (fr.ox + col.1, fr.ox + col.1),
                _ => (fr.ox, fr.ox + col.1),
            }
        } else if cell.is_some() && legacy_column_anchor(doc, a) {
            fr.column.unwrap_or((fr.ml, fr.w - fr.mr))
        } else {
            match a.rel_x {
                AnchorRel::Page => (0.0, fr.w),
                AnchorRel::Margin => (fr.ml, fr.w - fr.mr),
                AnchorRel::StartMargin => (0.0, fr.ml),
                AnchorRel::EndMargin => (fr.w - fr.mr, fr.w),
                _ => (col.0, col.0 + col.1),
            }
        };
        let (ry0, ry1) = if a.rel_y == AnchorRel::Line {
            let pl = eng.para_layout(doc, para, col.1, None, None);
            let at = pl.line_of(off);
            let (lo, hi) = pl.lines.get(at).map_or((top, top), |l| (top + l.top, top + l.top + l.height));
            if a.align_y.is_none() || in_cell_box.is_some() || legacy {
                (lo, lo)
            } else {
                // From Word 2013 on an object is aligned to the whole line, with the paragraph's
                // space above its first line and below its last (measured in Word).
                (if at == 0 { para_top } else { lo }, if at + 1 == pl.lines.len() { hi + pl.geom.after } else { hi })
            }
        } else if in_cell_box.is_some() {
            // Page and margin offsets start at the cell top, even on a later paragraph.
            let origin = if matches!(a.rel_y, AnchorRel::Column | AnchorRel::Paragraph) { para_top } else { fr.oy };
            (origin, origin)
        } else {
            match a.rel_y {
                AnchorRel::Page => (page_inset, fr.h - page_inset),
                AnchorRel::Margin => fr.body,
                AnchorRel::StartMargin => (0.0, fr.body.0),
                AnchorRel::EndMargin => (fr.body.1, fr.h),
                _ => (para_top, para_top),
            }
        };
        // Before Word 2013 an offset from the column counts from where the anchor paragraph's
        // line starts: right of earlier floats the text wraps around at its top (measured in Word).
        let mut rx0 = if legacy && in_cell_box.is_none() && a.align_x.is_none() && a.rel_x == AnchorRel::Column {
            let areas = if a.wrap == Wrap::None { &excl[..] } else { &excl[..earlier] };
            let line = eng.para_layout(doc, para, col.1, None, None).lines.first().map_or(0.0, |l| l.height);
            let mut left = rx0;
            loop {
                let next = areas.iter().filter(|e| !e.full && e.y0 < top + line - EPS && e.y1 > top + EPS && e.x0 < left + 18.0 && e.x1 > left).map(|e| e.x1).fold(left, f32::max);
                if next <= left + EPS {
                    break left;
                }
                if next > rx1 - 18.0 {
                    // No text fits beside them: the line starts below.
                    break rx0;
                }
                left = next;
            }
        } else {
            rx0
        };
        // Before Word 2013, `relativeFrom="column"` with left/right alignment aligns to the
        // paragraph's left/right indents (center and posOffset use the column box; measured in Word).
        if legacy && in_cell_box.is_none() && a.rel_x == AnchorRel::Column && matches!(raw_align_x, Some(PosAlign::Start | PosAlign::End)) {
            let ppr = crate::para_props(doc, para, 0.0, 0);
            rx0 += units::twips_to_pt(ppr.indent_left.unwrap_or(0));
            rx1 -= units::twips_to_pt(ppr.indent_right.unwrap_or(0));
        }
        let place = |lo: f32, hi: f32, size: f32, al: Option<PosAlign>, off: i64| match al {
            Some(PosAlign::Start) => lo,
            Some(PosAlign::Center) if matches!(obj, Inline::Shape(d) if d.is_vml()) || matches!(obj, Inline::Image(img) if img.adjust.vml) => centred(lo, hi, size),
            Some(PosAlign::Center) => lo + (hi - lo - size) / 2.0,
            Some(_) => hi - size,
            // Numeric offsets are whole twips by truncation toward zero (measured in Word).
            None => lo + ((off / 635) as f32) / 20.0,
        };
        // Word has no alignment to a paragraph, nor to anything in a cell: the object, in a cell
        // with its effects, starts at its top (measured in Word).
        let aligned_y = a.align_y.filter(|_| a.rel_y != AnchorRel::Paragraph);
        let align_y = aligned_y.filter(|_| in_cell_box.is_none());
        let off_y = if a.align_y.is_some() || a.pct_y.is_some() { 0 } else { a.y };
        // Aligned anchors position the outer box including `wp:effectExtent`; before Word 2013,
        // aligning either axis shifts both axes by `effectExtent` (measured in Word).
        let mut pad = object_room(obj, w, h);
        let (mut effects, on_side) = match (&fp, obj) {
            (Some(p), Inline::Image(img)) if !img.adjust.on_side => ([p.l, p.t, p.r, p.b], false),
            (_, Inline::Image(img)) => (img.effect_pad(), img.adjust.on_side),
            (_, Inline::Shape(s)) => (s.pad, s.on_side()),
            _ => ([0.0; 4], false),
        };
        if let Some(p) = &fp && !matches!(obj, Inline::Image(img) if img.adjust.on_side) {
            pad = [p.l, p.t, p.r, p.b];
            effects = pad;
        }
        if (a.align_x.is_some() || a.align_y.is_some() || sized.is_some())
            && let Inline::Shape(d) = obj
            && (a.wrap == Wrap::None || d.parts.first().is_some_and(|p| p.effects.text_path.is_some()))
            && let Some(spare) = drawn_room(eng, doc, d, w, h)
        {
            for i in 0..4 {
                pad[i] += spare[i] - effects[i];
            }
            effects = spare;
        }
        // An aligned or wrapped VML picture is as large as the nearest whole pixels on its far
        // sides, like a VML shape with no outline (measured in Word: 101pt centred in the margins
        // starts at 247.0pt, right-aligned ends 0.25pt short of the margin, and text beside a
        // square-wrapped one at the margin starts at 182.3pt, its 9pt distance past 173.25pt; a
        // 338.1pt watermark centred down the page starts at 251.8pt).
        if (a.align_x.is_some() || a.align_y.is_some() || a.wrap != Wrap::None)
            && matches!(obj, Inline::Image(img) if img.adjust.vml && !img.adjust.on_side)
        {
            let more = |size: f32| ((size / 0.75).round() * 0.75 - size).max(0.0);
            pad[2] = pad[2].max(more(w));
            effects[2] = effects[2].max(pad[2]);
            // Below, only alignment takes it: a wrapped picture's bottom is its own height
            // (a top-and-bottom wrapped 79.2pt picture in a .doc pushes no line down).
            if a.align_y.is_some() {
                pad[3] = pad[3].max(more(h));
                effects[3] = effects[3].max(pad[3]);
            }
        }
        // (One on its side is aligned by the box it takes then.)
        if on_side && a.align_x.is_some() {
            turned.0 = 0.0;
        }
        if on_side && aligned_y.is_some() {
            turned.1 = 0.0;
        }
        // (VML aligned to its paragraph has its effects below the top of it.)
        let inset_y = aligned_y.is_some() || (a.align_y.is_some() && matches!(obj, Inline::Shape(d) if d.is_vml()));
        // A relative size is the outer box's, so that's what is placed (measured in Word).
        let (inset_x, inset_y) = (a.align_x.is_some() || a.pct_x.is_some() || a.rel_size[0].is_some(), inset_y || a.pct_y.is_some() || a.rel_size[1].is_some());
        let eff_x = inset_x || (legacy && inset_y);
        let eff_y = inset_y || (legacy && inset_x);
        let frac = |v: i64| ((v / 100) as f64 / 1000.0) as f32;
        let pct_w = if in_cell_box.is_some() { in_cell_box.unwrap_or(col.1) } else { fr.w - fr.ml - fr.mr };
        let mut x = if let Some(pv) = a.pct_x {
            let len = if matches!(a.rel_x, AnchorRel::Paragraph | AnchorRel::Line) { pct_w } else { rx1 - rx0 };
            rx0 + len * frac(pv) + pad[0]
        } else if eff_x {
            place(rx0, rx1, w + pad[0] + pad[2], a.align_x, a.x) + if a.align_x.is_some() { pad[0] } else { effects[0] }
        } else {
            place(rx0, rx1, w, a.align_x, a.x)
        } + turned.0;
        // Before Word 2013 one aligned to the page's side that fits in the margin is there beside the
        // text (measured in Word).
        if legacy && by_side && in_cell_box.is_none() {
            let spare = if on_side { (w - h) / 2.0 } else { 0.0 };
            x = if a.align_x == Some(PosAlign::Start) { x.max(fr.ml - w + spare) } else { x.min(fr.w - fr.mr - spare) };
        }
        if let Some((inset, width)) = cell
            && a.wrap != Wrap::None
            && in_cell(doc, a)
        {
            // A wrapped float and its effects stop at either cell edge. An unwrapped one can
            // extend into the next cell.
            let left = fr.ox - inset + pad[0];
            x = x.clamp(left, left + (width - w - pad[0] - pad[2]).max(0.0));
        }
        let mut y = if let Some(pv) = a.pct_y {
            let len = if matches!(a.rel_y, AnchorRel::Paragraph | AnchorRel::Line) {
                if let Some((_, cw)) = cell { cw } else { fr.h - fr.mt - fr.mb }
            } else {
                ry1 - ry0
            };
            ry0 + len * frac(pv) + pad[1]
        } else if eff_y {
            place(ry0, ry1, h + pad[1] + pad[3], align_y, off_y) + if aligned_y.is_some() { pad[1] } else { effects[1] }
        } else {
            place(ry0, ry1, h, align_y, off_y)
        } + turned.1;
        if in_cell_box.is_some() && a.wrap != Wrap::None {
            // Nor does it rise above the text of its cell (measured in Word).
            y = y.max(fr.oy + pad[1]);
        }
        if in_cell_box.is_none() && a.wrap != Wrap::None && fr.h < 100_000.0 {
            // Offset from the column or paragraph, a wrapped object and its effects stay on the
            // page; from Word 2013 on, only offset from a body paragraph or line, and then in the
            // text area, unless taller than it (measured in Word).
            let within = |v: f32, lo: f32, hi: f32| if hi >= lo { v.clamp(lo, hi) } else { v };
            if legacy && a.align_x.is_none() && matches!(a.rel_x, AnchorRel::Column | AnchorRel::Paragraph) {
                x = x.min(fr.w - w - pad[2]).max(pad[0]);
            }
            let (top, bottom) = if legacy { (0.0, fr.h) } else { fr.body };
            let offset = a.align_y.is_none() && (a.rel_y == AnchorRel::Paragraph || (!legacy && a.rel_y == AnchorRel::Line));
            // (Those placed with their row are kept on it once that's known.)
            if offset && !outside && (legacy || matches!(story, Story::Body)) {
                y = within(y, top + pad[1], bottom - h - pad[3]);
            }
        }
        // Before Word 2013 a wrapped object is at a whole twip down the page (measured in Word).
        if legacy && a.wrap != Wrap::None {
            y = ((y * 20.0 + 0.5).floor()) / 20.0;
        }
        // An object that may not overlap (`allowOverlap="0"`), or one meeting it, moves beside the
        // earlier one or below it. Text wraps around both or neither. Before Word 2013 their boxes are
        // a twip smaller for this (measured in Word).
        let wrapped = a.wrap != Wrap::None;
        let by_para = a.rel_y == AnchorRel::Paragraph && in_cell_box.is_none();
        let less = if legacy { 0.05 } else { 0.0 };
        for _ in 0..16 {
            let (x0, y0, w, h) = (x - pad[0], y - pad[1], w + pad[0] + pad[2] - less, h + pad[1] + pad[3] - less);
            let hit = placed.iter().find(|pf| {
                !(a.allow_overlap && pf.allow_overlap) && pf.wrapped == wrapped && x0 < pf.x1 - EPS && x0 + w > pf.x0 + EPS && y0 < pf.y1 - EPS && y0 + h > pf.y0 + EPS
            });
            let Some(pf) = hit else { break };
            let beside = |edge: f32| pf.x1 + w <= edge + EPS;
            let edge = if in_cell_box.is_some() {
                rx1
            } else if !legacy {
                fr.w + pad[2]
            } else if by_para {
                col.0 + col.1
            } else {
                fr.w
            };
            let (x1, y1) = if beside(edge) {
                (pf.x1, y0)
            } else if in_cell_box.is_some() {
                (x0, pf.y1)
            } else if !legacy {
                if pf.x0 >= w {
                    (pf.x0 - w, y0)
                } else if by_para && pf.y1 + h > fr.body.1 {
                    break;
                } else {
                    (x0, pf.y1)
                }
            } else {
                // Its own height further down it would still meet the other and leave the text area.
                let down = y0 + h;
                let past = by_para && ((down < pf.y1 && down + h > fr.body.1) || pf.y1 + h > fr.h);
                if past && beside(fr.w) { (pf.x1, down.min(fr.h - h)) } else { (x0, pf.y1) }
            };
            (x, y) = (x1 + pad[0], y1 + pad[1]);
        }
        placed.push(PlacedFloat { x0: x - pad[0], y0: y - pad[1], x1: x + w + pad[2] - less, y1: y + h + pad[3] - less, allow_overlap: a.allow_overlap, wrapped });
        let src = Pos { story, path: path.clone(), offset: off as u32 };
        let layer = (a.in_front(doc.settings.compat_mode.into()), a.height);
        match obj {
            Inline::Image(img) => {
                let (iw, ih) = fp.map_or((w, h), |p| (p.rw, p.rh));
                out.push(Item::Image { x: x - fr.ox, y: y - fr.oy, w: iw, h: ih, media: img.media.clone(), crop: img.crop, adjust: img.adjust, src: Some(src), front: layer.0, height: layer.1 });
                out.extend(missing_picture(eng, doc, img, x - fr.ox, y - fr.oy, layer));
            }
            Inline::Shape(d) => {
                let [dx, dy] = if on_side && fitted.is_none() && a.rel_size == [None; 2] && !d.is_vml() { side_shift(d, a) } else { [0.0; 2] };
                out.push(drawing_item(eng, doc, fitted.as_ref().unwrap_or(d), x + dx - fr.ox, y + dy - fr.oy, Some(src), layer))
            }
            _ => {}
        }
        if a.wrap != Wrap::None {
            let d = a.dist.map(units::emu_to_pt);
            // Text keeps clear of the object's effects too (`wp:effectExtent`, measured in Word).
            let d = [d[0] + pad[1], d[1] + pad[3], d[2] + pad[0], d[3] + pad[2]];
            if matches!(a.wrap, Wrap::Tight | Wrap::Through)
                && let Some(pts) = a.wrap_polygon.as_deref()
                && pts.len() >= 3
            {
                // (A wrap polygon already takes in the effects.) It's turned and mirrored with the
                // object (measured in Word).
                let turn = match obj {
                    Inline::Image(Image { adjust: t, .. }) => (t.rot, t.flip_h, t.flip_v),
                    Inline::Shape(s) if s.parts.len() == 1 => (s.parts[0].rot, s.parts[0].flip_h, s.parts[0].flip_v),
                    _ => (0.0, false, false),
                };
                // Before Word 2013 the distances above and below don't count (measured in Word).
                let mut d = a.dist.map(units::emu_to_pt);
                if legacy {
                    (d[0], d[1]) = (0.0, 0.0);
                }
                let from = excl.len();
                // It goes by whole twips (measured in Word).
                polygon_excls(x, y, w, h, turn, d, pts, a.wrap == Wrap::Through, a.wrap_side, excl);
                // Before Word 2013 nothing makes room for one all of whose polygon is in the page's side
                // margins, however far it keeps text away (measured in Word).
                let (x0, x1) = excl[from..].iter().fold((f32::MAX, f32::MIN), |(a, b), e| (a.min(e.x0 + d[2]), b.max(e.x1 - d[3])));
                if legacy && in_cell_box.is_none() && (x1 < fr.ml - EPS || x0 > fr.w - fr.mr - EPS) {
                    excl.truncate(from);
                }
                // Before Word 2013 rows go below the object's effects too, where they're below its
                // wrap polygon (measured in Word).
                let last = excl[from..].iter().map(|e| e.y1).fold(f32::MIN, f32::max);
                for e in excl[from..].iter_mut().filter(|e| legacy && e.y1 >= last - EPS) {
                    e.out = (y + h + pad[3] - e.y1).max(0.0);
                }
            } else {
                // It goes by whole twips, and text beside it goes on half a twip above its bottom
                // (measured in Word). Not above that of a VML or DOC text box: one on a line's top still
                // has the line beside it (`tdf173671`).
                let [wide, high] = [w, h].map(|v| units::twips_to_pt((v * 20.0 + 0.01).floor() as i32));
                let vml = match obj {
                    Inline::Image(i) => i.adjust.vml,
                    Inline::Shape(d) => d.is_vml() || d.parts.iter().any(|p| !p.text.is_empty() && p.effects.text_box.is_none()),
                    _ => false,
                };
                let high = if vml { h } else if a.wrap == Wrap::TopBottom { high } else { high - 0.025 };
                excl.push(Excl { x0: x - d[2], y0: y - d[0], x1: x + wide + d[3], y1: y + high + d[1], full: a.wrap == Wrap::TopBottom, side: a.wrap_side, poly: false, out: 0.0, drawn: true, frame: false });
            }
        }
        if outside && let Some(list) = &mut eng.outside {
            placed.truncate(marks.2);
            list.push(Outside {
                items: out.drain(marks.0..).map(|it| offset(&it, fr.ox, fr.oy)).collect(),
                excl: excl.drain(marks.1..).collect(),
                by_row: !matches!(a.rel_y, AnchorRel::Page | AnchorRel::Margin | AnchorRel::StartMargin | AnchorRel::EndMargin),
                by_column: a.rel_x == AnchorRel::Column,
                room: (matches!(a.wrap, Wrap::Tight | Wrap::Through) && a.wrap_polygon.is_some()).then(|| {
                    let [left, right] = [a.dist[2], a.dist[3]].map(units::emu_to_pt);
                    Excl { x0: x - pad[0] - left, y0: y, x1: x + w + pad[2] + right, y1: y + h + pad[3], full: false, side: a.wrap_side, poly: true, out: 0.0, drawn: false, frame: false }
                }),
                stays: (a.wrap != Wrap::None && a.align_y.is_none() && a.rel_y == AnchorRel::Paragraph).then_some([y - pad[1], y + h + pad[3]]),
                opens: path.ends_with(&[0, 0]),
                crowds: false,
                behind: a.behind,
            });
        }
    }
}

/// Converts a `wp:wrapPolygon` (in Word's 0..=21600 coordinate space) into horizontal exclusion
/// bands. For `Tight` (`through == false`), each strip spans `[min_x, max_x]` of the contour; for
/// `Through` (`through == true`), each filled even-odd segment becomes its own exclusion band so
/// text can flow into concave pockets. The distances above and below move each strip's reach up and
/// down (measured in Word). `turn` is how the object is turned (degrees) and mirrored.
#[allow(clippy::too_many_arguments)]
fn polygon_excls(x: f32, y: f32, w: f32, h: f32, (rot, flip_h, flip_v): (f32, bool, bool), d: [f32; 4], pts: &[(i32, i32)], through: bool, side: WrapSide, excl: &mut Vec<Excl>) {
    let (sin, cos) = rot.to_radians().sin_cos();
    let place = |&(px, py): &(i32, i32)| {
        let (dx, dy) = ((px as f32 / 21_600.0 - 0.5) * w, (py as f32 / 21_600.0 - 0.5) * h);
        let (dx, dy) = (if flip_h { -dx } else { dx }, if flip_v { -dy } else { dy });
        (x + w / 2.0 + dx * cos - dy * sin, y + h / 2.0 + dx * sin + dy * cos)
    };
    let poly: Vec<(f32, f32)> = pts.iter().map(place).collect();
    let py_min = poly.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    let py_max = poly.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    if py_max <= py_min + 0.1 {
        excl.push(Excl { x0: x - d[2], y0: y - d[0], x1: x + w + d[3], y1: y + h + d[1], full: false, side, poly: true, out: 0.0, drawn: true, frame: false });
        return;
    }
    let scanline = |sy: f32| -> Vec<(f32, f32)> {
        let mut xs = Vec::new();
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            if (a.1 <= sy && b.1 > sy) || (b.1 <= sy && a.1 > sy) {
                let t = (sy - a.1) / (b.1 - a.1);
                xs.push(a.0 + t * (b.0 - a.0));
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        xs.chunks_exact(2).map(|c| (c[0], c[1])).collect()
    };
    let span = py_max - py_min;
    let steps = ((span * 2.0).ceil() as usize).clamp(1, 512);
    let step = span / steps as f32;
    let start_len = excl.len();
    for k in 0..steps {
        let s0 = py_min + k as f32 * step;
        let s1 = if k + 1 == steps { py_max } else { py_min + (k + 1) as f32 * step };
        let (y0, y1) = (s0 - d[0], s1 + d[1]);
        let samples = [s0 + 0.01 * (s1 - s0), 0.5 * (s0 + s1), s1 - 0.01 * (s1 - s0)];
        if !through {
            let mut lo = f32::MAX;
            let mut hi = f32::MIN;
            for sy in samples {
                for (a, b) in scanline(sy) {
                    lo = lo.min(a);
                    hi = hi.max(b);
                }
            }
            for &(vx, vy) in &poly {
                if vy >= s0 - 0.01 && vy <= s1 + 0.01 {
                    lo = lo.min(vx);
                    hi = hi.max(vx);
                }
            }
            if lo < hi {
                let (x0, x1) = (lo - d[2], hi + d[3]);
                if excl.len() > start_len
                    && let Some(prev) = excl.last_mut()
                    && (prev.x0 - x0).abs() < 0.5
                    && (prev.x1 - x1).abs() < 0.5
                    && (prev.y1 - d[1] - s0).abs() < EPS
                {
                    prev.y1 = y1;
                } else {
                    excl.push(Excl { x0, y0, x1, y1, full: false, side, poly: true, out: 0.0, drawn: true, frame: false });
                }
            }
        } else {
            let mut segs: Vec<(f32, f32)> = Vec::new();
            for sy in samples {
                for (a, b) in scanline(sy) {
                    segs.push((a - d[2], b + d[3]));
                }
            }
            if segs.is_empty() {
                continue;
            }
            segs.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut merged: Vec<(f32, f32)> = Vec::new();
            for (a, b) in segs {
                if let Some(last) = merged.last_mut()
                    && a <= last.1 + EPS
                {
                    last.1 = last.1.max(b);
                } else {
                    merged.push((a, b));
                }
            }
            for (x0, x1) in merged {
                let above = excl[start_len..].iter_mut().rev().find(|e| (e.x0 - x0).abs() < 0.5 && (e.x1 - x1).abs() < 0.5 && (e.y1 - d[1] - s0).abs() < EPS);
                match above {
                    Some(e) => e.y1 = y1,
                    None => excl.push(Excl { x0, y0, x1, y1, full: false, side, poly: true, out: 0.0, drawn: true, frame: false }),
                }
            }
        }
    }
    if excl.len() == start_len {
        excl.push(Excl { x0: x - d[2], y0: y - d[0], x1: x + w + d[3], y1: y + h + d[1], full: false, side, poly: true, out: 0.0, drawn: true, frame: false });
    }
}

/// The layer of objects in lines of text: under all that float in front of it.
const INLINE: (bool, u32) = (true, 0);

/// What Word prints for a picture it can't load: a hairline frame, a small icon and a message
/// saying why, drawn at 600 dpi whatever the picture's size (measured in Word). `None` when the
/// picture has its data.
fn missing_picture(eng: &mut Engine, doc: &Document, img: &Image, x: f32, y: f32, layer: (bool, u32)) -> Option<Item> {
    const PX: f32 = 72.0 / 600.0;
    let source = img.source_xml.as_deref().filter(|_| img.media.is_empty())?;
    let message = if source.contains("r:link=") {
        "The linked image cannot be displayed.  The file may have been moved, renamed, or deleted. Verify that the link points to the correct file and location."
    } else {
        "The picture can't be displayed."
    };
    let (w, h) = (units::emu_to_pt(img.cx), units::emu_to_pt(img.cy));
    let line = |x: f32, y: f32, w: f32, h: f32| Item::Line { x, y, w, h, color: Rgb::BLACK, style: crate::print::Rule::Plain(BorderStyle::Single), grid: false };
    let mut items = vec![line(x, y, w, PX), line(x, y + h - PX, w, PX), line(x, y, PX, h), line(x + w - PX, y, PX, h)];
    // The icon's top-left corner: 4 by 5 cells of a page with a red cross.
    let (ix, iy, cw, ch) = (x + 7.0 * PX, y + 7.0 * PX, 3.5 * PX, 3.2 * PX);
    for (cx, cy, nx, ny, color) in [(0.0, 0.0, 4.0, 1.0, 0x808080), (0.0, 1.0, 1.0, 4.0, 0x808080), (2.0, 2.0, 1.0, 1.0, 0xFF0000), (1.0, 3.0, 1.0, 1.0, 0xFFCCCC)] {
        items.push(Item::Rect { x: ix + cx * cw, y: iy + cy * ch, w: nx * cw, h: ny * ch, color: Rgb(color), cell: None, grid: false });
    }
    let props = CharProps { fonts: Fonts::all("Tahoma"), ..Default::default() };
    let mut style = eng.shaper.draw_style(doc, None, &props).0;
    style.size = 10.0 * PX;
    // Lines wrap in the room right of the icon and stop at the frame's bottom.
    let (tx, room) = (x + 27.0 * PX, w - 34.0 * PX);
    let mut baseline = y + 17.0 * PX;
    let mut rest = message;
    while !rest.is_empty() && baseline < y + h {
        let mut end = rest.find(' ').unwrap_or(rest.len());
        for (i, _) in rest.match_indices(' ').chain([(rest.len(), "")]) {
            if eng.shaper.measure(rest[..i].trim_end(), &style) <= room {
                end = end.max(i);
            }
        }
        items.push(Item::Label { x: tx, baseline, text: rest[..end].trim_end().into(), style: style.clone() });
        rest = rest[end..].trim_start();
        baseline += 12.07 * PX;
    }
    let drawing = Drawing { cx: img.cx, cy: img.cy, anchor: None, parts: Vec::new(), chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    let text = vec![ShapeText { items, cx: x + w / 2.0, cy: y + h / 2.0, rot: img.adjust.rot, scale: [1.0, 1.0], clip: false, bottom: None, backdrop: None, sides: None }];
    Some(Item::Shape { x, y, w, h, drawing: Arc::new(drawing), text, src: None, front: layer.0, height: layer.1 })
}

/// A locked canvas: Word draws it at its own size and stretches the picture, bounded by what's
/// painted, over the drawing's box, with its text, outlines and effects (measured in Word).
fn canvas_item(eng: &mut Engine, doc: &Document, d: &Drawing, size: [f32; 2], (x, y): (f32, f32), src: Option<Pos>, layer: (bool, u32)) -> Item {
    let (w, h) = d.size();
    let mut own = d.clone();
    (own.cx, own.cy) = (units::pt_to_emu(size[0]), units::pt_to_emu(size[1]));
    own.parts[0].effects.canvas = None;
    // (Its text doesn't keep clear of the outlines.)
    for p in own.parts.iter_mut().filter(|p| p.line.is_some()) {
        p.insets = p.insets.map(|i| i - p.line_w / 2.0);
    }
    // Text too tall for its box sticks out as it's aligned: at both ends when centred.
    for p in own.parts.iter_mut().filter(|p| p.warp.is_none() && !p.fit_text && p.v_align != VAlign::Top) {
        p.insets[1] -= 5000.0;
        p.insets[3] -= if p.v_align == VAlign::Center { 5000.0 } else { 0.0 };
    }
    let Item::Shape { drawing, mut text, .. } = drawing_item(eng, doc, &Arc::new(own), 0.0, 0.0, None, layer) else { unreachable!() };
    let mut own = (*drawing).clone();
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let mut cover = |[l, t, r, u]: [f32; 4], rot: f32, (cx, cy): (f32, f32)| {
        let (sin, cos) = rot.to_radians().sin_cos();
        for (px, py) in [(l, t), (r, t), (r, u), (l, u)] {
            let (dx, dy) = (px - cx, py - cy);
            let (px, py) = (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos);
            b = [b[0].min(px), b[1].min(py), b[2].max(px), b[3].max(py)];
        }
    };
    for p in &own.parts {
        let [l, t, pw, ph] = [p.rect[0] * size[0], p.rect[1] * size[1], p.rect[2] * size[0], p.rect[3] * size[1]];
        let edge = if p.line.is_some() { p.line_w / 2.0 } else { 0.0 };
        let c = (l + pw / 2.0, t + ph / 2.0);
        cover([l - edge, t - edge, l + pw + edge, t + ph + edge], p.rot, c);
        if let Some(s) = p.effects.shadow.filter(|_| p.fill.is_some() || p.image.is_some()) {
            let (sl, st, sw, sh) = s.rect(l, t, pw, ph);
            cover([sl - edge, st - edge, sl + sw + edge, st + sh + edge], p.rot, c);
        }
    }
    for t in &text {
        for it in &t.items {
            let Item::Para(p) = it else { continue };
            for l in p.layout.lines.iter().filter(|l| l.right > l.left) {
                // Text is taken to reach half a line further, a quarter at the top.
                let (top, half) = (p.oy + l.top, l.height / 2.0);
                let at = |v: f32, c: f32, k: f32| c + (v - c) * k;
                let ([sx, sy], (cx, cy)) = (t.scale, (t.cx, t.cy));
                cover([at(p.x + l.left - half, cx, sx), at(top - half / 2.0, cy, sy), at(p.x + l.right + half, cx, sx), at(top + l.height + half, cy, sy)], t.rot, (cx, cy));
            }
        }
    }
    let (kx, ky) = (w / (b[2] - b[0]).max(0.1), h / (b[3] - b[1]).max(0.1));
    let k = (kx * ky).sqrt();
    for p in &mut own.parts {
        p.rect = [(p.rect[0] * size[0] - b[0]) * kx / w, (p.rect[1] * size[1] - b[1]) * ky / h, p.rect[2] * size[0] * kx / w, p.rect[3] * size[1] * ky / h];
        p.line_w *= k;
        if let Some(s) = &mut p.effects.shadow {
            (s.dx, s.dy, s.blur) = (s.dx * kx, s.dy * ky, s.blur * k);
        }
        if let Some((r, _)) = &mut p.effects.glow {
            *r *= k;
        }
    }
    for t in &mut text {
        let c = (x + (t.cx - b[0]) * kx, y + (t.cy - b[1]) * ky);
        t.items = t.items.iter().map(|it| offset(it, c.0 - t.cx, c.1 - t.cy)).collect();
        (t.cx, t.cy) = c;
        // (Turned text is stretched along itself.)
        let across = (t.rot.to_radians().sin().abs() > 0.7) as usize;
        t.scale = [t.scale[0] * [kx, ky][across], t.scale[1] * [ky, kx][across]];
        (t.bottom, t.sides) = (None, None);
    }
    (own.cx, own.cy) = (d.cx, d.cy);
    Item::Shape { x, y, w, h, drawing: Arc::new(own), text, src, front: layer.0, height: layer.1 }
}

/// How far a shape on its side is drawn from where its upright box would put it, by its offsets.
/// Word cuts the place of the box it takes on its side to whole twips, not that of the upright one
/// (measured in modes 15, 14 and 11; in 12 none counts as on its side).
fn side_shift(d: &Drawing, a: &Anchor) -> [f32; 2] {
    let (spare, cut) = (d.cx - d.cy, d.cx / 635 - d.cy / 635);
    let shift = |offset: units::Emu, sign: i64| ((2 * offset + sign * spare) / 1270 - offset / 635) as f32 / 20.0 - (sign * cut) as f32 / 40.0;
    let by_offset = |aligned: bool, v: f32| if aligned { 0.0 } else { v };
    [by_offset(a.align_x.is_some() || a.pct_x.is_some(), shift(a.x, 1)), by_offset(a.align_y.is_some() || a.pct_y.is_some(), shift(a.y, -1))]
}

/// A drawing at `(x, y)` with each part's text laid out inside it.
pub(crate) fn drawing_item(eng: &mut Engine, doc: &Document, d: &Arc<Drawing>, x: f32, y: f32, src: Option<Pos>, layer: (bool, u32)) -> Item {
    if let Some(size) = d.parts.first().and_then(|p| p.effects.canvas) {
        return canvas_item(eng, doc, d, size, (x, y), src, layer);
    }
    let (w, h) = d.size();
    let mut text = Vec::new();
    let mut outlined: Option<Drawing> = None;
    let mut bent = Vec::new();
    let ink = eng.shaper.ink;
    for (i, part) in d.parts.iter().enumerate() {
        // Without a fill of its own, text doesn't look at what's behind the box (measured in Word).
        let fill = part.fill.filter(|f| f & 0xFF >= 0x80).map(|f| Rgb(f >> 8));
        eng.shaper.ink = part.effects.ink.or(fill.map(crate::shape::ink_on)).unwrap_or(Rgb::BLACK);
        if let Some(path) = &part.effects.text_path
            && let Some(geom) = eng.shaper.text_path_outlines(doc, part, path, part.rect[2] * w, part.rect[3] * h)
        {
            outlined.get_or_insert_with(|| (**d).clone()).parts[i].geom = geom;
            continue;
        }
        let share = crate::linked::share(eng, doc, part);
        let blocks = share.as_ref().map_or(&part.text, |s| &s.blocks);
        // (Word prints the empty picture behind a group's text box even if the box its text comes from
        // holds all of it.)
        if blocks.is_empty() && !part.effects.text_box.is_some_and(|b| b.grouped) {
            continue;
        }
        let [rx, ry, rw, rh] = part.rect;
        let (mut px, mut py, mut pw, mut ph) = (x + rx * w, y + ry * h, rw * w, rh * h);
        if let Some([l, t, r, b]) = crate::geom::text_rect(part, d.is_vml(), pw, ph) {
            // It's mirrored with the shape (measured in Word).
            let mirrors = part.effects.upright == Upright::No || part.fit_text;
            px += if mirrors && part.flip_h { 1.0 - r } else { l } * pw;
            py += if mirrors && part.flip_v { 1.0 - b } else { t } * ph;
            pw *= r - l;
            ph *= b - t;
        }
        let mut ins = part.text_room();
        // Text is upside down in a shape mirrored top to bottom, unless it stays upright (measured
        // in Word).
        let mut text_turn = part.rot + if part.flip_v { 180.0 } else { 0.0 };
        let quarters = ((part.rot.rem_euclid(360.0) + 45.0) / 90.0) as usize % 4;
        if part.effects.upright == Upright::InsideInsets && !part.fit_text {
            text_turn = 0.0;
            if quarters % 2 == 1 {
                let (iw, ih) = (pw - ins[0] - ins[2], ph - ins[1] - ins[3]);
                (px, py) = (px + ins[0] + (iw - ih) / 2.0, py + ins[1] + (ih - iw) / 2.0);
                (pw, ph, ins) = (ih, iw, [0.0; 4]);
            }
        } else if part.effects.upright == Upright::WithInsets && !part.fit_text {
            let (bx, by, bw, bh) = (x + rx * w, y + ry * h, rw * w, rh * h);
            ins = [ins[0] + px - bx, ins[1] + py - by, ins[2] + bx + bw - px - pw, ins[3] + by + bh - py - ph];
            if part.flip_h {
                ins.swap(0, 2);
            }
            if part.flip_v {
                ins.swap(1, 3);
            }
            ins.rotate_right(quarters);
            (pw, ph) = if quarters % 2 == 1 { (bh, bw) } else { (bw, bh) };
            (px, py) = (bx + (bw - pw) / 2.0, by + (bh - ph) / 2.0);
            text_turn = 0.0;
        }
        let iw = (pw - ins[0] - ins[2]).max(4.0);
        let avail = ph - ins[1] - ins[3];
        let mut tmp = Vec::new();
        if part.follows_path() {
            text.extend(curved_text(eng, doc, part, (px + ins[0], py + ins[1], iw, avail)));
            continue;
        }
        if let Some(warp) = &part.warp {
            let (bx, by) = (x + rx * w, y + ry * h);
            let inner = [px + ins[0] - bx, py + ins[1] - by, iw, avail.max(1.0)];
            if let Some((parts, places)) = crate::warp::warped(eng, doc, part, warp, (rw * w, rh * h), inner) {
                bent.push((i, parts));
                text.extend(places.into_iter().map(|t| ShapeText { cx: bx + t.cx, cy: by + t.cy, ..t }));
                continue;
            }
        }
        // It turns about the shape's centre, not its own (measured in Word).
        let mid = |x: f32, y: f32, w: f32, h: f32| [x + w / 2.0, y + h / 2.0];
        let ([sx, sy], [tx, ty]) = (mid(x + rx * w, y + ry * h, rw * w, rh * h), mid(px, py, pw, ph));
        let [cx, cy] = if text_turn == 0.0 { [tx, ty] } else {
            let (sin, cos) = text_turn.to_radians().sin_cos();
            [sx + (tx - sx) * cos - (ty - sy) * sin, sy + (tx - sx) * sin + (ty - sy) * cos]
        };
        (px, py) = (px + cx - tx, py + cy - ty);
        if part.fit_text {
            // Laid out on one line at about the shape's size (so it's drawn sharp), centred on
            // the shape, and stretched to fill it.
            let mut probe = Vec::new();
            let base = layout_unpaged(eng, doc, &part.text, Story::Comment(u32::MAX), &Path::new(), 20_000.0, &mut Counter::default(), None, None, &mut probe);
            let lines: usize = probe.iter().map(|it| if let Item::Para(pp) = it { pp.layout.lines.len() } else { 0 }).sum();
            // One line (WordArt's plain fit): the font's em box is the shape's height, its baseline
            // half that height below centre less the font's descent, and the advance width is
            // stretched to the shape's width. Several lines fill the shape's height with their
            // line boxes.
            let em = probe.iter().find_map(|it| match it {
                Item::Para(pp) => pp.layout.shaped.clusters.first().and_then(|c| pp.layout.shaped.styles.get(c.style as usize)).map(|s| s.size),
                _ => None,
            });
            let k = if lines == 1 {
                em.filter(|em| *em > 0.0).map_or(1.0, |em| (avail / em).clamp(0.05, 50.0))
            } else if base > 0.0 {
                (avail / base).clamp(0.05, 50.0)
            } else {
                1.0
            };
            let blocks = scaled_text(&part.text, k);
            let th = layout_unpaged(eng, doc, &blocks, Story::Comment(u32::MAX), &Path::new(), 20_000.0, &mut Counter::default(), None, None, &mut tmp);
            let tw = tmp.iter().filter_map(|it| if let Item::Para(pp) = it { pp.layout.lines.iter().map(|l| l.right - l.left).fold(None, |a: Option<f32>, b| Some(a.map_or(b, |a| a.max(b)))) } else { None }).fold(0.0f32, f32::max);
            if tw > 0.0 && th > 0.0 {
                // Lines laid out 20000pt wide sit wherever their alignment put them; pull each to the left.
                let dy = if lines == 1 {
                    tmp.iter()
                        .find_map(|it| match it {
                            Item::Para(pp) => pp.layout.lines.first().map(|l| cy + avail / 2.0 - l.descent - (pp.oy + l.top + l.baseline)),
                            _ => None,
                        })
                        .unwrap_or(cy - th / 2.0)
                } else {
                    cy - th / 2.0
                };
                let items: Vec<Item> = tmp
                    .iter()
                    .map(|it| match it {
                        Item::Para(pp) => {
                            let left = pp.layout.lines.iter().filter(|l| l.right > l.left).map(|l| l.left).fold(f32::MAX, f32::min);
                            let left = if left == f32::MAX { 0.0 } else { left.min(20_000.0) };
                            offset(it, cx - tw / 2.0 - left, dy)
                        }
                        _ => offset(it, cx - tw / 2.0, dy),
                    })
                    .collect();
                let vert = if lines == 1 { 1.0 } else { avail.max(1.0) / th };
                let scale = [iw.max(1.0) / tw, vert];
                text.push(ShapeText { items, cx, cy, rot: part.rot, scale, clip: false, bottom: None, backdrop: None, sides: None });
            }
            continue;
        }
        // Vertical text is laid out across the shape's height and turned into place.
        let turned = crate::linked::turned(part);
        let (iw, avail) = if turned { ((ph - ins[1] - ins[3]).max(4.0), pw - ins[0] - ins[2]) } else { (iw, avail) };
        // Unwrapped lines are as long as they need; their alignment places them against the box.
        let mut counter = share.as_ref().map(|s| s.counter.clone()).unwrap_or_default();
        let (lw, shift) = if part.no_wrap {
            let w2 = crate::linked::unwrapped_width(eng, doc, blocks, iw, &counter);
            let align = blocks.iter().find_map(|b| b.as_para()).map(|p| doc.styles.resolve_para(&p.props, &doc.numbering).align.unwrap_or(Align::Left)).unwrap_or(Align::Left);
            let f = match align {
                Align::Center => 0.5,
                Align::Right => 1.0,
                _ => 0.0,
            };
            (w2, (w2 - iw) * f)
        } else {
            (iw, 0.0)
        };
        let before = (eng.shaper.vertical, eng.shaper.upright);
        (eng.shaper.vertical, eng.shaper.upright) = (turned, turned && part.effects.east_upright);
        // The last paragraph's borders and shading reach the far side (measured in Word).
        let filled = Frame { text_frame: Some(avail), ..Frame::of_box(lw) };
        let filled = Some(&filled).filter(|_| turned && part.v_align == VAlign::Top);
        eng.shade_from_text = turned && (part.text_rot - 270.0).abs() < 0.5;
        let th = layout_unpaged(eng, doc, blocks, Story::Comment(u32::MAX), &Path::new(), lw, &mut counter, None, filled, &mut tmp);
        eng.shade_from_text = false;
        (eng.shaper.vertical, eng.shaper.upright) = before;
        let more = share.as_ref().is_some_and(|s| s.more);
        let th = more.then(|| crate::linked::cut(doc, blocks, &mut tmp, avail)).flatten().map_or(th, |c| c.y);
        let mut dy = match part.v_align {
            VAlign::Top => 0.0,
            VAlign::Center => ((avail - th) / 2.0).max(0.0),
            VAlign::Bottom => (avail - th).max(0.0),
        };
        if part.effects.lines_rightwards {
            tmp = stacked_upwards(&tmp, th);
            dy = avail - th - dy;
        }
        let top = py;
        // (Not the labels of charts and diagrams.)
        let boxed = part.effects.text_box.is_some() || part.effects.upright == Upright::WithInsets;
        if boxed && text_turn == 0.0 && !turned {
            // The box's top goes to the nearest whole twip. The room its text leaves is space after
            // the last line, wherever the text is. Before Word 2013 the text takes a twip more, less
            // half a step of the heights, which are rounded to 1/4096 pt (word-images.md 3.7).
            let more = if legacy(doc) { 0.05 - 1.0 / 8192.0 } else { 0.0 };
            py = (py * 20.0 + 0.505).floor() / 20.0;
            let free = (avail - th - more).max(0.0);
            dy = match part.v_align {
                VAlign::Top => 0.0,
                VAlign::Center => free / 2.0,
                VAlign::Bottom => free,
            };
            if let (Some(Item::Para(last)), Some(Block::Para(_))) = (tmp.last_mut(), blocks.last()) {
                last.after += free;
            }
        }
        // Turned text's lines run from the box's top or bottom inset, stacked from the right or left
        // one (measured in Word).
        let down = (part.text_rot - 90.0).abs() < 0.5;
        let (ox, oy) = match turned {
            true if down => (cx - ph / 2.0 + ins[1], cy - pw / 2.0 + ins[2]),
            true => (cx - ph / 2.0 + ins[3], cy - pw / 2.0 + ins[0]),
            false => (px + ins[0], py + ins[1]),
        };
        let items = tmp.iter().map(|it| offset(it, ox - shift, oy + dy)).collect();
        let rot = text_turn + if turned { part.text_rot } else { 0.0 };
        // A turned shape without any room between its insets shows no text (measured in Word).
        if text_turn != 0.0 && !turned && avail <= 0.0 && !part.effects.auto_fit_height {
            continue;
        }
        // Text past the bottom inset, or the side one the lines of turned text end at, is cut off
        // there (measured in Word).
        let past = text_turn == 0.0 && th > avail + 0.5 && !part.effects.auto_fit_height;
        let bottom = (past && !turned).then_some(oy + avail);
        let sides = if past && turned {
            Some(if down && !part.effects.lines_rightwards { [px + ins[0], px + pw + 2000.0] } else { [px - 2000.0, px + pw - ins[2]] })
        } else if rot == 0.0 && !turned && blocks.iter().any(|b| {
            matches!(b, Block::Table(t) if t.props.width.kind == WidthType::Dxa && units::twips_to_pt(t.props.width.w) > pw)
        }) {
            // Word clips a wide table at the outer box even with text insets. Before
            // mode 15 it allows one extra pixel on each side (measured in Word).
            let extra = if legacy(doc) { 0.75 } else { 0.0 };
            Some([px - extra, px + pw + extra])
        } else if rot == 0.0 && !part.no_wrap && !d.is_vml() && tmp.iter().any(|it| {
            let Item::Para(p) = it else { return false };
            p.layout.objs.iter().any(|o| {
                matches!(p.layout.shaped.objects.get(o.index as usize), Some(crate::ObjBox::Image { w, floating: false, .. })
                    if p.x + o.x < 0.0 || p.x + o.x + w > iw)
            })
        }) {
            // Word clips oversized inline pictures at DrawingML box insets. In legacy VML
            // groups the picture can extend past the outline.
            Some([ox, ox + iw])
        } else {
            None
        };
        // The insets at the sides don't count, only the outline (measured in Word).
        let backdrop = part.effects.text_box.filter(|b| b.grouped && rot == 0.0).map(|b| {
            let half = if part.line.is_some() { part.line_w } else { b.hidden_line } / 2.0;
            [px + half, top + part.insets[1] + half, px + pw - half, top + ph - part.insets[3] - half]
        });
        text.push(ShapeText { items, cx, cy, rot, scale: [1.0, 1.0], clip: false, bottom, backdrop, sides });
    }
    eng.shaper.ink = ink;
    // Bent text goes right over its shape.
    for (i, parts) in bent.into_iter().rev() {
        outlined.get_or_insert_with(|| (**d).clone()).parts.splice(i + 1..i + 1, parts);
    }
    Item::Shape { x, y, w, h, drawing: outlined.map_or_else(|| d.clone(), Arc::new), text, src, front: layer.0, height: layer.1 }
}

/// WordArt text following its line (see [`Shaper::path_letters`]), turned about the shape's centre
/// with it.
fn curved_text(eng: &mut Engine, doc: &Document, part: &ShapePart, (px, py, pw, ph): (f32, f32, f32, f32)) -> Vec<ShapeText> {
    let (cx, cy) = (px + pw / 2.0, py + ph / 2.0);
    let (sn, cs) = part.rot.to_radians().sin_cos();
    eng.shaper
        .path_letters(doc, part, pw, ph)
        .into_iter()
        .map(|l| {
            let (dx, dy) = (px + l.x - cx, py + l.y - cy);
            let (x, y) = (cx + dx * cs - dy * sn, cy + dx * sn + dy * cs);
            let items = vec![Item::Label { x: x - l.width / 2.0, baseline: y, text: l.text, style: l.style }];
            ShapeText { items, cx: x, cy: y, rot: part.rot + l.rot.to_degrees(), scale: [1.0, 1.0], clip: false, bottom: None, backdrop: None, sides: None }
        })
        .collect()
}

/// Text blocks with every font size scaled by `k` (paragraphs only; their layout cache key is
/// changed to match).
fn scaled_text(blocks: &[Block], k: f32) -> Vec<Block> {
    if (k - 1.0).abs() < 0.0001 {
        return blocks.to_vec();
    }
    let scale = |c: &Arc<CharProps>| {
        let mut c = (**c).clone();
        c.size = Some(((c.size.unwrap_or(20) as f32 * k).round() as u16).clamp(2, 3200));
        Arc::new(c)
    };
    blocks
        .iter()
        .map(|b| match b {
            Block::Para(p) => {
                let mut q = (**p).clone();
                for r in &mut q.runs {
                    r.props = scale(&r.props);
                }
                q.mark = scale(&q.mark);
                q.rev = p.rev ^ ((k.to_bits() as u64) << 24) ^ (1 << 62);
                Block::Para(Arc::new(q))
            }
            other => other.clone(),
        })
        .collect()
}

/// Adds the hairlines that make a shaded horizontal rule look sunken (measured in Word).
fn rule_edges(d: &mut Drawing, rule: HorizontalRule) {
    let (w, h) = d.size();
    if !rule.shaded || w <= 0.0 || h <= 0.0 {
        return;
    }
    let (tx, ty) = ((0.24 / w).min(1.0), (0.24 / h).min(1.0));
    let (dark, light) = (0xA0A0_A0FF, 0xE3E3_E3FF);
    for (rect, fill) in [
        ([0.0, 0.0, 1.0, ty], dark),
        ([0.0, 0.0, tx, 1.0], dark),
        ([1.0 - tx, 0.0, tx, 1.0], light),
        ([0.0, 1.0 - ty, 1.0, ty], light),
    ] {
        let edge = ShapePart { rect, fill: Some(fill), line: None, image: None, text: Vec::new(), effects: ShapeEffects::default(), ..d.parts[0].clone() };
        d.parts.push(edge);
    }
}

/// Inline drawings (and stand-ins for missing pictures) on a placed paragraph's lines `lines`, as page items.
fn inline_drawings(eng: &mut Engine, doc: &Document, pl: &ParaLayout, para: &Paragraph, story: Story, path: &Path, x: f32, oy: f32, lines: std::ops::Range<usize>, out: &mut Vec<Item>) {
    if !para.objects.iter().any(|o| matches!(o, Inline::Shape(d) if d.anchor.is_none()) || matches!(o, Inline::Image(i) if i.anchor.is_none() && i.media.is_empty())) {
        return;
    }
    for o in &pl.objs {
        if !lines.contains(&(o.line as usize)) {
            continue;
        }
        let l = &pl.lines[o.line as usize];
        let baseline = oy + l.top + l.baseline - o.rise;
        let d = match para.objects.get(o.index as usize) {
            Some(Inline::Shape(d)) if d.anchor.is_none() => d,
            Some(Inline::Image(img)) if img.anchor.is_none() => {
                let pad = img.room(units::emu_to_pt(img.cx), units::emu_to_pt(img.cy));
                out.extend(missing_picture(eng, doc, img, x + o.x + pad[0], baseline - units::emu_to_pt(img.cy) - pad[3], INLINE));
                continue;
            }
            _ => continue,
        };
        let off = para.text.match_indices(OBJ).nth(o.index as usize).map_or(0, |(i, _)| i);
        let src = eng.source_pos(para, story, path, off);
        if let Some(rule) = d.rule() {
            let g = &pl.geom;
            let room = eng.column - g.left - g.right;
            let mut d = Drawing::clone(d);
            if let Some(share) = rule.share {
                d.cx = units::pt_to_emu(room * share);
            }
            rule_edges(&mut d, rule);
            // It goes by where its line starts, a first-line indent moving it whole.
            let y = baseline - d.size().1 - d.pad[3];
            let first = if o.line as usize == pl.lead { g.first } else { 0.0 };
            let free = pl.width - g.left - g.right - d.size().0;
            let dx = g.left + if g.bidi { -first } else { first } + free * match rule.align {
                Align::Center => 0.5,
                Align::Right => 1.0,
                _ => 0.0,
            };
            out.push(drawing_item(eng, doc, &Arc::new(d), x + dx, y, Some(src), INLINE));
            continue;
        }
        // Inside the room its effects take (`pad`).
        let pad = eng.shaper.drawing_pad(doc, d);
        let (mut dx, mut dy) = (pad[0], -pad[3]);
        // Word 2007 mode moves a shape by that room twice (measured in Word).
        if d.is_dml_shape() && (doc.settings.no_compat_mode || doc.settings.compat_mode <= 12) {
            dx += pad[0];
            dy += pad[1];
        }
        out.push(drawing_item(eng, doc, d, x + o.x + dx, baseline - d.size().1 + dy, Some(src), INLINE));
    }
}

/// Lays `blocks` out in a box `width` wide with no page breaks. Items are relative to the
/// box's top-left. Returns the height.
#[allow(clippy::too_many_arguments)]
/// The block at a body path (`[block]`, or `[table, row, cell, block…]` into cells).
fn block_at<'b>(blocks: &'b [Block], path: &[u32]) -> Option<&'b Block> {
    let (&first, rest) = path.split_first()?;
    let b = blocks.get(first as usize)?;
    match (b, rest) {
        (_, []) => Some(b),
        (Block::Table(t), [r, c, tail @ ..]) => block_at(&t.rows.get(*r as usize)?.cells.get(*c as usize)?.blocks, tail),
        _ => None,
    }
}

/// Where a footer is laid out to find its height: from the bottom margin at `bottom`, or before
/// Word 2013 away from what's placed on the page `h` tall.
fn footer_probe(doc: &Document, h: f32, bottom: f32) -> f32 {
    if legacy(doc) { h } else { bottom }
}

pub(crate) fn layout_unpaged(
    eng: &mut Engine,
    doc: &Document,
    blocks: &[Block],
    story: Story,
    prefix: &Path,
    width: f32,
    counter: &mut Counter,
    page_info: Option<&crate::fields::PageInfo>,
    frame: Option<&Frame>,
    items: &mut Vec<Item>,
) -> f32 {
    layout_unpaged_impl(eng, doc, blocks, story, prefix, width, counter, page_info, frame, items, true, [None, None], None, None, None)
}

#[allow(clippy::too_many_arguments)]
fn layout_hf(
    eng: &mut Engine,
    doc: &Document,
    sect: &Section,
    i: u32,
    width: f32,
    info: &crate::fields::PageInfo,
    frame: Option<&Frame>,
    items: &mut Vec<Item>,
    hf_excl: Option<&mut (Vec<Excl>, Vec<PlacedFloat>)>,
) -> f32 {
    let hf = &doc.header_footers[i as usize];
    let story = Story::HeaderFooter(i);
    let exact = if hf.kind == HfKind::Header { sect.exact_top } else { sect.exact_bottom };
    // Before Word 2013 each running story gets half the physical sheet, rounded
    // down in twips, independent of its distance from the edge. Negative margins
    // allow overlap and remove this limit (measured in Word 11 and 14 modes).
    if legacy(doc) && !exact {
        let limit = units::twips_to_pt(sect.page_h / 2);
        return layout_unpaged_pass(eng, doc, &hf.blocks, story, &Path::new(), width, &mut Counter::default(), Some(info), frame, items, true, [None, None], hf_excl, None, None, &[], &mut Vec::new(), limit);
    }
    layout_unpaged_impl(eng, doc, &hf.blocks, story, &Path::new(), width, &mut Counter::default(), Some(info), frame, items, true, [None, None], hf_excl, None, None)
}

/// Lays out a table cell's text. `around` has the styles of the paragraphs just before and after
/// it in the document, whatever cell or row they're in: contextual spacing goes by them (measured
/// in Word).
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_cell(
    eng: &mut Engine,
    doc: &Document,
    blocks: &[Block],
    story: Story,
    prefix: &Path,
    width: f32,
    counter: &mut Counter,
    page_info: Option<&crate::fields::PageInfo>,
    frame: Option<&Frame>,
    items: &mut Vec<Item>,
    fixed_items: &mut Vec<Item>,
    around: [Option<Arc<str>>; 2],
    cell: (f32, f32),
) -> f32 {
    layout_unpaged_impl(eng, doc, blocks, story, prefix, width, counter, page_info, frame, items, true, around, None, Some(fixed_items), Some(cell))
}

/// Where the lines of a placed paragraph start, and their height.
fn para_lines(it: &Item) -> Option<(f32, f32)> {
    let Item::Para(pp) = it else { return None };
    let lines = &pp.layout.lines[pp.lines.start as usize..pp.lines.end as usize];
    Some((pp.line_top(pp.lines.start as usize), lines.iter().map(|l| l.height).sum()))
}

/// Where each of a note's items gives way to the next, the note being `h` high.
fn item_ends(items: &[Item], h: f32) -> Vec<f32> {
    items.iter().skip(1).map(|it| para_lines(it).map_or(f32::MIN, |(top, _)| top)).chain([h]).collect()
}

/// Whether `para` is hidden down to its mark: Word lays out what's around it as if it weren't there
/// (measured in Word).
pub(crate) fn vanishes(para: &Paragraph) -> bool {
    para.mark.hidden == Some(true) && para.section.is_none() && para.objects.is_empty() && para.runs.iter().all(|r| r.props.hidden == Some(true))
}

/// The paragraph at `i` with those after it that its hidden mark, and theirs, run into its last
/// line, and the last one's place. Each run keeps the character formatting of its own paragraph's
/// style, and each line has the spacing of the one it ends in. Before a table or frame a paragraph with a hidden mark has no space after (measured in Word).
pub(crate) fn run_in(doc: &Document, blocks: &[Block], i: usize, styles_have_frames: bool) -> Option<(Paragraph, usize)> {
    let Block::Para(first) = &blocks[i] else { return None };
    let floats = |p: &Paragraph| p.objects.iter().any(|o| matches!(o, Inline::Image(Image { anchor: Some(_), .. })) || matches!(o, Inline::Shape(d) if d.anchor.is_some()));
    let hidden = |p: &Paragraph| p.mark.hidden == Some(true) && p.section.is_none();
    // A completely hidden paragraph is not a run-in heading.
    if !hidden(first) || first.runs.iter().all(|r| r.props.hidden == Some(true)) {
        return None;
    }
    let (mut end, mut last) = (i, first);
    while hidden(last)
        && let Some(Block::Para(next)) = blocks.get(end + 1)
        && !floats(next)
        && TextFrame::of(doc, next, styles_have_frames).is_none()
    {
        end += 1;
        last = next;
    }
    let tight = hidden(last)
        && match blocks.get(end + 1) {
            Some(Block::Table(t)) => t.props.float.is_none(),
            Some(Block::Para(p)) => TextFrame::of(doc, p, styles_have_frames).is_some(),
            None => false,
        };
    if end == i && !tight {
        return None;
    }
    let mut joined = Paragraph { props: first.props.clone(), ..Default::default() };
    for p in blocks[i..=end].iter().filter_map(Block::as_para) {
        let base = joined.text.len() as u32;
        joined.text.push_str(&p.text);
        // Keep even identically formatted runs separate at style boundaries.
        joined.runs.extend(p.runs.iter().map(|r| Run { end: base + r.end, ..r.clone() }));
        joined.objects.extend(p.objects.iter().cloned());
        joined.markers.extend(p.markers.iter().map(|m| Marker { at: base + m.at, kind: m.kind.clone() }));
    }
    let tail = doc.styles.resolve_para(&last.props, &doc.numbering);
    joined.props.space_after = Some(if tight { 0 } else { tail.space_after.unwrap_or_default() });
    joined.props.after_lines = if tight { Some(0) } else { tail.after_lines };
    joined.props.after_auto = Some(!tight && tail.after_auto.unwrap_or(false));
    joined.mark = last.mark.clone();
    joined.section = last.section.clone();
    Some((joined, end))
}

/// The border under a paragraph others are run into: before Word 2013 its last line, when none of it
/// belongs to those before, has the bottom border of the paragraph it ends, which takes no room
/// (measured in Word).
fn run_in_border(eng: &Engine, doc: &Document, para: &Paragraph, pl: &ParaLayout, x: f32, bottom: f32, out: &mut Vec<Item>) {
    let Some(Block::Para(end)) = eng.joined.as_ref().filter(|(rev, _)| *rev == para.rev && legacy(doc)).and_then(|(_, blocks)| blocks.last()) else { return };
    let from = (para.text.len() - end.text.len()) as u32;
    let shows = |c: &crate::shape::Cluster| c.start < from && !pl.shaped.styles[c.style as usize].hidden;
    let [.., _, last] = &pl.lines[..] else { return };
    if boxed(&pl.geom) || pl.shaped.clusters[last.clusters.start as usize..last.clusters.end as usize].iter().any(shows) {
        return;
    }
    let own = doc.styles.resolve_para(&end.props, &doc.numbering);
    let borders = own.borders.unwrap_or_default();
    let Some(line) = borders.bottom.filter(|b| b.style != BorderStyle::None) else { return };
    let indent = |t: Option<i32>| t.map_or(0.0, units::twips_to_pt);
    let (reach_l, reach_r) = side_reach(&borders, false);
    let left = x + indent(own.indent_left) + indent(own.indent_first).min(0.0) - reach_l;
    let below = bottom + line.space as f32 + edge_width(line);
    box_lines([left, bottom, x + pl.width - indent(own.indent_right) + reach_r, below], [None, None, None, Some(line)], None, &[], false, out);
}

/// The first of `blocks` that takes part in the layout.
fn next_shown(blocks: &[Block]) -> Option<&Block> {
    blocks.iter().enumerate().find(|(i, b)| i + 1 == blocks.len() || !matches!(b, Block::Para(p) if vanishes(p))).map(|(_, b)| b)
}

/// What's wrapped at a header's or footer's block, and how far down that block was when it was placed.
struct EarlyFloat {
    block: usize,
    top: f32,
    excl: Vec<Excl>,
}

/// From Word 2013 on, a header's or footer's text above an object's anchor goes around it too, and
/// the object stays where it was placed before that moved the text (measured in Word).
#[allow(clippy::too_many_arguments)]
fn layout_unpaged_impl(
    eng: &mut Engine,
    doc: &Document,
    blocks: &[Block],
    story: Story,
    prefix: &Path,
    width: f32,
    counter: &mut Counter,
    page_info: Option<&crate::fields::PageInfo>,
    frame: Option<&Frame>,
    items: &mut Vec<Item>,
    allow_text_frames: bool,
    around: [Option<Arc<str>>; 2],
    mut hf_excl: Option<&mut (Vec<Excl>, Vec<PlacedFloat>)>,
    fixed_items: Option<&mut Vec<Item>>,
    cell: Option<(f32, f32)>,
) -> f32 {
    let mut floats = Vec::new();
    let Some(fr) = frame.filter(|_| prefix.is_empty() && blocks.len() > 1 && matches!(story, Story::HeaderFooter(_)) && !legacy(doc)) else {
        return layout_unpaged_pass(eng, doc, blocks, story, prefix, width, counter, page_info, frame, items, allow_text_frames, around, hf_excl, fixed_items, cell, &[], &mut floats, f32::INFINITY);
    };
    let (start, first) = (counter.clone(), items.len());
    let kept = hf_excl.as_deref().map_or((0, 0), |e| (e.0.len(), e.1.len()));
    let h = layout_unpaged_pass(eng, doc, blocks, story, prefix, width, counter, page_info, frame, items, allow_text_frames, around.clone(), hf_excl.as_deref_mut(), None, cell, &[], &mut floats, f32::INFINITY);
    let reached = |e: &Excl, block: usize| {
        items[first..].iter().any(|it| {
            matches!(it, Item::Para(p) if p.path.len() == 1 && (p.path[0] as usize) < block)
                && para_lines(it).is_some_and(|(y, h)| e.y0 < fr.oy + y + h && e.wrap_bottom() > fr.oy + y && e.x1 > fr.ox && e.x0 < fr.ox + width)
        })
    };
    if !floats.iter().any(|f| f.excl.iter().any(|e| reached(e, f.block))) {
        return h;
    }
    *counter = start;
    items.truncate(first);
    if let Some(e) = hf_excl.as_deref_mut() {
        e.0.truncate(kept.0);
        e.1.truncate(kept.1);
    }
    layout_unpaged_pass(eng, doc, blocks, story, prefix, width, counter, page_info, frame, items, allow_text_frames, around, hf_excl, fixed_items, cell, &floats, &mut Vec::new(), f32::INFINITY)
}

#[allow(clippy::too_many_arguments)]
fn layout_unpaged_pass(
    eng: &mut Engine,
    doc: &Document,
    blocks: &[Block],
    story: Story,
    prefix: &Path,
    width: f32,
    counter: &mut Counter,
    page_info: Option<&crate::fields::PageInfo>,
    frame: Option<&Frame>,
    items: &mut Vec<Item>,
    allow_text_frames: bool,
    [style_before, style_after]: [Option<Arc<str>>; 2],
    mut hf_excl: Option<&mut (Vec<Excl>, Vec<PlacedFloat>)>,
    mut fixed_items: Option<&mut Vec<Item>>,
    cell: Option<(f32, f32)>,
    early: &[EarlyFloat],
    floats: &mut Vec<EarlyFloat>,
    hf_limit: f32,
) -> f32 {
    let own = Frame::of_box(width);
    let fr = frame.unwrap_or(&own);
    let in_cell = prefix.len() >= 3;
    // A list number keeps the cell end visible. So does a paragraph border on an empty
    // paragraph, even a single `nil` side (but not `none`), measured in Word 11/14/15 modes.
    let needs_mark = |block: &Block| {
        let Block::Para(p) = block else { return false };
        let props = doc.styles.resolve_para(&p.props, &doc.numbering);
        props.numbering.flatten().is_some()
            || p.text.is_empty() && props.borders.is_some_and(|b| {
                [b.top, b.left, b.right, b.bottom, b.between].into_iter().flatten().any(|edge| edge == Border::NIL || edge.style != BorderStyle::None)
            })
    };
    let hide_mark = std::mem::take(&mut eng.hide_mark) && !blocks.last().is_some_and(needs_mark);
    if prefix.is_empty() && matches!(story, Story::HeaderFooter(_) | Story::Footnote(_)) {
        eng.column = width;
    }
    let mut y = 0.0f32;
    let mut prev = style_before.is_some().then(|| Prev { style: style_before.clone(), ..Default::default() });
    let mut pending_after = 0.0f32;
    let mut box_excl: Vec<Excl> = Vec::new();
    let mut box_placed: Vec<PlacedFloat> = Vec::new();
    let mut float_bottom = 0.0f32;
    let mut skip_until = 0usize;
    let placed_at = |i: usize, y: f32| early.iter().find(|f| f.block == i).map_or(y, |f| f.top);
    for (mut i, b) in blocks.iter().enumerate() {
        if i < skip_until {
            continue;
        }
        let mut path = prefix.clone();
        path.push(i as u32);
        match b {
            Block::Para(p) => {
                // Header/footer text frames are not part of the ordinary body paginator. In
                // particular, a framed inline image sits at its page anchor and later header
                // paragraphs wrap beside it; treating the image as ordinary inline content makes
                // the image's line height push all the header text below the frame.
                if allow_text_frames
                    && matches!(story, Story::HeaderFooter(_))
                    && let Some(tf) = TextFrame::of(doc, p, true)
                {
                    let mut end = i + 1;
                    while end < blocks.len()
                        && matches!(&blocks[end], Block::Para(q) if TextFrame::of(doc, q, true).is_some_and(|next| next.attrs == tf.attrs))
                    {
                        end += 1;
                    }
                    let framed: Vec<Block> = blocks[i..end]
                        .iter()
                        .cloned()
                        .map(|mut block| {
                            if let Block::Para(p) = &mut block {
                                Arc::make_mut(p).props.extra = None;
                            }
                            block
                        })
                        .collect();
                    let mut frame_items = Vec::new();
                    let (frame_width, h) = tf.layout(eng, doc, &framed, story, width, counter, page_info, frame, &mut frame_items);
                    let (x, y) = tf.position(frame_width, h, fr, (fr.ox, width), fr.oy + y + pending_after);
                    let (reach_l, reach_r) = frame_reach(&frame_items, frame_width);
                    for mut item in frame_items {
                        match &mut item {
                            Item::Para(pp) => pp.path[0] += i as u32,
                            Item::Image { src: Some(src), .. }
                            | Item::Shape { src: Some(src), .. } => src.path[0] += i as u32,
                            _ => {}
                        }
                        items.push(offset(&item, x - fr.ox, y - fr.oy));
                    }
                    if tf.wrap != "none" {
                        let ex = Excl {
                            x0: x - tf.h_space - reach_l,
                            y0: y - tf.v_space,
                            x1: x + frame_width + tf.h_space + reach_r,
                            y1: y + h + tf.v_space,
                            full: tf.wrap == "notBeside",
                            side: WrapSide::BothSides,
                            poly: false,
                            out: 0.0,
                        drawn: false, frame: true,
                        };
                        // The body goes around it, but the header's or footer's own text only does
                        // from Word 2013 on (measured in Word).
                        if let Some(out) = hf_excl.as_deref_mut() {
                            out.0.push(ex);
                        }
                        if !tf.legacy {
                            box_excl.push(ex);
                        }
                    }
                    skip_until = end;
                    continue;
                }
                // The empty paragraph a cell has to end with after a nested table takes no room,
                // whatever its font and spacing, nor does any in a cell with `w:hideMark` (measured
                // in Word).
                let cell_end = in_cell
                    && i + 1 == blocks.len()
                    && p.text.is_empty()
                    && (hide_mark || i.checked_sub(1).is_some_and(|k| matches!(&blocks[k], Block::Table(t) if t.props.float.is_none())));
                if cell_end {
                    label_for(eng, doc, p, counter);
                }
                if cell_end || vanishes(p) && i + 1 < blocks.len() {
                    let pl = eng.para_layout(doc, p, width, None, page_info);
                    let lines = 0..pl.lines.len() as u32;
                    items.push(Item::Para(ParaPlace { story, path, layout: pl, lines, x: 0.0, oy: y, before: 0.0, after: 0.0 }));
                    continue;
                }
                // The end of a cell always shows, even when its last paragraph's mark is hidden (Word).
                let mut shown = p.clone();
                let run_in = run_in(doc, blocks, i, true);
                let first = i;
                if let Some((joined, last)) = run_in {
                    eng.joined = Some((joined.rev, blocks[i..=last].to_vec()));
                    shown = Arc::new(joined);
                    i = last;
                    skip_until = last + 1;
                }
                let hide_end = hide_mark && i + 1 == blocks.len();
                if in_cell && i + 1 == blocks.len() && (hide_mark || p.mark.hidden == Some(true)) {
                    let q = Arc::make_mut(&mut shown);
                    Arc::make_mut(&mut q.mark).hidden = hide_mark.then_some(true);
                    q.rev ^= 1 << 62;
                    if let Some(j) = &mut eng.joined {
                        j.0 = q.rev;
                    }
                }
                let p = &shown;
                let label = label_for(eng, doc, p, counter);
                let grid = if in_cell {
                    let line = if doc.settings.grid_in_tables && fr.grid.pitch > 0 { crate::LineGrid::Pitch(fr.grid.pitch) } else { crate::LineGrid::None };
                    crate::DocGrid { line, char_pitch: 0.0, ..fr.grid }
                } else {
                    fr.grid
                };
                let mut pl = eng.para_layout_grid(doc, p, width, label.clone(), page_info, &[], grid);
                let printed = crate::fields::printable_lines(p, &pl.lines, page_info);
                if let Some(l) = pl.lines.get(printed) {
                    let height = l.top;
                    let cut = Arc::make_mut(&mut pl);
                    cut.lines.truncate(printed);
                    cut.height = height;
                }
                let after_float_table = i > 0 && matches!(&blocks[i - 1], Block::Table(t) if t.props.float.is_some());
                let gap = if first == 0 {
                    // Word drops HTML auto spacing before the first paragraph of a table cell, text
                    // box, header, footer or note (`word-text.md`, HTML automatic spacing).
                    if pl.geom.before_auto { 0.0 } else { gap_before(prev.as_ref(), &pl) }
                } else if pl.geom.before_auto && after_float_table {
                    // Word drops `beforeAutospacing` immediately after a floating table, while
                    // keeping any preceding paragraph's space after (modes 11-15).
                    gap_with(prev.as_ref(), &pl, 0.0)
                } else {
                    gap_before(prev.as_ref(), &pl)
                };
                let previous_bottom = y;
                y += gap;
                let wrap_before = gap - gap_with(prev.as_ref(), &pl, 0.0);
                let join = border_join(doc, &pl, prev.as_ref().and_then(|p| p.boxed.as_ref()), next_shown(&blocks[i + 1..]), wrap_before);
                y += join.top_pad;
                let top = y;
                // Always take the first line, even if it alone exceeds the limit.
                // Preserve the preceding paragraph's space after, up to the limit.
                let mut cut_short = false;
                if top + pl.height > hf_limit + EPS {
                    let n = pl.lines.iter().take_while(|l| top + l.top + l.height <= hf_limit + EPS).count();
                    if n == 0 && previous_bottom > 0.0 {
                        eng.joined = None;
                        return previous_bottom + pending_after.min((hf_limit - previous_bottom).max(0.0));
                    }
                    if n.max(1) < pl.lines.len() {
                        let cut = Arc::make_mut(&mut pl);
                        cut.lines.truncate(n.max(1));
                        cut.height = cut.lines.last().map_or(0.0, |l| l.top + l.height);
                        cut_short = true;
                    }
                }
                let first_float = box_excl.len();
                let before_up = join.above() + if first == 0 { gap } else { (gap - prev.as_ref().map_or(0.0, |p| p.after)).max(0.0) };
                let (earlier, placed) = (box_excl.len(), box_placed.len());
                floating_images(eng, doc, p, story, &path, 0..usize::MAX, (fr.ox, width), fr.oy + placed_at(i, top), before_up, fr, cell.or(in_cell.then_some((0.0, width))), items, &mut box_excl, &mut box_placed);
                if let Some(out) = hf_excl.as_deref_mut() {
                    out.0.extend_from_slice(&box_excl[earlier..]);
                    out.1.extend_from_slice(&box_placed[placed..]);
                }
                // Before Word 2013 only the page's text goes around a header's or footer's objects
                // (measured in Word).
                if legacy(doc) && !in_cell && matches!(story, Story::HeaderFooter(_)) {
                    box_excl.truncate(earlier);
                }
                if box_excl.len() > earlier {
                    floats.push(EarlyFloat { block: i, top, excl: box_excl[earlier..].to_vec() });
                }
                if in_cell {
                    // Word grows the cell to the bottom of a wrapped drawing, including
                    // its effects and bottom wrap distance, even for an empty anchor line.
                    for e in &box_excl[first_float..] {
                        float_bottom = float_bottom.max(e.y1 - fr.oy);
                    }
                }
                // An empty last paragraph isn't moved below a floating table before it (measured in
                // Word).
                let stays = in_cell && i + 1 == blocks.len() && p.text.is_empty() && i > 0 && matches!(&blocks[i - 1], Block::Table(t) if t.props.float.is_some());
                let below = || early.iter().filter(|f| f.block > i).flat_map(|f| &f.excl);
                if (!box_excl.is_empty() || below().next().is_some()) && !stays {
                    let py = fr.oy + top;
                    let last = i + 1 == blocks.len();
                    let wrap_after = legacy_wrap_after(doc, &pl, next_shown(&blocks[i + 1..]), in_cell && last, style_after.as_ref());
                    for _ in 0..4 {
                        let span = pl.height + wrap_after;
                        let mut bands: Vec<Band> = box_excl
                            .iter()
                            .chain(below())
                            .filter(|e| e.wrap_bottom() > py - wrap_before && e.y0 < py + span && e.x1 > fr.ox && e.x0 < fr.ox + width)
                            .map(|e| e.band(fr.ox, width, py, 0.0, legacy(doc)))
                            .collect();
                        if bands.is_empty() {
                            break;
                        }
                        join.clear(&mut bands, &pl);
                        let next_pl = eng.para_layout_bands(doc, p, width, label.clone(), page_info, &bands, grid, [wrap_before, wrap_after]);
                        let grew = next_pl.height > pl.height;
                        pl = next_pl;
                        if !grew {
                            break;
                        }
                    }
                }
                let n = pl.lines.len() as u32;
                let mut decor = Vec::new();
                let mut bottom = top + pl.height;
                let framed = fr.text_frame.filter(|_| !in_cell && i + 1 == blocks.len());
                if let Some(least) = framed {
                    bottom = (bottom + pl.geom.after).max(least - join.bottom_pad);
                }
                // Exact-height text frames keep Word's layout-padding box here; we have not
                // measured how Word snaps paragraph borders and shading inside them
                // (7a2f80e62428, fdo76979).
                let exact_frame = fr.text_frame.is_some_and(|least| least > 0.0);
                let grid = if in_cell || !prefix.is_empty() { (0.0, 0.0) } else { (fr.grid_x, fr.grid_y) };
                let after = space_after(doc, &pl, next_shown(&blocks[i + 1..]), in_cell && i + 1 == blocks.len(), style_after.as_ref());
                para_decor(&pl, 0..pl.lines.len(), 0.0, top, bottom, true, true, fr.text_frame.filter(|_| !in_cell).map(|_| fr.frame_h_space), exact_frame, grid, &join, [wrap_before + join.top_pad, after + join.bottom_pad], &mut decor);
                if eng.shade_from_text {
                    decor = shade_from_text(&pl, top, decor);
                }
                items.extend(decor);
                inline_drawings(eng, doc, &pl, p, story, &path, 0.0, top, 0..pl.lines.len(), items);
                items.push(Item::Para(ParaPlace { story, path, layout: pl.clone(), lines: 0..n, x: 0.0, oy: top, before: wrap_before + join.top_pad, after: after + join.bottom_pad }));
                eng.joined = None;
                y = bottom + join.bottom_pad;
                if cut_short || y >= hf_limit - EPS {
                    return y;
                }
                // ...and auto spacing after its last one.
                let last = i + 1 == blocks.len();
                // A table or another cell follows: contextual spacing has no gap to share with it.
                let next = if last { style_after.clone() } else { first_style(doc, next_shown(&blocks[i + 1..]).filter(|b| matches!(b, Block::Table(_)))) };
                let joined = pl.geom.contextual && next.is_some() && next == pl.geom.style;
                // Nothing comes after a line break that ends a cell with `w:hideMark`.
                let broken = hide_end && p.text.ends_with(LINE_BREAK);
                pending_after = if joined || broken || framed.is_some() || (pl.geom.after_auto && in_cell && last && pl.label.is_none()) { 0.0 } else { pl.geom.after };
                prev = Some(Prev { style: pl.geom.style.clone(), contextual: pl.geom.contextual, after: pl.geom.after, boxed: Some(ParaBox::of(&pl.geom)), list: pl.label.as_ref().map(|l| l.0.list), after_auto: pl.geom.after_auto });
            }
            Block::Table(t) if matches!(story, Story::HeaderFooter(_)) && !in_cell && t.props.float.is_some() => {
                // A floating table in a header or footer sits at its anchor without inflating the
                // header/footer flow height, and wraps both header/footer and body text around it.
                let pt = units::twips_to_pt;
                let tl = crate::table::layout_table(eng, doc, t, story, &path, width, counter, page_info, frame, if i > 0 { last_style(doc, blocks.get(i - 1)) } else { style_before.clone() });
                let f = tl.float.as_ref().expect("float");
                let tw = tl.edges.last().copied().unwrap_or(0.0);
                let th: f32 = tl.rows.iter().map(|r| r.height).sum();
                let place = |lo: f32, hi: f32, size: f32, al: Option<PosAlign>, off: f32| match al {
                    Some(PosAlign::Start) => lo,
                    Some(PosAlign::Center) => lo + (hi - lo - size) / 2.0,
                    Some(_) => hi - size,
                    None => lo + off,
                };
                let x = float_table_x(f, fr.even, tw, tl.float_shift, fr.w, fr.ml, fr.mr, fr.ox, width);
                let (v0, v1) = match f.v_anchor {
                    AnchorRel::Page => (0.0, fr.h),
                    AnchorRel::Margin => (fr.mt, fr.h - fr.mb),
                    _ => {
                        let y = fr.oy + placed_at(i, y + pending_after);
                        (y, y)
                    }
                };
                let (y_align, inset) = float_table_y_align(f, fr.even);
                let y0 = place(v0 + inset, v1 - inset, th, y_align, units::placed_to_pt(f.y, f.v_anchor == AnchorRel::Paragraph)).max(0.0);
                let mut ry = y0 - fr.oy;
                for row in &tl.rows {
                    for it in &row.items {
                        items.push(table_offset(doc, it, x - fr.ox, ry));
                    }
                    ry += row.height;
                }
                let d = f.dist.map(pt);
                let ex = Excl { x0: x - d[0], x1: x + tw + d[1], y0: y0 - d[2], y1: y0 + th + d[3], full: false, side: WrapSide::BothSides, poly: false, out: 0.0, drawn: false, frame: false };
                // Before Word 2013 only the page's text goes around it, not the header's or footer's
                // own (measured in Word).
                if !legacy(doc) {
                    box_excl.push(ex);
                    floats.push(EarlyFloat { block: i, top: y + pending_after, excl: vec![ex] });
                }
                if let Some(out) = hf_excl.as_deref_mut() {
                    out.0.push(ex);
                    out.1.push(PlacedFloat { x0: x, y0, x1: x + tw, y1: y0 + th, allow_overlap: true, wrapped: true });
                }
                prev = None;
            }
            Block::Table(t) if in_cell && t.props.float.is_some() => {
                // A floating table in a cell sits against the cell's box (Word maps page and
                // margin anchors to it) and the cell's text wraps around it.
                // It starts below the space after the paragraph before it (measured in Word).
                y += std::mem::take(&mut pending_after);
                let pt = units::twips_to_pt;
                let tl = crate::table::layout_table(eng, doc, t, story, &path, width, counter, page_info, frame, if i > 0 { last_style(doc, blocks.get(i - 1)) } else { style_before.clone() });
                let f = tl.float.as_ref().expect("float");
                let tw = tl.edges.last().copied().unwrap_or(0.0);
                let th: f32 = tl.rows.iter().map(|r| r.height).sum();
                // Its edges go by the cell's text, or for the page by the cell's own edges, and it ends within
                // the cell, or else starts at its left edge (measured in Word).
                let (ml, cw) = cell.unwrap_or((0.0, width));
                let (lo, hi) = if f.h_anchor == AnchorRel::Page { (-ml, cw - ml) } else { (0.0, width) };
                let x = match f.x_align.map(|al| al.on_page(fr.even)) {
                    Some(PosAlign::Start) => lo,
                    Some(PosAlign::Center) => (lo + hi - tw) / 2.0,
                    Some(_) => hi - tw,
                    None => lo + units::placed_to_pt(f.x, false),
                };
                let x = if tl.rtl { x + tl.float_shift } else { x.min(cw - ml - tw).max(-ml) };
                // It never starts above the cell's text area, whatever its anchor (measured in Word).
                let y0 = snap_points(if f.v_anchor == AnchorRel::Paragraph { y } else { 0.0 } + match f.y_align {
                    Some(_) => 0.0,
                    None => units::placed_to_pt(f.y, f.v_anchor == AnchorRel::Paragraph),
                }).max(0.0);
                let dst: &mut Vec<Item> = if f.v_anchor != AnchorRel::Paragraph
                    && let Some(out) = fixed_items.as_deref_mut()
                {
                    out
                } else {
                    items
                };
                if cell.is_some() {
                    eng.inner.extend(InnerRow::of(&tl, x, y0));
                }
                let mut ry = y0;
                for row in &tl.rows {
                    for it in &row.items {
                        dst.push(table_offset(doc, it, x, ry));
                    }
                    ry += row.height;
                }
                let d = f.dist.map(pt);
                box_excl.push(Excl { x0: fr.ox + x - d[0], x1: fr.ox + x + tw + d[1], y0: fr.oy + y0 - d[2], y1: fr.oy + y0 + th + d[3], full: false, side: WrapSide::BothSides, poly: false, out: 0.0, drawn: false, frame: false });
                float_bottom = float_bottom.max(y0 + th);
                prev = None;
            }
            Block::Table(t) => {
                y += pending_after;
                pending_after = 0.0;
                let hf = matches!(story, Story::HeaderFooter(_)) && !in_cell;
                if hf {
                    eng.outside = legacy(doc).then(Vec::new);
                }
                let tl = crate::table::layout_table(eng, doc, t, story, &path, width, counter, page_info, frame, if i > 0 { last_style(doc, blocks.get(i - 1)) } else { style_before.clone() });
                if hf {
                    eng.outside = None;
                }
                if cell.is_some() {
                    eng.inner.extend(InnerRow::of(&tl, tl.x, y));
                }
                for row in &tl.rows {
                    if y > 0.0 && y + row.height > hf_limit + EPS {
                        return y.min(hf_limit);
                    }
                    for it in &row.items {
                        items.push(table_offset(doc, it, tl.x, y));
                    }
                    // In a header or footer nothing makes room for them, only the text of the
                    // page does (measured in Word).
                    for o in &row.outside {
                        let dy = if o.by_row { fr.oy + y } else { 0.0 };
                        items.extend(o.items.iter().map(|it| offset(it, -fr.ox, dy - fr.oy)));
                        if let Some(out) = hf_excl.as_deref_mut() {
                            out.0.extend(o.excl.iter().map(|e| Excl { y0: e.y0 + dy, y1: e.y1 + dy, ..*e }));
                        }
                    }
                    y += row.height;
                }
                prev = Some(Prev::row_mark(doc));
            }
        }
    }
    (y + pending_after.min((hf_limit - y).max(0.0))).max(snap_points(float_bottom))
}

/// Whether an object anchored in a table cell is placed against that cell. From Word 2013 on it
/// always is: `layoutInCell="0"` only counts in older documents, and not for one placed by its
/// character or line (measured in Word).
fn in_cell(doc: &Document, a: &Anchor) -> bool {
    a.layout_in_cell || a.rel_x == AnchorRel::Paragraph || a.rel_y == AnchorRel::Line || (doc.settings.compat_mode >= 15 && !doc.settings.no_compat_mode)
}

// Before Word 2013 an object outside cell layout uses the page column
// even when anchored in the second or a subsequent cell.
fn legacy_column_anchor(doc: &Document, a: &Anchor) -> bool {
    !in_cell(doc, a) && a.rel_x == AnchorRel::Column
}

/// Cell content moves with the row, except on axes already resolved against
/// the page or its margins (`layoutInCell=0`). Keep shape text with its drawing.
pub(crate) fn table_offset(doc: &Document, it: &Item, dx: f32, dy: f32) -> Item {
    let anchor = match it {
        Item::Shape { drawing, .. } => drawing.anchor.as_ref(),
        Item::Image { src: Some(src), .. } => doc.para(src.story, &src.path).and_then(|p| {
            let at = src.offset as usize;
            p.text.get(at..)?;
            match p.objects.get(p.object_index(at)?)? {
                Inline::Image(img) => img.anchor.as_ref(),
                _ => None,
            }
        }),
        _ => None,
    };
    if let Some(a) = anchor.filter(|a| !in_cell(doc, a)) {
        let delta = |rel, d| match rel {
            AnchorRel::Page | AnchorRel::Margin | AnchorRel::StartMargin | AnchorRel::EndMargin => 0.0,
            _ => d,
        };
        let dx = if legacy_column_anchor(doc, a) { 0.0 } else { delta(a.rel_x, dx) };
        return offset(it, dx, delta(a.rel_y, dy));
    }
    offset(it, dx, dy)
}

/// `items`, `total` high, with their lines stacked the other way: the first at the bottom.
pub(crate) fn stacked_upwards(items: &[Item], total: f32) -> Vec<Item> {
    let mut out = Vec::new();
    for it in items {
        let (y, h) = match it {
            Item::Para(p) => {
                out.extend(p.lines.clone().map(|i| {
                    let l = &p.layout.lines[i as usize];
                    // (Its extra spacing still comes after it.)
                    let top = total - (p.oy + l.top + l.fit_height());
                    Item::Para(ParaPlace { lines: i..i + 1, oy: top - l.top, ..p.clone() })
                }));
                continue;
            }
            Item::Rect { y, h, .. } | Item::Pattern { y, h, .. } | Item::Line { y, h, .. } | Item::Image { y, h, .. } | Item::Shape { y, h, .. } => (*y, *h),
            Item::Label { baseline, .. } => (*baseline, 0.0),
            Item::Clip(area) => area.map_or((0.0, 0.0), |[_, y, _, h]| (y, h)),
        };
        out.push(offset(it, 0.0, total - 2.0 * y - h));
    }
    out
}

pub(crate) fn offset(it: &Item, dx: f32, dy: f32) -> Item {
    match it {
        Item::Para(p) => Item::Para(ParaPlace { x: p.x + dx, oy: p.oy + dy, ..p.clone() }),
        Item::Rect { x, y, w, h, .. } | Item::Pattern { x, y, w, h, .. } => it.reshaped(x + dx, y + dy, *w, *h),
        Item::Line { x, y, w, h, color, style, grid } => Item::Line { x: x + dx, y: y + dy, w: *w, h: *h, color: *color, style: *style, grid: *grid },
        Item::Image { x, y, w, h, media, crop, adjust, src, front, height } => Item::Image { x: x + dx, y: y + dy, w: *w, h: *h, media: media.clone(), crop: *crop, adjust: *adjust, src: src.clone(), front: *front, height: *height },
        Item::Shape { x, y, w, h, drawing, text, src, front, height } => Item::Shape {
            x: x + dx,
            y: y + dy,
            w: *w,
            h: *h,
            drawing: drawing.clone(),
            text: text.iter().map(|t| ShapeText { items: t.items.iter().map(|i| offset(i, dx, dy)).collect(), cx: t.cx + dx, cy: t.cy + dy, rot: t.rot, scale: t.scale, clip: t.clip, bottom: t.bottom.map(|b| b + dy), backdrop: t.backdrop.map(|[l, t, r, b]| [l + dx, t + dy, r + dx, b + dy]), sides: t.sides.map(|s| s.map(|x| x + dx)) }).collect(),
            src: src.clone(),
            front: *front,
            height: *height,
        },
        Item::Label { x, baseline, text, style } => Item::Label { x: x + dx, baseline: baseline + dy, text: text.clone(), style: style.clone() },
        Item::Clip(area) => Item::Clip(area.map(|[x, y, w, h]| [x + dx, y + dy, w, h])),
    }
}

/// The top of the first line among `items` that reaches below `bottom`.
fn lines_past(items: &[Item], bottom: f32) -> Option<f32> {
    let lines = |p: &ParaPlace| {
        let (from, to) = (p.lines.start as usize, p.lines.end as usize);
        p.layout.lines[from..to].iter().filter(|l| p.oy + l.top + l.fit_height() > bottom + EPS).map(|l| p.oy + l.top).reduce(f32::min)
    };
    items.iter().filter_map(|it| if let Item::Para(p) = it { lines(p) } else { None }).reduce(f32::min)
}

/// What of `items` is above `cut` and what's below, where no line crosses it.
fn part_items(items: &[Item], cut: f32) -> (Vec<Item>, Vec<Item>) {
    let (mut above, mut below) = (Vec::new(), Vec::new());
    for it in items {
        let y = match it {
            Item::Para(p) => {
                let n = p.layout.lines[p.lines.start as usize..p.lines.end as usize].iter().take_while(|l| p.oy + l.top < cut - EPS).count() as u32;
                let at = p.lines.start + n;
                if n > 0 {
                    above.push(Item::Para(ParaPlace { lines: p.lines.start..at, ..p.clone() }));
                }
                if at < p.lines.end {
                    below.push(Item::Para(ParaPlace { lines: at..p.lines.end, ..p.clone() }));
                }
                continue;
            }
            Item::Rect { x, y, w, h, .. } | Item::Pattern { x, y, w, h, .. } if *y < cut && y + h > cut => {
                above.push(it.reshaped(*x, *y, *w, cut - y));
                below.push(it.reshaped(*x, cut, *w, y + h - cut));
                continue;
            }
            Item::Line { x, y, w, h, color, style, grid } if *y < cut && y + h > cut && h > w => {
                above.push(Item::Line { x: *x, y: *y, w: *w, h: cut - y, color: *color, style: *style, grid: *grid });
                below.push(Item::Line { x: *x, y: cut, w: *w, h: y + h - cut, color: *color, style: *style, grid: *grid });
                continue;
            }
            Item::Rect { y, .. } | Item::Pattern { y, .. } | Item::Line { y, .. } | Item::Image { y, .. } | Item::Shape { y, .. } => *y,
            Item::Label { baseline, .. } => *baseline,
            Item::Clip(area) => area.map_or(0.0, |a| a[1]),
        };
        if y < cut - EPS { above.push(it.clone()) } else { below.push(it.clone()) }
    }
    (above, below)
}

/// How many of a paragraph's lines from `from` on go on a page with `room` left, leaving no
/// single first or last line alone under widow control.
fn lines_fitting(pp: &ParaPlace, from: usize, room: f32) -> usize {
    let lines = &pp.layout.lines[from..pp.lines.end as usize];
    let mut h = 0.0;
    let mut n = lines
        .iter()
        .take_while(|l| {
            let fits = h + l.fit_height() <= room;
            h += l.height;
            fits
        })
        .count();
    if pp.layout.geom.widow_control && n < lines.len() {
        if lines.len() - n == 1 {
            n = n.saturating_sub(1);
        }
        if n == 1 && from == 0 {
            n = 0;
        }
    }
    n
}

/// What a row of a floating table goes by: from Word 2013 on it splits even if it says it can't
/// (measured in Word).
fn float_row(doc: &Document, props: &RowProps) -> RowProps {
    RowProps { cant_split: props.cant_split && legacy(doc), ..props.clone() }
}

/// Whether a floating table's `row`, taller than a page's `page_h`, goes on on the next page: not
/// one of exact height or whose text fits a page, nor, before Word 2013, one that can't split
/// (measured in Word).
fn tall_row_splits(doc: &Document, row: &crate::table::RowOut, props: &RowProps, page_h: f32, cell_depth: usize) -> bool {
    let raised = row.raised(doc);
    let row = raised.as_ref().unwrap_or(row);
    !matches!(props.specified_height(), Some((_, HeightRule::Exact)))
        && !(legacy(doc) && props.cant_split)
        && row_blocks(true, doc, row, cell_depth).iter().any(|b| b.2 > page_h - EPS)
}

/// The parts of a row's text that a page break can't part, as (cell, top, bottom) in the row: its
/// lines, a cell's last with the space after it, and from Word 2013 on, what widow control and, if
/// `whole`, `w:keepLines` and `w:keepNext` keep together (measured in Word). Row items are emitted
/// in cell order.
fn row_blocks(whole: bool, doc: &Document, row: &crate::table::RowOut, cell_depth: usize) -> Vec<(u32, f32, f32)> {
    let mut out: Vec<(u32, f32, f32)> = Vec::new();
    let paras: Vec<_> = row.items.iter().filter_map(|it| match it {
        Item::Para(p) => Some((*p.path.get(cell_depth)?, p)),
        _ => None,
    }).collect();
    // The first line of each block, by the path of its paragraph.
    let mut starts: Vec<&Path> = Vec::new();
    let mut keep = false;
    for (i, &(cell, p)) in paras.iter().enumerate() {
        let g = &p.layout.geom;
        let n = p.lines.len();
        let ends_cell = paras.get(i + 1).is_none_or(|next| next.0 != cell);
        for (k, line) in p.layout.lines[p.lines.start as usize..p.lines.end as usize].iter().enumerate() {
            let top = p.oy + line.top;
            let mut bottom = top + line.height + line.late;
            // A paragraph's last line needs the room for the space after it (measured in Word).
            if k + 1 == n && !(ends_cell && g.after_auto) {
                let next = paras.get(i + 1).filter(|_| !ends_cell).map_or(row.height, |(_, p)| p.layout.lines.get(p.lines.start as usize).map_or(row.height, |l| p.oy + l.top + l.gap));
                bottom = (bottom + g.after).min(next).max(bottom);
            }
            let kept = k > 0 && !legacy(doc) && (whole && g.keep_lines || g.widow_control && (k == 1 || k + 1 == n));
            match out.last_mut() {
                Some(last) if last.0 == cell && (kept || k == 0 && keep) => last.2 = last.2.max(bottom),
                _ => {
                    out.push((cell, top, bottom));
                    starts.push(&p.path);
                }
            }
        }
        keep = whole && g.keep_next && !legacy(doc);
    }
    // In a table in a cell, a row's borders and margins go with its first and last lines.
    // Its least height is one part, though lines that only start in it can go to the next page.
    // Before Word 2013 a page break parts that of the first row in a cell anywhere (measured in Word).
    for r in row.inner.iter().rev() {
        let (top, bottom) = (r.y, r.y + r.h);
        let within = |b: &(u32, f32, f32)| b.0 == r.cell && b.1 > top - EPS && b.2 < bottom + EPS;
        let Some(at) = out.iter().position(within) else { continue };
        let lowest = out.iter().filter(|b| within(b)).map(|b| b.2).fold(top, f32::max);
        let loose = legacy(doc) && r.first && r.least.is_some() && starts[at].get(cell_depth + 3 * r.depth + 1) == Some(&0);
        let mut whole = (r.cell, top, top + match r.whole {
            _ if loose => 0.0,
            // (The margins below the part, those of rows in it too, come with the page break.)
            h if h < r.h - EPS => (h - r.margins.1 - inner_around(row, top + h - r.margins.1, r.depth + 1).0).max(0.0),
            h => h,
        });
        let blank = loose && r.least.is_some_and(|h| r.h <= h + EPS);
        for b in out.iter_mut().filter(|b| within(b)) {
            if b.2 > lowest - EPS && !blank {
                b.2 = bottom;
            }
        }
        // The first line of each of its cells is in the first part.
        let inner_cell = |p: &Path| p.get(cell_depth + 3 * (r.depth + 1)).copied();
        let mut seen: Vec<Option<u32>> = Vec::new();
        let mut in_it = Vec::with_capacity(out.len());
        for (b, p) in out.iter().zip(&starts) {
            let first = within(b) && !seen.contains(&inner_cell(p));
            if first {
                seen.push(inner_cell(p));
                whole.2 = whole.2.max(b.2);
            }
            in_it.push(first);
        }
        for (b, is) in out.iter().zip(&mut in_it) {
            *is |= within(b) && b.2 <= whole.2 + EPS;
        }
        let start = starts[at];
        let mut keep = in_it.iter().map(|is| !is);
        out.retain(|_| keep.next() == Some(true));
        let mut keep = in_it.iter().map(|is| !is);
        starts.retain(|_| keep.next() == Some(true));
        // From Word 2013 on, header rows stay with the first part of the row after them.
        if r.header && !legacy(doc) && let Some(next) = out.iter().position(|b| b.0 == r.cell && (b.1 - bottom).abs() <= EPS) {
            whole.2 = out.remove(next).2;
            starts.remove(next);
        }
        out.insert(at, whole);
        starts.insert(at, start);
    }
    // The end of a cell after a table takes no room.
    if !row.inner.is_empty() {
        out.retain(|b| b.1 < row.height - row.margins.1 - EPS);
    }
    out
}

/// When different paragraphs don't fit in adjacent cells, Word closes the row at
/// the deepest break and starts each of those paragraphs at the next page's top.
/// Pad the shorter parts before slicing so the row still has a single cut.
fn align_cell_breaks(row: &RowOut, blocks: &[(u32, f32, f32)], depth: usize, from: f32, limit: f32) -> Option<RowOut> {
    if !row.inner.is_empty() || !row.outside.is_empty() || !row.held.is_empty() || row.exact {
        return None;
    }
    let breaks: Vec<_> = blocks.iter().filter(|b| b.1 < limit - EPS && b.2 > limit + EPS).collect();
    let cut = breaks.iter().map(|b| b.1).reduce(f32::max)?;
    if !breaks.iter().any(|b| b.1 < cut - EPS) || breaks.iter().any(|b| b.1 <= from + EPS) {
        return None;
    }
    let mut out = row.clone();
    let mut end = 0.0f32;
    for it in &mut out.items {
        let Item::Para(p) = it else { continue };
        let cell = *p.path.get(depth)?;
        let lines = &p.layout.lines[p.lines.start as usize..p.lines.end as usize];
        let Some(last) = lines.last() else { continue };
        if let Some(b) = breaks.iter().find(|b| b.0 == cell && b.1 < cut - EPS)
            && p.oy + last.top >= b.1 - EPS
        {
            // A break within a paragraph needs separate placement of its lines.
            if p.oy + lines[0].top < b.1 - EPS {
                return None;
            }
            p.oy += cut - b.1;
        }
        end = end.max(p.oy + last.top + last.height + p.layout.geom.after);
    }
    let extra = (end + row.margins.1 - row.height).max(0.0);
    out.height += extra;
    for it in &mut out.items {
        if let Item::Rect { y, h, .. } | Item::Pattern { y, h, .. } | Item::Line { y, h, .. } = it
            && *y + *h > row.height - 1.0
        {
            if *y < row.height - 1.0 { *h += extra } else { *y += extra }
        }
    }
    Some(out)
}

/// `row` with the rows of tables in its cells that a page break at `cut` parts as high as what's left
/// of them: their least height again, or nothing if none of their text is left (measured in Word).
fn with_inner_rests(doc: &Document, row: &RowOut, cell_depth: usize, cut: f32) -> RowOut {
    let mut out = row.clone();
    let beside = |r: &InnerRow, x: f32| x > r.x - 3.0 && x < r.x + r.w + 3.0;
    let lines = |p: &ParaPlace| (p.lines.start as usize, p.lines.end as usize);
    // Where an item is, as (left, top, bottom).
    let place = |it: &Item| match it {
        Item::Para(p) => {
            let (a, b) = lines(p);
            let (first, last) = (p.layout.lines.get(a)?, p.layout.lines.get(b.checked_sub(1)?)?);
            Some((p.x, p.oy + first.top, p.oy + last.top + last.height + p.layout.geom.after))
        }
        Item::Rect { x, y, h, .. } | Item::Pattern { x, y, h, .. } | Item::Line { x, y, h, .. } | Item::Image { x, y, h, .. } | Item::Shape { x, y, h, .. } => Some((*x, *y, y + h)),
        _ => None,
    };
    // (The end of a cell after a table takes no room.)
    let takes_room = |it: &Item| match it {
        Item::Para(p) => {
            let Some(top) = place(it).map(|at| at.1) else { return false };
            let depth = p.path.len().saturating_sub(cell_depth + 2) / 3;
            !(p.layout.shaped.text.is_empty() && row.inner.iter().any(|r| r.depth == depth && (r.y + r.h - top).abs() <= EPS))
        }
        Item::Image { .. } | Item::Shape { .. } => true,
        _ => false,
    };
    let places: Vec<_> = row.items.iter().map(place).collect();
    let room: Vec<bool> = row.items.iter().map(takes_room).collect();
    let mut parted: Vec<usize> = (0..row.inner.len()).filter(|&i| row.inner[i].parts_at(cut) && row.inner[i].least.is_some()).collect();
    parted.sort_by_key(|&i| std::cmp::Reverse(row.inner[i].depth));
    for i in parted {
        let r = &row.inner[i];
        let bottom = r.y + r.h;
        let within = |x: f32, y: f32| beside(r, x) && y > r.y - EPS && y < bottom - EPS;
        let deeper = |o: &InnerRow| o.depth > r.depth && o.cell == r.cell && within(o.x, o.y);
        // How far down what's in it goes, and whether some of that is below the page break.
        let ends = |from: &RowOut| {
            let items = from.items.iter().zip(&places).zip(&room).filter(|((_, at), room)| **room && at.is_some_and(|(x, y, _)| within(x, y))).filter_map(|((it, _), _)| place(it).map(|at| at.2));
            let rows = from.inner.iter().zip(&row.inner).filter(|(_, was)| deeper(was)).map(|(now, _)| now.y + now.h);
            items.chain(rows).fold(r.y, f32::max)
        };
        let (was, now) = (ends(row), ends(&out));
        let least = r.least.unwrap_or(0.0);
        let text = if r.h > least + EPS { bottom + now - was } else { now + r.margins.1 };
        let new = if now > cut + EPS { text.max(cut + least - r.margins.0 - inner_around(&out, cut, r.depth + 1).1) } else { cut };
        let by = new - bottom;
        if by.abs() <= EPS {
            continue;
        }
        // What's below it in the same cell moves along.
        let around = row.inner.iter().filter(|o| o.depth + 1 == r.depth && o.cell == r.cell && o.parts_at(cut) && beside(o, r.x)).map(|o| o.y + o.h).next().unwrap_or(row.height);
        let below = |x: f32, y: f32| beside(r, x) && y > bottom - EPS && y < around - EPS;
        for (it, at) in out.items.iter_mut().zip(&places) {
            let Some((x, y, end)) = *at else { continue };
            if below(x, y) {
                *it = table_offset(doc, it, 0.0, by);
            } else if within(x, y) && (end - bottom).abs() < 1.0
                && let Item::Rect { h, .. } | Item::Pattern { h, .. } | Item::Line { h, .. } = it
            {
                *h = (*h + by).max(0.0);
            }
        }
        for (o, was) in out.inner.iter_mut().zip(&row.inner) {
            if o.cell == r.cell && was.depth >= r.depth && below(was.x, was.y) {
                o.y += by;
            }
        }
        out.inner[i].h += by;
    }
    // The row is as much higher or lower, if it was as high as what's in it.
    let ends = |from: &RowOut| {
        let items = from.items.iter().zip(&room).filter(|(_, room)| **room).filter_map(|(it, _)| place(it).map(|at| at.2));
        items.chain(from.inner.iter().map(|r| r.y + r.h)).fold(0.0, f32::max)
    };
    let (was, now) = (ends(row), ends(&out));
    let by = if was + row.margins.1 > row.height - 1.0 { now - was } else { (now + row.margins.1 - row.height).max(0.0) };
    out.height += by;
    for (it, at) in out.items.iter_mut().zip(&places) {
        let Some((_, y, end)) = *at else { continue };
        if end > row.height - 1.0
            && let Item::Rect { y: top, h, .. } | Item::Pattern { y: top, h, .. } | Item::Line { y: top, h, .. } = it
            && (*top + *h - end).abs() <= EPS
        {
            if y < row.height - 1.0 { *h = (*h + by).max(0.0) } else { *top += by }
        }
    }
    out
}

/// `row` without the room for other names' letters that the lines above a page break at `cut` have
/// taken there: what's after them in their cells goes up by it.
fn without_late_room(row: &RowOut, cell_depth: usize, cut: f32) -> RowOut {
    let mut out = row.clone();
    let mut up: Vec<(u32, f32)> = Vec::new();
    let (mut lowest, mut now) = (0.0f32, 0.0f32);
    for it in &mut out.items {
        let Item::Para(p) = it else { continue };
        let Some(&cell) = p.path.get(cell_depth) else { continue };
        let bottom = |p: &ParaPlace| p.layout.lines[p.lines.start as usize..p.lines.end as usize].last().map_or(0.0, |l| p.oy + l.top + l.height) + p.layout.geom.after;
        lowest = lowest.max(bottom(p));
        let lines = p.lines.start as usize..p.lines.end as usize;
        let above = p.layout.lines[lines.clone()].iter().filter(|l| p.oy + l.top < cut - EPS).count();
        if let Some(moved) = up.iter().find(|u| u.0 == cell) {
            p.oy -= moved.1;
        } else if above > 0 && above < lines.len() {
            let used = p.layout.lines[lines.start + above - 1].late;
            let layout = Arc::make_mut(&mut p.layout);
            for l in &mut layout.lines[lines.start + above..] {
                l.late = (l.late - used).max(0.0);
            }
            if let Some(l) = layout.lines.last_mut() {
                l.height -= used;
            }
            layout.height -= used;
            up.push((cell, used));
        }
        now = now.max(bottom(p));
    }
    // The row is as much lower, if it was as high as its text.
    let less = if lowest + row.margins.1 > row.height - 1.0 { lowest - now } else { 0.0 };
    out.height -= less;
    for it in &mut out.items {
        match it {
            Item::Rect { y, h, .. } | Item::Pattern { y, h, .. } | Item::Line { y, h, .. } if *y + *h > row.height - 1.0 => {
                if *h > less + 1.0 { *h -= less } else { *y -= less }
            }
            _ => {}
        }
    }
    out
}

/// The room the margins and borders of the rows of tables in the cells take above and below a page
/// break at `y` in the row, those in `depth` tables or more.
fn inner_around(row: &crate::table::RowOut, y: f32, depth: usize) -> (f32, f32) {
    let mut sum = (0.0, 0.0);
    for d in depth..=row.inner.iter().map(|r| r.depth).max().unwrap_or(0) {
        let widest = row.inner.iter().filter(|r| r.depth == d).map(|r| r.around(y)).fold((0.0f32, 0.0f32), |a, b| (a.0.max(b.0), a.1.max(b.1)));
        sum = (sum.0 + widest.0, sum.1 + widest.1);
    }
    sum
}

/// The height a row's cells are aligned and cut in, when its specified height is taller
/// than the page area: the page area, from the row's top, for an at-least height in any
/// mode and for an exact height before Word 2013. From Word 2013 on an exact height is
/// used whole, and a row made tall by its contents is aligned in its whole height
/// (measured in Word; research word-row-splits rules 8 and 9).
fn row_area_cap(doc: &Document, props: &RowProps, area: f32) -> Option<f32> {
    let (h, rule) = props.specified_height()?;
    (units::twips_to_pt(h) > area + EPS && (rule == HeightRule::AtLeast || legacy(doc))).then_some(area)
}

/// The space needed for the first remaining block in each cell.
fn table_row_first_lines_height(row: &crate::table::RowOut, blocks: &[(u32, f32, f32)], from: f32, cell_depth: usize) -> Option<f32> {
    let mut seen_cell = None;
    let mut height: Option<f32> = None;
    for &(cell, top, bottom) in blocks {
        // An oversized keepLines block may already have started on the previous
        // page. Its remaining lines still need room below a repeated header.
        if seen_cell != Some(cell) && (top >= from - EPS || from > EPS && bottom > from + EPS) {
            // Text lowered by vertical alignment in a merged cell starts at
            // the top of the part on the page when the row splits, so the
            // alignment gap in the whole span is not room the first part
            // needs (measured in Word; research word-row-splits rules 9, 11).
            let lowered = if from > EPS { 0.0 } else { row.items.iter().enumerate().find_map(|(idx, it)| match it {
                Item::Para(p) if p.path.get(cell_depth) == Some(&cell) && p.layout.lines[p.lines.start as usize..p.lines.end as usize].iter().any(|l| (p.oy + l.top - top).abs() <= EPS) => {
                    let above = row.items.iter().any(|o| match o {
                        Item::Para(q) => q.path.get(cell_depth) == Some(&cell) && q.layout.lines[q.lines.start as usize..q.lines.end as usize].iter().any(|l| q.oy + l.top < top - EPS),
                        _ => false,
                    });
                    (!above && row.held.iter().any(|h| h.rows > 1 && h.items.contains(&idx))).then(|| (top - from - row.margins.0 - p.layout.geom.before).max(0.0))
                }
                _ => None,
            }).unwrap_or(0.0) };
            let need = bottom - from - lowered + inner_around(row, bottom, 0).0;
            height = Some(height.map_or(need, |h| h.max(need)));
            seen_cell = Some(cell);
        }
    }
    height
}

/// The least space that can start a row: either the whole row or its minimum
/// height with enough room for the first lines.
fn table_row_min_height(doc: &Document, row: &crate::table::RowOut, props: &RowProps, cell_depth: usize) -> f32 {
    if props.cant_split || matches!(props.specified_height(), Some((_, HeightRule::Exact))) {
        return row.height;
    }
    let raised = row.raised(doc);
    let row = raised.as_ref().unwrap_or(row);
    // (Below the lines goes the row's bottom margin; its height is for the text between margins and
    // below its top border.)
    let mut start = table_row_first_lines_height(row, &row_blocks(true, doc, row, cell_depth), 0.0, cell_depth).map_or(row.height, |h| h + row.margins.1 + row.spacing);
    let specified = if props.specified_height().is_some() { row.whole } else { 0.0 };
    // An object floating beside the first lines, which made the row taller, stays with them.
    for it in &row.items {
        if let Item::Image { y, h, .. } | Item::Shape { y, h, .. } = it
            && *y < start
            && y + h <= row.height + EPS
        {
            start = start.max(snap_points(y + h));
        }
    }
    row.height.min(start.max(specified))
}

/// Which header/footer a page shows: none on a first or even one that lacks its own (Word).
fn pick(refs: &HfRefs, first_of_section: bool, title_page: bool, even: bool, even_odd: bool) -> Option<u32> {
    if first_of_section && title_page {
        return refs.first;
    }
    if even && even_odd {
        return refs.even;
    }
    refs.default
}

/// Where a page ends among paragraphs kept with the next (`docs/research/word-text.md`, rule 17).
#[derive(Clone, Default)]
struct Chain {
    /// The paragraphs looked at, and where the first line of each was expected.
    paras: Vec<(usize, f32)>,
    /// The page ends before this line of the last of them.
    end: Option<usize>,
    /// They don't fit a page, so keeping with the next was given up.
    broken: bool,
}

impl Chain {
    fn covers(&self, block: usize, y: f32) -> bool {
        self.paras.iter().any(|p| p.0 == block && (p.1 - y).abs() < EPS)
    }

    /// The line of `block` the page ends before.
    fn end_in(&self, block: usize) -> Option<usize> {
        self.end.filter(|_| self.paras.last().is_some_and(|p| p.0 == block))
    }
}

/// What a page's note area turned out to be, while a section in columns is
/// settled page by page.
#[derive(Clone, Default)]
struct NotePage {
    /// The balanced area holding the page's notes whole.
    whole: f32,
    /// The area as drawn: the separator and the tallest column of notes on it.
    actual: f32,
    /// The smallest area holding the head of the last note, when worked out.
    head: f32,
    /// Where the page's text ends, and the page's bottom.
    text_end: f32,
    bottom: f32,
    /// A note goes on to the next page.
    split: bool,
    /// The notes that start on the page.
    ids: Vec<u32>,
    /// The first note that makes the whole area taller than the page, when
    /// there is one: that note splits, and `head` is then the smallest area
    /// holding the notes before it whole and the head of it.
    over_ref: Option<u32>,
    /// The notes with at least one line in the area as drawn.
    started: Vec<u32>,
}

/// A paragraph stopped at the top of a page, to go on from there once the
/// page before it is settled: everything its placing loop still needs.
#[derive(Clone)]
struct ParaCont {
    para: Paragraph,
    path: Path,
    /// The block after this paragraph, and where the next block to show is.
    after: usize,
    next_from: usize,
    label: Option<Label>,
    base: Arc<ParaLayout>,
    pl: Arc<ParaLayout>,
    lead: usize,
    join: BorderJoin,
    own_before: f32,
    bare: bool,
    bare_up: f32,
    lead_up: f32,
    wrap_before: f32,
    start: usize,
    page_ends: Vec<usize>,
    anchors: Vec<usize>,
    late: usize,
    rewrapped: bool,
    float_anchor_only: bool,
    above_gap: f32,
    chain_y: f32,
    lead_before: f32,
    before: f32,
    joined: Option<(u64, Vec<Block>)>,
}

/// A paragraph being placed, as its placing loop holds it.
struct ParaRun<'p> {
    para: &'p Paragraph,
    path: Path,
    after: usize,
    next_from: usize,
    label: Option<Label>,
    base: Arc<ParaLayout>,
    pl: Arc<ParaLayout>,
    lead: usize,
    join: BorderJoin,
    own_before: f32,
    bare: bool,
    bare_up: f32,
    lead_up: f32,
    wrap_before: f32,
    start: usize,
    page_ends: Vec<usize>,
    anchors: Vec<usize>,
    late: usize,
    rewrapped: bool,
    float_anchor_only: bool,
    above_gap: f32,
    chain_y: f32,
    lead_before: f32,
    before: f32,
}

struct Paginator<'a> {
    vertical: bool,
    doc: &'a Document,
    out: DocLayout,
    /// Parity blanks count toward NUMPAGES but neither section's SECTIONPAGES.
    blanks: Vec<usize>,
    sect: Arc<Section>,
    /// The section's document grid (`w:docGrid`).
    grid: crate::DocGrid,
    section_index: u32,
    headers: HfRefs,
    footers: HfRefs,
    /// Page number for the next page.
    next_number: u32,
    page_in_section: u32,
    /// Where a continuous section starts: the pages and the last one's items by then.
    section_from: (usize, usize),
    col_x: f32,
    col_w: f32,
    top: f32,
    bottom: f32,
    y: f32,
    /// Nothing placed on this page yet.
    at_top: bool,
    /// The page began at an explicit break (keeps space before).
    explicit_top: bool,
    /// Spacing left by the paragraphs before an explicit page/section break: Word subtracts its
    /// space after from the space before of the first paragraph on the new page.
    carry: Option<Prev>,
    /// The space after of the last paragraph on the page or column before.
    above_after: f32,
    /// The section after the one being placed starts continuously (on the same page).
    next_continuous: bool,
    /// Some paragraph style sets a text frame (`w:framePr`).
    styles_have_frames: bool,
    /// True specifically when the current page began via an explicit page break (`w:br type="page"` / `pageBreakBefore`).
    after_pg_brk: bool,
    /// The paragraphs kept together here.
    chain: Option<Chain>,
    /// The borders and space after of the paragraph whose page break started this page: a paragraph
    /// with the same borders goes on with its box.
    open_box: Option<(ParaBox, f32)>,
    prev: Option<Prev>,
    pending_after: f32,
    footnote_h: f32,
    footnotes: Vec<u32>,
    /// Overflowing footnote items carried onto the next page beneath a continuation separator.
    footnote_cont: Vec<(Item, f32)>,
    /// Notes whose reference line ended the page without room for them: they start the next page's notes whole.
    footnote_defer: Vec<u32>,
    /// This page's notes are drawn (so a page break doesn't draw them again).
    notes_done: bool,
    /// A note on this page continues on the next: the notes fill the page below the text.
    note_split: bool,
    /// Whether columns before the current one have their notes below them.
    column_notes: bool,
    /// Whether the last paragraph with a note on the page can split.
    noted_splits: bool,
    /// The section starting this page places footnotes beneath text (`w:footnotePr/w:pos="beneathText"`).
    footnotes_beneath_text: bool,
    /// The room kept below this page's footnotes for the notice that they go on.
    notice_h: f32,
    /// The mandatory empty paragraph after a final table has been accounted for before notes.
    table_tail_done: bool,
    /// Column boxes (x, width) on the current page, the current column, where the column set
    /// starts on this page, and the lowest point any column reached.
    cols: Vec<(f32, f32)>,
    col: usize,
    /// Whether lines separate the columns: a section starting in the next column keeps the setting
    /// of the one that started them (measured in Word).
    column_sep: bool,
    region_top: f32,
    max_y: f32,
    overflowed: bool,
    /// The page whose columns are being balanced.
    balanced: Option<Balance>,
    /// The section's columns are to be balanced: keeps where its last page starts.
    balancing: bool,
    page_start: Option<Restart>,
    /// On that page: the bottom the columns share.
    balance: Option<f32>,
    /// The columns placed so far on a page in a section: how high their contents are together, and where the
    /// longest ends, without its last space after.
    filled: (f32, f32),
    /// Areas on this page text wraps around.
    excl: Vec<Excl>,
    /// The lowest bottom of a text frame on this page.
    frames_bottom: f32,
    /// Placed floating objects on this page, for `allowOverlap="0"` collision avoidance.
    placed_floats: Vec<PlacedFloat>,
    /// The page's floating tables, and what floats in its header and footer.
    /// Areas of the table row being placed that it doesn't keep clear of itself.
    own_excl: Vec<Excl>,
    /// The boxes of tight and through objects placed outside their cells, which only rows go by.
    rooms: Vec<Excl>,
    placed_others: Vec<PlacedFloat>,
    /// Floats the text above their anchor wraps around too, placed before their page's text.
    raised: Vec<(Raised, Restart)>,
    /// What the last block placed (see [`Raised`]).
    last_float: Option<Raised>,
    /// What each block placed since the page's text was last started again, first
    /// placing only: a float that makes the page start again keeps the floats
    /// placed before it where they were first put (measured in Word).
    pass_floats: Vec<Raised>,
    /// The page, top and bottom, and vertical space of the last text frame in line before Word 2013.
    line_frame: Option<(usize, [f32; 2], f32)>,
    /// Blocks that wrapping the text above their float would push off the page: they leave it, and
    /// its text is as it was without them (measured in Word).
    pushed: Vec<(usize, usize)>,
    /// Next line number to assign when `sect.line_numbers` is active.
    line_num: u32,
    /// When set, lay out onto a single continuous page of this width (pt) without page breaks.
    pageless_w: Option<f32>,
    /// Optional page budget for visible-first incremental layout.
    max_pages: Option<usize>,
    stopped_early: bool,
    /// The note area kept free on each page, by page, while a section in columns is
    /// placed again with the areas its notes turned out to need, and the areas the
    /// current placing needs. Empty when no such section is being placed.
    note_reserve: Vec<f32>,
    note_areas: Vec<NotePage>,
    note_trial: bool,
    note_reject: bool,
    /// The area a page's notes are capped at while they split to fill it, by page.
    note_cap: Vec<Option<f32>>,
    /// Stop placing once this many pages exist: the page before is settled first.
    note_stop: Option<usize>,
    /// A paragraph stopped at the top of the next page by that stop.
    note_cont: Option<ParaCont>,
    /// A keep-with-next chain or a table was placed in the current trial, so
    /// the trial's page is not settled by consistency alone.
    note_chain_used: bool,
    note_table_used: bool,
    /// Note area heights already worked out, by column count and width, the
    /// carried-over notes' shape, the notes starting on the page, and the
    /// head cut if any: the same area is asked for on every line referring
    /// to a note and in every trial of a page, and balancing a long note
    /// is quadratic in its lines.
    note_area_cache: std::cell::RefCell<rustc_hash::FxHashMap<NoteAreaKey, f32>>,
}

/// What a note area height depends on: columns, carried-over items (story,
/// lines, height), note ids, and the head cut. Heights as bits.
type NoteAreaKey = (usize, u32, Vec<[u32; 6]>, Vec<u32>, Option<u32>);

#[derive(Clone)]
struct Checkpoint {
    pages: usize,
    tables: usize,
    items: usize,
    heading_pages: usize,
    y: f32,
    at_top: bool,
    explicit_top: bool,
    after_pg_brk: bool,
    /// The paragraphs kept together here.
    chain: Option<Chain>,
    prev: Option<Prev>,
    pending_after: f32,
    footnote_h: f32,
    footnotes: Vec<u32>,
    footnote_cont: Vec<(Item, f32)>,
    footnote_defer: Vec<u32>,
    notes_done: bool,
    note_split: bool,
    /// Whether columns before the current one have their notes below them.
    column_notes: bool,
    /// Whether the last paragraph with a note on the page can split.
    noted_splits: bool,
    next_number: u32,
    page_in_section: u32,
    /// Where a continuous section starts: the pages and the last one's items by then.
    section_from: (usize, usize),
    region_top: f32,
    max_y: f32,
    filled: (f32, f32),
    bottom: f32,
    counter: Counter,
    excl: Vec<Excl>,
    frames_bottom: f32,
    placed_floats: Vec<PlacedFloat>,
    /// The page's floating tables, and what floats in its header and footer.
    placed_others: Vec<PlacedFloat>,
    line_num: u32,
    blanks: Vec<usize>,
    top: f32,
    column_sep: bool,
    overflowed: bool,
    balancing: bool,
    balance: Option<f32>,
    own_excl: Vec<Excl>,
    rooms: Vec<Excl>,
    line_frame: Option<(usize, [f32; 2], f32)>,
    table_tail_done: bool,
    notice_h: f32,
    footnotes_beneath_text: bool,
    next_continuous: bool,
    stopped_early: bool,
}

impl<'a> Paginator<'a> {
    /// Whether the page's footnotes keep a continuous section off it, as before Word 2013 (measured in
    /// Word).
    fn notes_end_page(&self) -> bool {
        legacy(self.doc) && self.pageless_w.is_none() && (self.column_notes || !(self.footnotes.is_empty() && self.footnote_cont.is_empty()))
    }

    /// Before Word 2013 each column has the notes referred to in it below it, as wide as it is, and
    /// what they have left goes on in the next (measured in Word).
    fn notes_by_column(&self) -> bool {
        legacy(self.doc) && self.pageless_w.is_none() && self.cols.len() > 1 && self.balance.is_none() && !self.footnotes_beneath_text
    }

    /// The height of the notes going on from the page or column before.
    fn carried_notes_h(&self, eng: &mut Engine) -> f32 {
        if self.footnote_cont.is_empty() {
            0.0
        } else if let Some(h) = self.note_area_h(eng, &self.footnote_cont.clone(), &[], None) {
            h
        } else {
            self.footnote_cont.iter().map(|(_, h)| *h).sum::<f32>() + self.footnote_sep_h(eng, true)
        }
    }

    /// The section of the page's first footnote, whose text width and columns its notes take, and
    /// where on the page they start (measured in Word).
    fn note_section(&self) -> (Arc<Section>, f32) {
        let doc = self.doc;
        let page = self.out.pages.last().unwrap();
        fn noted(id: u32, b: &Block) -> bool {
            match b {
                Block::Para(p) => p.objects.iter().any(|o| matches!(o, Inline::FootnoteRef(i) if *i == id)),
                Block::Table(t) => t.rows.iter().flat_map(|r| &r.cells).flat_map(|c| &c.blocks).any(|b| noted(id, b)),
            }
        }
        let sections = doc.sections();
        let on_page = sections.get(page.section as usize..=self.section_index as usize).unwrap_or_default();
        let first = self.footnotes.first().filter(|_| on_page.len() > 1 && self.footnote_cont.is_empty());
        let own = first.and_then(|&id| on_page.iter().find(|(r, _)| doc.body[r.clone()].iter().any(|b| noted(id, b))));
        let sect = own.or(on_page.first()).map_or_else(|| self.sect.clone(), |s| s.1.clone());
        let left = if legacy(doc) { self.margins_of(&sect).0 } else { page.margin_left };
        (sect, left)
    }

    /// The current section's left and right margins on the current page, in points.
    fn side_margins(&self) -> (f32, f32) {
        self.margins_of(&self.sect)
    }

    fn margins_of(&self, sect: &Section) -> (f32, f32) {
        let even = self.out.pages.last().is_some_and(|p| p.number % 2 == 0);
        let (ml, mr, _, _) = sect.effective_margins(even, self.doc.settings.mirror_margins, self.doc.settings.gutter_at_top);
        (units::twips_to_pt(ml), units::twips_to_pt(mr))
    }

    fn set_columns(&mut self) {
        let pt = units::twips_to_pt;
        self.column_sep = self.sect.column_sep;
        if let Some(pw) = self.pageless_w {
            let ml = 54.0_f32.min(pw * 0.1);
            let cw = (pw - ml * 2.0).max(144.0);
            self.cols = vec![(ml, cw)];
            self.col = 0;
            self.col_x = ml;
            self.col_w = cw;
            return;
        }
        let (left, total_twips) = if let Some(p) = self.out.pages.last() {
            if p.vertical {
                (p.margin_top, ((p.h - p.margin_top - p.margin_bottom) * 20.0).round() as i32)
            } else {
                // One going on on a page has its own margins there (measured in Word).
                let (ml, mr) = self.side_margins();
                (ml, ((p.w - ml - mr) * 20.0).round() as i32)
            }
        } else {
            let (ml, mr, _, _) = self.sect.effective_margins(false, self.doc.settings.mirror_margins, self.doc.settings.gutter_at_top);
            (pt(ml), self.sect.page_w - ml - mr)
        };
        self.cols = self.sect.column_boxes_for(total_twips).into_iter().map(|(x, w)| (left + pt(x), pt(w))).collect();
        if self.cols.is_empty() {
            self.cols.push((left, pt(total_twips)));
        }
        self.col = 0;
        self.col_x = self.cols[0].0;
        self.col_w = self.cols[0].1;
    }

    fn fill_column(&mut self) {
        self.filled = (self.filled.0 + self.y + self.pending_after - self.region_top, self.filled.1.max(self.y));
    }

    /// Moves on to the next column, or the next page after the last.
    fn advance(&mut self, eng: &mut Engine, explicit: bool) {
        self.chain = None;
        self.max_y = self.max_y.max(self.y + self.pending_after);
        self.fill_column();
        self.overflowed |= self.runs_over();
        // The box of a paragraph's borders and shading goes on on the next page (measured in Word).
        self.open_box = self.prev.as_ref().filter(|_| !explicit).and_then(|p| Some((p.boxed.clone()?, p.after)));
        // What doesn't fit in an empty column that starts below other text doesn't in the ones beside
        // it either: it goes on the next page (measured in Word).
        let no_room = !explicit && self.balance.is_none() && self.region_top > self.top + EPS && self.y <= self.region_top + EPS;
        if self.col + 1 < self.cols.len() && !no_room {
            if self.notes_by_column() && !(self.footnotes.is_empty() && self.footnote_cont.is_empty() && self.footnote_defer.is_empty()) {
                if !self.notes_done {
                    self.finish_footnotes(eng);
                }
                (self.notes_done, self.note_split, self.column_notes) = (false, false, true);
                self.footnote_h = self.carried_notes_h(eng);
            }
            self.col += 1;
            self.col_x = self.cols[self.col].0;
            self.col_w = self.cols[self.col].1;
            self.y = self.region_top;
            self.bottom = self.balance.unwrap_or(self.bottom);
            self.at_top = true;
            self.above_after = self.prev.as_ref().map_or(0.0, |p| p.after);
            // Below the page's top a column's first paragraph keeps its space before, less the
            // previous paragraph's space after (measured in Word).
            let mid_page = self.region_top > self.top + EPS;
            self.explicit_top = explicit || mid_page;
            self.after_pg_brk = false;
            if mid_page {
                self.carry = self.prev.take();
            }
            self.prev = None;
            self.pending_after = 0.0;
        } else {
            self.overflowed = true;
            if let Some(b) = self.balanced.as_mut().filter(|b| b.page == self.out.pages.len()) {
                b.placed = self.filled.0;
            }
            self.new_page(eng, explicit);
        }
    }

    /// The height `line` needs at the bottom of the column: balanced columns make room for its
    /// proportional leading too.
    fn fit_height(&self, line: &crate::LineBox) -> f32 {
        if self.balance.is_some() { line.height } else { line.fit_height() }
    }

    /// Whether text wraps around something in the column from `y0` to `y1`, like a page number's frame
    /// reaching up from the footer. Before Word 2013 there's no widow or orphan control when that's
    /// where the lines before and after a page break are or would be (measured in Word).
    fn blocked(&self, y0: f32, y1: f32) -> bool {
        let (x0, x1) = (self.col_x, self.col_x + self.col_w);
        legacy(self.doc) && self.excl.iter().any(|e| e.y0 < y1.min(self.bottom) && e.y1 > y0 && e.x0 < x1 && e.x1 > x0)
    }

    /// Whether what's placed in the column so far passes its bottom.
    fn runs_over(&self) -> bool {
        self.y > self.bottom - self.footnote_h + EPS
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
            tables: self.out.tables.len(),
            items: self.out.pages.last().map_or(0, |p| p.items.len()),
            heading_pages: self.out.heading_pages.len(),
            y: self.y,
            at_top: self.at_top,
            explicit_top: self.explicit_top,
            after_pg_brk: self.after_pg_brk,
            chain: self.chain.clone(),
            prev: self.prev.clone(),
            pending_after: self.pending_after,
            footnote_h: self.footnote_h,
            footnotes: self.footnotes.clone(),
            footnote_cont: self.footnote_cont.clone(),
            footnote_defer: self.footnote_defer.clone(),
            notes_done: self.notes_done,
            note_split: self.note_split,
            column_notes: self.column_notes,
            noted_splits: self.noted_splits,
            next_number: self.next_number,
            page_in_section: self.page_in_section,
            section_from: self.section_from,
            region_top: self.region_top,
            max_y: self.max_y,
            filled: self.filled,
            bottom: self.bottom,
            counter: counter.clone(),
            excl: self.excl.clone(),
            frames_bottom: self.frames_bottom,
            placed_floats: self.placed_floats.clone(),
            placed_others: self.placed_others.clone(),
            line_num: self.line_num,
            blanks: self.blanks.clone(),
            top: self.top,
            column_sep: self.column_sep,
            overflowed: self.overflowed,
            balancing: self.balancing,
            balance: self.balance,
            own_excl: self.own_excl.clone(),
            rooms: self.rooms.clone(),
            line_frame: self.line_frame,
            table_tail_done: self.table_tail_done,
            notice_h: self.notice_h,
            footnotes_beneath_text: self.footnotes_beneath_text,
            next_continuous: self.next_continuous,
            stopped_early: self.stopped_early,
        }
    }

    fn restore(&mut self, c: &Checkpoint, counter: &mut Counter) {
        self.out.pages.truncate(c.pages);
        self.out.tables.truncate(c.tables);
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
        self.after_pg_brk = c.after_pg_brk;
        self.chain = c.chain.clone();
        self.prev = c.prev.clone();
        self.pending_after = c.pending_after;
        self.footnote_h = c.footnote_h;
        self.footnotes = c.footnotes.clone();
        self.footnote_cont = c.footnote_cont.clone();
        self.footnote_defer = c.footnote_defer.clone();
        self.notes_done = c.notes_done;
        self.note_split = c.note_split;
        self.column_notes = c.column_notes;
        self.noted_splits = c.noted_splits;
        self.next_number = c.next_number;
        self.page_in_section = c.page_in_section;
        self.section_from = c.section_from;
        self.region_top = c.region_top;
        self.max_y = c.max_y;
        self.filled = c.filled;
        self.bottom = c.bottom;
        self.excl = c.excl.clone();
        self.frames_bottom = c.frames_bottom;
        self.placed_floats = c.placed_floats.clone();
        self.placed_others = c.placed_others.clone();
        self.line_num = c.line_num;
        self.blanks = c.blanks.clone();
        self.top = c.top;
        self.column_sep = c.column_sep;
        self.overflowed = c.overflowed;
        self.balancing = c.balancing;
        self.balance = c.balance;
        self.own_excl = c.own_excl.clone();
        self.rooms = c.rooms.clone();
        self.line_frame = c.line_frame;
        self.table_tail_done = c.table_tail_done;
        self.notice_h = c.notice_h;
        self.footnotes_beneath_text = c.footnotes_beneath_text;
        self.next_continuous = c.next_continuous;
        self.stopped_early = c.stopped_early;
        self.set_columns();
        *counter = c.counter.clone();
    }

    /// An empty section-break paragraph that wouldn't fit at the bottom of the page: Word doesn't
    /// give it a page of its own.
    fn mark_overflows(&self, eng: &mut Engine, para: &Paragraph) -> bool {
        if self.at_top || self.pageless_w.is_some() {
            return false;
        }
        let pl = eng.para_layout(self.doc, para, self.col_w, None, None);
        self.y + gap_before(self.prev.as_ref(), &pl) + pl.height > self.bottom - self.footnote_h + EPS
    }

    /// Places blocks `range`; returns the first block not placed, when a note
    /// trial stops at the top of a page or the page budget runs out.
    fn place_range(&mut self, eng: &mut Engine, range: std::ops::Range<usize>, counter: &mut Counter) -> usize {
        let doc = self.doc;
        let mut i = range.start;
        // Text wraps around a float wherever its anchor is on the page (measured in Word), so one
        // that reaches above its anchor has the page laid out again from `restart`, the last block
        // that started before it.
        let raising = self.pageless_w.is_none() && self.sect.v_align().is_none_or(|v| v == "top") && doc.body[range.clone()].iter().any(|b| self.may_rise(b));
        let mut restart: Option<Restart> = None;
        let mut block_start: Option<Restart> = None;
        let mut placed: Option<usize> = None;
        let tracking = raising || std::mem::take(&mut self.balancing);
        while i < range.end || raising && placed.is_some() {
            if tracking {
                let pushed = self.pushed.len();
                if raising
                    && let Some(b) = placed.take()
                    && let Some(from) = self.raise(b, restart.as_ref())
                {
                    // Before Word 2013 the columns the anchor leaves are balanced (measured in Word).
                    let left = self.pushed.get(pushed).map(|p| p.1).filter(|_| self.cols.len() > 1 && legacy(doc) && self.balanced.is_none() && !starts_with_text(&doc.body[b]));
                    if let Some(page) = left {
                        self.balance_page(eng, &from, b, page, counter);
                        self.new_page(eng, false);
                        i = b;
                        (block_start, restart) = (None, None);
                    } else {
                        self.start_from(&from, counter);
                        i = from.block;
                        block_start = Some(from.clone());
                        restart = Some(from);
                    }
                }
                if i >= range.end {
                    break;
                }
                if block_start.as_ref().is_none_or(|b| b.at.pages != self.out.pages.len()) {
                    restart = block_start.take();
                }
                let here = Restart { block: i, col: self.col, carry: self.carry.clone(), above_after: self.above_after, open_box: self.open_box.clone(), at: self.checkpoint(counter) };
                restart.get_or_insert_with(|| here.clone());
                block_start = Some(here);
                self.last_float = None;
                placed = raising.then_some(i);
                let own_text = matches!(&doc.body[i], Block::Para(_)) && TextFrame::of_block(doc, &doc.body[i], self.styles_have_frames).is_none();
                if !self.at_top && !own_text && self.pushed.contains(&(i, self.out.pages.len())) {
                    self.advance(eng, false);
                }
            }
            if self.note_stop.is_some_and(|lim| self.out.pages.len() > lim) && (self.at_top || self.note_cont.is_some()) {
                break;
            }
            if let Some(lim) = self.max_pages
                && self.out.pages.len() > lim
            {
                self.stopped_early = true;
                break;
            }
            // Consecutive paragraphs with the same `w:framePr` form one positioned text frame.
            if self.pageless_w.is_none()
                && let Some(tf) = TextFrame::of_block(doc, &doc.body[i], self.styles_have_frames)
            {
                let mut j = i + 1;
                while j < range.end && TextFrame::of_block(doc, &doc.body[j], self.styles_have_frames).is_some_and(|f| f.attrs == tf.attrs) {
                    j += 1;
                }
                self.place_frame(eng, i..j, &tf, counter);
                i = j;
                continue;
            }
            let path: Path = [i as u32].into_iter().collect();
            // From Word 2013 a section break after a table keeps its line when the next section goes
            // on below it (measured in Word).
            let own_line = self.next_continuous && !legacy(doc) && i > 0 && matches!(doc.body[i - 1], Block::Table(_));
            match &doc.body[i] {
                // Word shows a section break right after a table on the table's end, and one on a
                // page a page break just started, with that page break: its empty paragraph takes
                // no height (and can't make a page of its own).
                Block::Para(para)
                    if para.text.is_empty()
                        && para.section.is_some()
                        && ((i > 0 && matches!(doc.body[i - 1], Block::Table(_)) && !own_line)
                            || (self.at_top && self.after_pg_brk)
                            // (Not a section's only paragraph: measured in Word.)
                            || (self.next_continuous && i > range.start && !own_line)
                            || ((self.balance.is_none() || i > range.start && !own_line) && self.mark_overflows(eng, para))) =>
                {
                    let pl = eng.para_layout(doc, para, self.col_w, None, None);
                    let g = &pl.geom;
                    if self.at_top && self.next_continuous {
                        self.carry = Some(Prev { style: g.style.clone(), contextual: g.contextual, after: g.after, boxed: Some(ParaBox::of(&g)), list: None, after_auto: false });
                    } else if self.next_continuous {
                        // The next section starts below the space after what's here; the mark's own
                        // only takes from the next paragraph's space before (measured in Word).
                        self.prev = Some(Prev { style: g.style.clone(), contextual: false, after: g.after, boxed: Some(ParaBox::of(&g)), list: None, after_auto: false });
                    } else {
                        // Its space after only consolidates with the next paragraph's space before, which
                        // that of the text before doesn't (measured in Word).
                        self.prev = Some(Prev { style: g.style.clone(), contextual: g.contextual, after: g.after, boxed: Some(ParaBox::of(&g)), list: None, after_auto: false });
                        self.pending_after = g.after;
                    }
                    let lines = 0..pl.lines.len() as u32;
                    let (x, oy) = (self.col_x, self.y);
                    self.push(Item::Para(ParaPlace { story: Story::Body, path, layout: pl, lines, x, oy, before: 0.0, after: 0.0 }));
                }
                Block::Para(para) if vanishes(para) && i + 1 < range.end => {
                    let pl = eng.para_layout(doc, para, self.col_w, None, None);
                    let lines = 0..pl.lines.len() as u32;
                    let (x, oy) = (self.col_x, self.y);
                    self.push(Item::Para(ParaPlace { story: Story::Body, path, layout: pl, lines, x, oy, before: 0.0, after: 0.0 }));
                }
                Block::Para(para) => {
                    if let Some((joined, last)) = run_in(doc, &doc.body[..range.end], i, self.styles_have_frames) {
                        eng.joined = Some((joined.rev, doc.body[i..=last].to_vec()));
                        i = last;
                        self.place_para(eng, &joined, path, counter, i + 1, i + 1);
                        eng.joined = None;
                    } else {
                        self.place_para(eng, para, path, counter, i + 1, i + 1);
                    }
                    if !self.at_top {
                        self.carry = None;
                    }
                }
                Block::Table(t) => {
                    self.carry = None;
                    self.place_table(eng, t, path, counter);
                    if t.props.float.is_none() && !self.at_top {
                        self.prev = Some(Prev::row_mark(doc));
                    }
                }
            }
            i += 1;
        }
        self.page_start = if block_start.as_ref().is_some_and(|b| b.at.pages != self.out.pages.len()) { block_start } else { restart };
        i
    }

    /// Goes back to where `from` was placed, with what floats on its page.
    fn start_from(&mut self, from: &Restart, counter: &mut Counter) {
        self.pass_floats.clear();
        self.restore(&from.at, counter);
        self.col = from.col.min(self.cols.len() - 1);
        (self.col_x, self.col_w) = self.cols[self.col];
        (self.carry, self.above_after, self.open_box) = (from.carry.clone(), from.above_after, from.open_box.clone());
        self.raise_floats();
        self.balance = self.balanced.as_ref().filter(|b| b.page == self.out.pages.len()).map(|_| self.bottom);
    }

    /// Gives the page that starts the height its columns are being tried at.
    fn begin_balanced(&mut self) {
        self.balance = None;
        if let Some(b) = self.balanced.as_ref().filter(|b| b.page == self.out.pages.len()) {
            self.bottom = snap_points(self.region_top + b.height + b.notes_h);
            self.balance = Some(self.bottom);
            self.overflowed = false;
            if !b.notes.is_empty() {
                (self.footnotes, self.footnote_h) = (b.notes.clone(), b.notes_h);
            }
        }
    }

    /// Whether `block` may be, or have, a float that reaches above its anchor.
    fn may_rise(&self, block: &Block) -> bool {
        if let Some(tf) = TextFrame::of_block(self.doc, block, self.styles_have_frames) {
            return tf.wrap != "none" && !(tf.in_line() && tf.legacy) && (tf.v_anchor != "text" || tf.y.unwrap_or(0.0) < tf.v_space);
        }
        match block {
            Block::Para(p) => p.objects.iter().any(|o| {
                let a = match o {
                    Inline::Image(i) => i.anchor.as_ref(),
                    Inline::Shape(d) => d.anchor.as_ref(),
                    _ => None,
                };
                a.is_some_and(|a| a.wrap != Wrap::None && (a.y < a.dist[0] || !matches!(a.rel_y, AnchorRel::Column | AnchorRel::Paragraph)))
            }),
            Block::Table(t) => t.props.float.as_ref().is_some_and(|f| f.v_anchor != AnchorRel::Paragraph || f.y < f.dist[2]),
        }
    }

    /// The float of `block` placed before the text of the current page.
    fn raised(&self, block: u32) -> Option<&Raised> {
        self.raised.iter().map(|r| &r.0).find(|f| f.block == block as usize && f.page == self.out.pages.len())
    }

    /// Has the text of the page being started wrap around the floats anchored further down it.
    fn raise_floats(&mut self) {
        for f in self.raised.iter().map(|r| &r.0).filter(|f| f.page == self.out.pages.len()) {
            for e in &f.excl {
                if !self.excl.contains(e) {
                    self.excl.push(*e);
                }
            }
        }
    }

    /// Where to lay the page out again from now that `block` is placed, for the text above its
    /// float to wrap around it. `from` is where the page's text starts.
    fn raise(&mut self, block: usize, from: Option<&Restart>) -> Option<Restart> {
        let float = self.last_float.take().filter(|f| !f.excl.is_empty())?;
        if !self.pass_floats.iter().any(|f| f.block == block) {
            self.pass_floats.push(float.clone());
        }
        if let Some(k) = self.raised.iter().position(|(f, _)| f.block == block) {
            if float.page <= self.raised[k].0.page {
                return None;
            }
            // Wrapping pushed the anchor off the page.
            let (f, from) = self.raised.remove(k);
            self.pushed.push((block, f.page));
            return Some(from);
        }
        let from = from.filter(|r| r.at.pages <= float.page && r.block < block && !self.pushed.iter().any(|p| p.0 == block))?;
        let after = legacy(self.doc);
        let doc = self.doc;
        let above = self.out.pages[float.page - 1].items.iter().any(|it| {
            let Item::Para(pp) = it else { return false };
            let k = pp.path[0] as usize;
            if pp.story != Story::Body || k >= block || k < from.block || pp.lines.is_empty() || matches!(&doc.body[k], Block::Table(t) if t.props.float.is_some()) {
                return false;
            }
            let lines = &pp.layout.lines;
            let (first, last) = (&lines[pp.lines.start as usize], &lines[pp.lines.end as usize - 1]);
            let (top, bottom) = (pp.oy + first.top, pp.oy + last.top + last.height + if after { pp.layout.geom.after } else { 0.0 });
            float.excl.iter().any(|e| e.wrap_bottom() > top && e.y0 < bottom && (e.full || e.x0 < pp.x + pp.layout.width && e.x1 > pp.x))
                && TextFrame::of_block(doc, &doc.body[k], self.styles_have_frames).is_none()
        });
        above.then(|| {
            // The floats placed before this one, since where the page starts again,
            // stay where they were first put: the text above them was laid out
            // without this float, and Word doesn't move them for it. Without this a
            // first frame stands a line too low when the paragraph before it wraps
            // around a second frame (measured in Word, two frames in old modes;
            // from Word 2013 the earlier frame moves with the text).
            for f in self.pass_floats.iter().filter(|f| after && f.block >= from.block && f.block < block && f.page == float.page && f.excl.iter().all(|e| e.frame)) {
                if !self.raised.iter().any(|(r, _)| r.block == f.block) {
                    self.raised.push((f.clone(), from.clone()));
                }
            }
            self.raised.push((float, from.clone()));
            from.clone()
        })
    }

    /// Places the text frame made of body paragraphs `range` (see [`TextFrame`]): laid out at the
    /// frame's width, positioned against its anchors, with body text wrapping around it. It takes
    /// no space in the flow itself.
    fn place_frame(&mut self, eng: &mut Engine, range: std::ops::Range<usize>, tf: &TextFrame, counter: &mut Counter) {
        let doc = self.doc;
        let fr = self.frame();
        let mut items = Vec::new();
        let (width, h) = tf.layout(eng, doc, &doc.body[range.clone()], Story::Body, self.col_w, counter, None, None, &mut items);
        // Before Word 2013 an in-line shape in a frame is drawn too high: by where the frame's text
        // would be in the page's, and by where its paragraph is in the frame (measured in Word).
        if legacy(doc) {
            let up = self.y + self.pending_after;
            let tops: Vec<(Path, f32)> = items.iter().filter_map(|it| if let Item::Para(pp) = it { Some((pp.path.clone(), pp.oy)) } else { None }).collect();
            for it in &mut items {
                if let Item::Shape { drawing, src: Some(src), .. } = it
                    && drawing.anchor.is_none()
                    && (drawing.is_dml_shape() || drawing.is_vml_shape())
                {
                    let top = tops.iter().find(|t| t.0 == src.path).map_or(0.0, |t| t.1);
                    *it = offset(it, 0.0, -up - top);
                }
            }
        }
        self.place_frame_items(eng, fr, tf, width, h, items, range)
    }

    /// Places a frame's laid-out `items` (`width` by `h`, page-relative to the frame's anchor).
    fn place_frame_items(&mut self, eng: &mut Engine, fr: Frame, tf: &TextFrame, width: f32, h: f32, items: Vec<Item>, range: std::ops::Range<usize>) {
        // One in line that doesn't fit below the text goes on to the next page or column, taking
        // the text along (measured in Word).
        let top = self.y + self.pending_after;
        if tf.in_line() && !self.at_top && top + h > self.bottom + EPS && h <= self.bottom - self.top + EPS {
            self.advance(eng, false);
        }
        // Before Word 2013 one in line starts below frames nothing goes beside, and below another in
        // line with that one's space, which text ignores (measured in Word).
        let mut flow_y = if self.at_top { self.y } else { self.y + self.pending_after };
        let in_line = tf.in_line() && tf.legacy;
        while in_line
            && let Some(e) = self.excl.iter().find(|e| e.full && e.y0 <= flow_y && flow_y < e.y1 && e.x0 < self.col_x + self.col_w && self.col_x < e.x1)
        {
            flow_y = e.y1;
        }
        if in_line
            && let Some((page, [top, bottom], space)) = self.line_frame
            && page == self.out.pages.len()
            && (top - EPS..bottom + EPS).contains(&flow_y)
        {
            flow_y = bottom + space;
        }
        let raised = self.raised(range.start as u32).map(|f| f.at);
        let (x, y) = raised.unwrap_or_else(|| tf.position(width, h, &fr, (self.col_x, self.col_w), flow_y));
        self.frames_bottom = self.frames_bottom.max(y + h);
        let (reach_l, reach_r) = frame_reach(&items, width);
        let tops: Vec<(Path, f32)> = items.iter().filter_map(|it| if let Item::Para(pp) = it { Some((pp.path.clone(), pp.oy)) } else { None }).collect();
        for mut it in items {
            let (mut dx, mut dy) = (x, y);
            // Objects anchored in the frame go by it as if it were the page. Before Word 2013 they
            // go by the page, and those placed by their paragraph miss how far the frame's text is
            // down the page's and their paragraph down the frame (measured in Word).
            if let Item::Image { src: Some(s), .. } | Item::Shape { src: Some(s), .. } = &it
                && let Some(a) = frame_anchor(&self.doc.body[range.clone()], s)
            {
                let set = &self.doc.settings;
                if !set.no_compat_mode && set.compat_mode >= 15 {
                    dy += if a.rel_y == AnchorRel::Margin && a.align_y.is_none() { fr.mt } else { 0.0 };
                } else {
                    match a.rel_x {
                        _ if a.align_x.is_some() => {}
                        AnchorRel::Page => dx = 0.0,
                        AnchorRel::Margin => dx = fr.ml,
                        _ => {}
                    }
                    match a.rel_y {
                        _ if a.align_y.is_some() => {}
                        AnchorRel::Page => dy = 0.0,
                        AnchorRel::Margin => dy = fr.mt,
                        AnchorRel::Paragraph | AnchorRel::Line => dy -= flow_y + tops.iter().find(|t| t.0 == s.path).map_or(0.0, |t| t.1),
                        _ => {}
                    }
                }
            }
            match &mut it {
                Item::Para(pp) => pp.path[0] += range.start as u32,
                Item::Image { src: Some(s), .. } | Item::Shape { src: Some(s), .. } => s.path[0] += range.start as u32,
                _ => {}
            }
            self.push(offset(&it, dx, dy));
        }
        if tf.wrap != "none" {
            let excl = Excl {
                x0: x - tf.h_space - reach_l,
                y0: y - tf.v_space,
                x1: x + width + tf.h_space + reach_r,
                y1: y + h + tf.v_space,
                full: tf.wrap == "notBeside",
                side: WrapSide::BothSides,
                poly: false,
                out: 0.0,
                drawn: false, frame: true,
            };
            if in_line {
                self.excl.push(Excl { y0: y, y1: y + h, ..excl });
                self.line_frame = Some((self.out.pages.len(), [y, y + h], tf.v_space));
            } else {
                self.wrap_around(range.start as u32, (x, y), excl);
            }
        }
        self.at_top = false;
    }

    /// Has text wrap around `excl`, a frame or floating table of `block` placed `at`.
    fn wrap_around(&mut self, block: u32, at: (f32, f32), excl: Excl) {
        if self.raised(block).is_none() {
            self.excl.push(excl);
        }
        self.last_float.get_or_insert(Raised { block: block as usize, page: self.out.pages.len(), at, excl: vec![excl], items: Vec::new(), placed: Vec::new() });
    }

    /// The last page of a section in columns: its notes aren't drawn until the
    /// section ends, so their area, and what goes on to a page after it, come
    /// from the notes in hand.
    fn note_last_page(&mut self, eng: &mut Engine) -> (NotePage, f32) {
        let text_end = self.max_y.max(self.y + self.pending_after);
        let mut page = NotePage { text_end, bottom: self.bottom, ids: self.footnotes.clone(), ..Default::default() };
        if self.note_columns().is_none() || (self.footnotes.is_empty() && self.footnote_cont.is_empty() && self.footnote_defer.is_empty()) {
            return (page, 0.0);
        }
        let whole = self.note_area_h(eng, &self.footnote_cont.clone(), &self.footnotes.clone(), None).unwrap_or(0.0);
        page.whole = whole;
        page.actual = whole;
        // Notes too long for the room below the text run on: keep room for
        // what goes on, on the page after.
        let room = (self.bottom - text_end).max(0.0);
        let carried = if whole > room + EPS {
            let (_, _, cols) = self.note_columns().unwrap();
            let stream = self.note_stream(eng, &self.footnote_cont.clone(), &self.footnotes.clone(), None, cols[0].1);
            let (sep_h, _) = self.footnote_separator(eng, cols[0].1, false, None);
            let (splits, used) = stream.filled(cols.len(), (room - sep_h).max(0.0));
            page.actual = sep_h + splits.windows(2).map(|p| stream.height(p[0], p[1])).fold(0.0f32, f32::max);
            page.split = used < stream.units.len();
            if let Some(&last) = self.footnotes.last() {
                let head_h = self.footnote_heights(eng, last, self.footnotes[..self.footnotes.len() - 1].last().copied()).1;
                page.head = self.note_area_h(eng, &self.footnote_cont.clone(), &self.footnotes.clone(), Some(head_h)).unwrap_or(0.0);
            }
            let rest = stream.rest(used);
            self.note_area_h(eng, &rest, &self.footnote_defer.clone(), None).unwrap_or(0.0)
        } else if !self.footnote_defer.is_empty() {
            self.note_area_h(eng, &[], &self.footnote_defer.clone(), None).unwrap_or(0.0)
        } else {
            0.0
        };
        (page, carried)
    }

    /// Places a section in columns with footnotes, settling each page before
    /// going on to the next: a checkpoint at the top of the page, the page
    /// placed until its note area stops changing, then kept. Word shortens
    /// every column of text for the one area under them, whichever column
    /// refers to the notes, so a reference in a later column moves text in
    /// the first; settling page by page keeps one difficult page from
    /// changing the rule for the others, and places each page only a few
    /// times however long the section is.
    fn place_note_columns(&mut self, eng: &mut Engine, range: std::ops::Range<usize>, counter: &mut Counter) {
        // A float that reaches above its anchor has the page laid out again
        // from before it, which settling one page at a time cannot do.
        if self.doc.body[range.clone()].iter().any(|b| self.may_rise(b)) {
            self.place_note_columns_whole(eng, range, counter);
            return;
        }
        let first_page = self.out.pages.len().saturating_sub(1);
        let mut settled = self.note_reserve.clone();
        let mut predicted = settled.get(first_page).copied().unwrap_or(0.0).max(self.footnote_h);
        settled.truncate(first_page);
        let mut start = Restart { block: range.start, col: self.col, carry: self.carry.clone(), above_after: self.above_after, open_box: self.open_box.clone(), at: self.checkpoint(counter) };
        let mut cont: Option<ParaCont> = None;
        let mut block = range.start;
        while block < range.end || cont.is_some() {
            let unit_page = self.out.pages.len() - 1;
            let unit_pages = self.out.pages.len();
            let mut trial = vec![predicted];
            let mut caps: Vec<Option<f32>> = vec![None];
            let mut rejecting = false;
            let mut seen: Vec<Vec<f32>> = Vec::new();
            let mut prev: Option<(Vec<f32>, Vec<NotePage>)> = None;
            // Splitting the last note to fill the area, searched between the
            // smallest area holding its head and the area holding it whole:
            // (low, high, best cap so far, the reference, reserve if rejected).
            let mut search: Option<(f32, f32, Option<f32>, u32, f32)> = None;
            // The trial that kept the most references on the page, for when
            // settling converges to a page that lost one of them.
            let mut on_trial: Option<NotePage> = None;
            let mut end_block = block;
            let mut end_cont: Option<ParaCont> = None;
            let mut last_area = predicted;
            for attempt in 0..24 {
                self.raised.retain(|r| r.0.block < block || r.0.page < unit_pages);
                self.pushed.retain(|p| p.0 < block || p.0 >= range.end || p.1 < unit_pages);
                self.start_from(&start, counter);
                self.note_reserve = settled.clone();
                self.note_reserve.extend_from_slice(&trial);
                self.note_cap = vec![None; unit_page];
                self.note_cap.extend_from_slice(&caps);
                self.note_areas = vec![NotePage::default(); unit_page];
                self.note_trial = true;
                self.note_reject = rejecting;
                self.note_stop = Some(unit_pages);
                self.note_cont = None;
                self.note_chain_used = false;
                self.note_table_used = false;
                self.last_float = None;
                self.footnote_h = self.footnote_h.max(trial[0]);
                let eff0 = self.footnote_h;
                let mut next_block = match &cont {
                    Some(c) => {
                        self.place_para_cont(eng, c, counter);
                        if self.note_cont.is_none() && self.out.pages.len() <= unit_pages && !self.stopped_early {
                            self.place_range(eng, c.after..range.end, counter)
                        } else {
                            c.after
                        }
                    }
                    None => self.place_range(eng, block..range.end, counter),
                };
                let captured = self.note_cont.take();
                if let Some(c) = &captured {
                    next_block = c.after;
                }
                let end_pages = self.out.pages.len();
                let final_page = next_block >= range.end && captured.is_none();
                // A table or frame can carry the unit over several pages; they
                // settle together. Otherwise the unit is the one page, stopped
                // at the top of the next.
                let unit_count = if final_page || self.stopped_early {
                    end_pages - unit_page
                } else {
                    (end_pages - 1).saturating_sub(unit_page).max(1)
                };
                let mut areas: Vec<NotePage> = (0..unit_count).map(|k| self.note_areas.get(unit_page + k).cloned().unwrap_or_default()).collect();
                let mut carried = 0.0;
                if final_page && !self.stopped_early {
                    let (last, car) = self.note_last_page(eng);
                    areas[unit_count - 1] = last;
                    carried = car;
                }
                let reserves: Vec<f32> = (0..unit_count).map(|k| if k == 0 { eff0 } else { trial.get(k).copied().unwrap_or(0.0) }).collect();
                end_block = next_block;
                end_cont = captured;
                last_area = areas.last().map_or(predicted, |a| a.actual);
                let record = |settled: &mut Vec<f32>| {
                    settled.resize(unit_page, 0.0);
                    for k in 0..unit_count {
                        if settled.len() <= unit_page + k {
                            settled.push(areas[k].actual);
                        } else {
                            settled[unit_page + k] = areas[k].actual;
                        }
                    }
                    if carried > 0.0 {
                        settled.resize(unit_page + unit_count + 1, 0.0);
                        settled[unit_page + unit_count] = settled[unit_page + unit_count].max(carried);
                    }
                };
                // Settled when the text fits above the area as drawn and the
                // area is the one kept free for it. A whole area larger than
                // the one kept free is settled too, when the text fits above
                // it: every column's last line fits above the larger area,
                // and the next line did not fit above the area as it stood
                // when it was tried, which was no larger, so placing the page
                // again with the larger area kept free would not move a line.
                // (Not with a keep-with-next chain or a table, whose placing
                // goes by the area in other ways.)
                let settled_all = (0..unit_count).all(|k| {
                    let a = &areas[k];
                    let fits = a.actual <= EPS || a.text_end <= a.bottom - a.actual + EPS;
                    // A note splitting to fill the room below overfilled text
                    // is not settled: keeping the whole area free may shorten
                    // the text and hold the note whole, as Word does. Only a
                    // capped split, a rejected reference, or the section's
                    // last page settles split.
                    (a.actual - reserves[k]).abs() <= EPS
                            && (!a.split || caps.get(k).copied().flatten().is_some() || rejecting || final_page && k + 1 == unit_count)
                        || fits && caps.get(k).copied().flatten().is_none() && !rejecting && !a.split && a.actual > reserves[k]
                            && !self.note_chain_used && !self.note_table_used
                });
                // Search caps stay on the 1/4096 pt grid heights are whole
                // numbers of. A note too long for the page itself: keeping room for it
                // whole is impossible, so Word keeps its reference and
                // splits it, filling the largest area that keeps the
                // reference, as when keeping it whole pushes the reference
                // off. Search that area between the head and the page.
                if search.is_none() && !rejecting && !final_page && attempt < 23
                    && areas[0].split && areas[0].head > 0.0
                    && let Some(ref_id) = areas[0].over_ref
                {
                    let room = areas[0].bottom - self.top;
                    let lo = areas[0].head;
                    let hi = areas[0].whole.min(room);
                    if areas[0].whole > room + EPS && lo < hi - EPS {
                        search = Some((lo, hi, None, ref_id, areas[0].actual));
                        let mid = ((lo + hi) * 2048.0).round() / 4096.0;
                        trial = vec![mid];
                        caps = vec![Some(mid)];
                        prev = Some((reserves, areas));
                        continue;
                    }
                }
                if settled_all && search.is_none() && !rejecting && !final_page && attempt < 23
                    && let Some(on) = &on_trial
                    && let Some(ref_id) = on.ids.iter().find(|id| !areas[0].ids.contains(id)).copied()
                {
                    // Settling converged to a page without a reference an
                    // earlier trial kept: keeping room for its note whole
                    // pushed it off, but Word keeps it and splits the note
                    // to fill the largest area that keeps it, unless even
                    // the head does not fit there.
                    let lo = on.head.max(areas[0].actual.min(on.whole));
                    let hi = if on.bottom > 0.0 { on.whole.min(on.bottom - self.top) } else { on.whole };
                    if on.head > 0.0 && lo < hi - EPS {
                        search = Some((lo, hi, None, ref_id, areas[0].actual));
                        let mid = ((lo + hi) * 2048.0).round() / 4096.0;
                        trial = vec![mid];
                        caps = vec![Some(mid)];
                        prev = Some((reserves, areas));
                        continue;
                    }
                }
                if settled_all || self.stopped_early || rejecting || attempt == 23 {
                    record(&mut settled);
                    break;
                }
                if let Some((lo, hi, best, ref_id, reject_reserve)) = search {
                    // The trial just placed had the area capped: did the
                    // reference stay, its note splitting to fill the cap, with
                    // at least the head of the note in the area?
                    let cap = caps[0].unwrap_or(trial[0]);
                    let a = &areas[0];
                    let ok = a.ids.contains(&ref_id) && a.started.contains(&ref_id) && a.split
                        && a.text_end <= a.bottom - a.actual + EPS;
                    let (mut lo, mut hi, mut best) = (lo, hi, best);
                    if ok {
                        lo = cap;
                        best = Some(cap);
                    } else {
                        hi = cap;
                    }
                    if hi - lo <= 4.0 {
                        match best {
                            Some(best_cap) if ok && (best_cap - cap).abs() <= EPS && (a.actual - cap).abs() > EPS => {
                                // The notes fill less than the cap: settle at
                                // the area they fill, so the separator stands
                                // where Word's does, at the foot of the notes.
                                trial = vec![a.actual];
                                caps = vec![Some(a.actual)];
                                search = Some((a.actual, a.actual, best, ref_id, reject_reserve));
                            }
                            Some(best_cap) if ok && (best_cap - cap).abs() <= EPS => {
                                record(&mut settled);
                                break;
                            }
                            Some(best_cap) => {
                                trial = vec![best_cap];
                                caps = vec![Some(best_cap)];
                                search = Some((lo, hi, best, ref_id, reject_reserve));
                            }
                            None => {
                                // Even the head of the note does not fit in an
                                // area that keeps its reference: the reference
                                // goes on whole, as Word does then.
                                search = None;
                                rejecting = true;
                                caps = vec![None];
                                trial = vec![reject_reserve];
                            }
                        }
                    } else {
                        let mid = ((lo + hi) * 2048.0).round() / 4096.0;
                        search = Some((lo, hi, best, ref_id, reject_reserve));
                        trial = vec![mid];
                        caps = vec![Some(mid)];
                    }
                    prev = Some((reserves, areas));
                    continue;
                }
                // No more room is kept than the page holds: a longer note
                // runs over to the next page.
                let next_reserves: Vec<f32> = areas.iter().map(|a| {
                    if a.bottom > 0.0 { a.whole.min((a.bottom - self.top).max(0.0)) } else { a.whole }
                }).collect();
                let repeats = seen.iter().any(|old| {
                    old.len() == next_reserves.len() && old.iter().zip(&next_reserves).all(|(x, y)| (x - y).abs() <= EPS)
                });
                if repeats && !final_page {
                    // The area goes back and forth: keeping room for the last
                    // note whole pushes its reference off the page, and
                    // without that room the reference stays and the area
                    // grows. Word keeps the reference and splits the note,
                    // filling the largest area that keeps it (measured in
                    // the note-columns prints: the area as drawn is between
                    // the smallest holding the head of the last note and the
                    // one holding it whole, and nearer the latter), unless
                    // even the head does not fit there, when the reference
                    // goes on whole.
                    let prev_areas = prev.as_ref().map_or_else(|| areas.clone(), |p| p.1.clone());
                    let (on, off) = if areas[0].whole >= prev_areas[0].whole {
                        (&areas[0], &prev_areas[0])
                    } else {
                        (&prev_areas[0], &areas[0])
                    };
                    let ref_id = on.ids.iter().find(|id| !off.ids.contains(id)).copied();
                    let lo = on.head.max(off.actual.min(on.whole));
                    let hi = if on.bottom > 0.0 { on.whole.min(on.bottom - self.top) } else { on.whole };
                    if let Some(ref_id) = ref_id.filter(|_| on.head > 0.0 && lo < hi - EPS) {
                        search = Some((lo, hi, None, ref_id, off.actual));
                        let mid = ((lo + hi) * 2048.0).round() / 4096.0;
                        trial = vec![mid];
                        caps = vec![Some(mid)];
                    } else {
                        rejecting = true;
                        caps = vec![None];
                        trial = vec![off.actual];
                    }
                    prev = Some((reserves, areas));
                    continue;
                }
                if repeats {
                    rejecting = true;
                    caps = vec![None; unit_count];
                    trial = (0..unit_count).map(|k| reserves[k].min(next_reserves[k])).collect();
                    prev = Some((reserves, areas));
                    continue;
                }
                if on_trial.as_ref().is_none_or(|on| areas[0].ids.len() > on.ids.len()) {
                    on_trial = Some(areas[0].clone());
                }
                seen.push(reserves.clone());
                prev = Some((reserves, areas));
                trial = next_reserves;
                caps = vec![None; trial.len()];
            }
            self.note_stop = None;
            self.note_trial = false;
            self.note_reject = false;
            self.note_cap = Vec::new();
            if self.stopped_early {
                break;
            }
            // The next page starts with this page's area as its guess, or
            // with the area of the notes going on to it, whichever is more.
            predicted = if self.footnote_cont.is_empty() { last_area } else { self.footnote_h };
            start = Restart { block: end_block, col: self.col, carry: self.carry.clone(), above_after: self.above_after, open_box: self.open_box.clone(), at: self.checkpoint(counter) };
            block = end_block;
            cont = end_cont;
        }
        self.note_reserve = settled;
        self.note_trial = false;
        self.note_reject = false;
        self.note_stop = None;
        self.note_cap = Vec::new();
        self.note_cont = None;
        // The reserve stays for a page of notes going on after the section; a
        // later section in columns places its own trials over it.
    }

    /// Places a section in columns with footnotes by placing the whole
    /// section again with the note area each page turned out to need kept
    /// free in every column, until the areas stop changing. Only for a
    /// section with a float that reaches above its anchor, which settling
    /// page by page cannot place.
    fn place_note_columns_whole(&mut self, eng: &mut Engine, range: std::ops::Range<usize>, counter: &mut Counter) {
        let start = Restart { block: range.start, col: self.col, carry: self.carry.clone(), above_after: self.above_after, open_box: self.open_box.clone(), at: self.checkpoint(counter) };
        let first_page = self.out.pages.len().saturating_sub(1);
        let mut reserve: Vec<f32> = Vec::new();
        let mut seen: Vec<Vec<f32>> = Vec::new();
        let mut rejecting = false;
        for _ in 0..16 {
            self.raised.retain(|r| r.0.block < range.start || r.0.page <= first_page);
            self.pushed.retain(|p| p.0 < range.start || p.0 >= range.end || p.1 <= first_page);
            self.start_from(&start, counter);
            self.note_reserve = reserve.clone();
            self.note_cap = Vec::new();
            self.note_areas = Vec::new();
            self.note_trial = true;
            self.note_reject = rejecting;
            if let Some(&kept) = reserve.get(first_page) {
                self.footnote_h = self.footnote_h.max(kept);
            }
            self.place_range(eng, range.clone(), counter);
            let mut areas: Vec<f32> = self.note_areas.iter().map(|a| a.whole).collect();
            areas.resize(self.out.pages.len(), 0.0);
            let (last, carried) = self.note_last_page(eng);
            if self.out.pages.len() > 0 {
                areas[self.out.pages.len() - 1] = last.whole;
            }
            if carried > 0.0 {
                areas.resize(self.out.pages.len() + 1, 0.0);
                let page = self.out.pages.len();
                areas[page] = areas[page].max(carried);
            }
            let same = areas.len() == reserve.len() && areas.iter().zip(&reserve).all(|(a, b)| (a - b).abs() <= EPS);
            if same || self.stopped_early || rejecting {
                reserve = areas;
                break;
            }
            if seen.iter().any(|old| old.len() == areas.len() && old.iter().zip(&areas).all(|(a, b)| (a - b).abs() <= EPS)) {
                // The areas go back and forth: a reference that only fits on the page
                // without its note, because keeping room for the note pushes the
                // reference off. Word keeps the smaller area and sends that reference
                // on with its note whole (measured in the note-columns prints), so
                // place the section once more with the smaller areas, refusing a
                // reference whose note would rise into an earlier column's text.
                let mut kept = reserve.clone();
                kept.resize(areas.len(), 0.0);
                for (k, area) in areas.iter().enumerate() {
                    kept[k] = if k < reserve.len() { kept[k].min(*area) } else { *area };
                }
                reserve = kept;
                rejecting = true;
                continue;
            }
            seen.push(reserve.clone());
            reserve = areas;
        }
        self.note_reserve = reserve;
        self.note_trial = false;
        self.note_reject = false;
    }

    /// Places a multi-column section that ends at a continuous break with the columns of its last
    /// page balanced (measured in Word).
    fn place_balanced(&mut self, eng: &mut Engine, range: std::ops::Range<usize>, counter: &mut Counter) {
        self.filled = (0.0, 0.0);
        let start = Restart { block: range.start, col: self.col, carry: self.carry.clone(), above_after: self.above_after, open_box: self.open_box.clone(), at: self.checkpoint(counter) };
        self.balancing = true;
        self.place_range(eng, range.clone(), counter);
        let page = self.out.pages.len();
        if self.cols.len() < 2 || self.stopped_early || self.next_continuous && self.notes_end_page() {
            return;
        }
        if page == start.at.pages {
            self.balance_page(eng, &start, range.end, page, counter);
        } else if let Some(from) = self.page_start.take()
            && self.sect.v_align().is_none_or(|v| v == "top")
        {
            self.balance_page(eng, &from, range.end, page, counter);
        }
    }

    /// Places the blocks from `from` to `end`, which end on `page`, again with that page's columns
    /// balanced: the shortest height that keeps them on it.
    fn balance_page(&mut self, eng: &mut Engine, from: &Restart, end: usize, page: usize, counter: &mut Counter) {
        // Goes back, with the floats of the pages and sections before.
        let restart = |s: &mut Self, counter: &mut Counter| {
            s.raised.retain(|r| r.0.block < from.block || r.0.page < page);
            s.pushed.retain(|p| p.0 < from.block || p.0 >= end || p.1 < page);
            s.start_from(from, counter);
            if from.at.pages == page {
                s.begin_balanced();
            }
        };
        if self.out.pages.len() != page {
            restart(self, counter);
            self.place_range(eng, from.block..end, counter);
        }
        let full_bottom = if from.at.pages == page { from.at.bottom } else { self.bottom };
        let top = if from.at.pages == page { from.at.region_top } else { self.region_top };
        // In Word 2013+ the notes are balanced separately at the page bottom.
        // The full-height pass established which references fit; the trial
        // heights below constrain only body text, not its shared note area.
        let apart = self.doc.settings.compat_mode >= 15 && !self.footnotes_beneath_text
            && !self.note_split && self.footnote_cont.is_empty() && self.footnote_defer.is_empty()
            && !self.footnotes.is_empty() && (from.block..end).all(|i| matches!(self.doc.body[i], Block::Para(_)));
        let (notes, notes_h) = if apart { (self.footnotes.clone(), self.footnote_h) } else { (Vec::new(), 0.0) };
        let (mut lo, mut hi) = (0.0f32, (full_bottom - self.footnote_h - top).max(1.0));
        // Before Word 2013 the columns are at least as high as if all spacing were spread over them
        // evenly, and what follows starts there, whatever the last space after, unless there are
        // column breaks (measured in Word).
        let breaks = |b: &Block| matches!(b, Block::Para(p) if p.text.contains(COLUMN_BREAK));
        let ours = |it: &Item| matches!(it, Item::Para(p) if p.path.first().is_some_and(|&b| (from.block..end).contains(&(b as usize))));
        // The room its lines leave for floats, which isn't theirs.
        let gaps = |p: &Page| -> f32 { p.items.iter().map(|it| if let Item::Para(p) = it && ours(it) { p.layout.lines[p.lines.start as usize..p.lines.end as usize].iter().map(|l| l.gap).sum() } else { 0.0 }).sum() };
        let spread = |s: &mut Self| {
            s.fill_column();
            let lines = |it: &Item| match it {
                Item::Para(p) if ours(it) && (p.path[0] as usize + 1 < end || !p.layout.shaped.text.is_empty()) => p.lines.len(),
                _ => 0,
            };
            let lines: usize = s.out.pages.last().map_or(0, |p| p.items.iter().map(lines).sum());
            (s.filled.0 - s.out.pages.last().map_or(0.0, &gaps)) / lines.clamp(1, s.cols.len()) as f32
        };
        let old = legacy(self.doc) && self.footnotes.is_empty() && !self.doc.body[from.block..end].iter().any(breaks);
        let even = old.then(|| spread(self));
        let mut even = even.filter(|&h| h < hi);
        let mut place = |s: &mut Self, height: f32| {
            s.balanced = Some(Balance { page, height, placed: 0.0, notes: notes.clone(), notes_h });
            restart(s, counter);
            s.place_range(eng, from.block..end, counter);
            s.out.pages.len() == page && !s.overflowed && !s.runs_over()
        };
        // Columns of other widths are filled by what goes in each at the least height.
        if even.is_some() && self.cols.iter().any(|c| (c.1 - self.cols[0].1).abs() > 1.0) {
            let (mut low, mut high) = (0.0, hi);
            for _ in 0..10 {
                let mid = (low + high) / 2.0;
                if place(self, mid) { high = mid } else { low = mid }
            }
            place(self, high);
            even = Some(spread(self)).filter(|&h| h < hi);
        }
        // Where the text doesn't fit so, the columns grow by the average height of the lines that did until it
        // does (measured in Word).
        let (mut tried, mut placed) = (even, false);
        while let Some(h) = tried {
            if place(self, h) {
                even = even.filter(|&e| e == h);
                (lo, hi, placed) = (h, h, true);
                break;
            }
            let height = self.balanced.as_ref().map_or(0.0, |b| b.placed) - gaps(&self.out.pages[page - 1]);
            let lines: usize = self.out.pages[page - 1].items.iter().map(|it| if let Item::Para(p) = it && ours(it) { p.lines.len() } else { 0 }).sum();
            tried = Some(h + (height / lines.max(1) as f32).max(1.0)).filter(|&h| h < hi);
        }
        for _ in 0..11 {
            if lo == hi {
                break;
            }
            let mid = (lo + hi) / 2.0;
            if place(self, mid) { hi = mid } else { lo = mid }
        }
        if !placed {
            place(self, hi);
        }
        self.balanced = None;
        self.balance = None;
        self.bottom = full_bottom;
        self.max_y = self.max_y.max(self.y);
        if let Some(h) = even {
            let above = if from.at.pages == page { from.at.max_y } else { 0.0 };
            self.max_y = above.max(self.filled.1).max(self.y).max(snap_points(self.region_top + h));
            self.pending_after = 0.0;
        }
    }

    /// Moves the page's text down for a section centred or bottom-aligned on its pages
    /// (`w:vAlign`). Pages with notes stay as they are.
    fn valign_page(&mut self) {
        if self.pageless_w.is_some() || self.footnote_h > 0.0 || self.out.pages.is_empty() {
            return;
        }
        // The text ends below the last paragraph's space after, empty or not, but for an empty one
        // that only ends the section. Floating objects count down to their own bottom, wherever they
        // are and however text wraps around them (measured in Word).
        let doc = self.doc;
        let page_no = self.page_no();
        let content_bottom = self
            .out
            .pages
            .last()
            .into_iter()
            .flat_map(|p| &p.items)
            .filter_map(|it| match it {
                Item::Para(pp) if pp.story == Story::Body && pp.path.len() == 1 && !pp.lines.is_empty() => {
                    let mark = pp.layout.shaped.text.is_empty() && matches!(&doc.body[pp.path[0] as usize], Block::Para(p) if p.section.is_some());
                    let lines = &pp.layout.lines;
                    let l = &lines[pp.lines.end as usize - 1];
                    let after = if pp.lines.end as usize == lines.len() { pp.layout.geom.after } else { 0.0 };
                    (!mark).then_some(pp.oy + l.top + l.height + after)
                }
                _ => None,
            })
            .chain(self.out.tables.iter().filter(|t| t.page == page_no).map(|t| t.bottom))
            .chain(self.placed_floats.iter().map(|f| f.y1))
            .fold(self.frames_bottom, f32::max);
        let free = self.bottom - content_bottom;
        // The section the page belongs to (a next-page break has already begun the next one).
        let si = self.out.pages.last().map_or(0, |p| p.section) as usize;
        let sect = self.doc.sections().get(si).map(|s| s.1.clone()).unwrap_or_else(|| self.sect.clone());
        let dy = match sect.v_align() {
            Some("center") => free / 2.0,
            Some("bottom") => free,
            Some("both") => {
                // Justified: the free space shared between the paragraphs, empty ones
                // included (measured in Word: a page of text, empty, text, text spreads
                // over three gaps, not two).
                let page = self.page();
                let counts = |it: &Item| match it {
                    Item::Para(pp) if pp.story == Story::Body && pp.path.len() == 1 => {
                        // The empty paragraph that only ends the section is not a gap.
                        !(pp.layout.shaped.text.is_empty() && matches!(&doc.body[pp.path[0] as usize], Block::Para(p) if p.section.is_some()))
                    }
                    Item::Para(pp) => pp.story == Story::Body && !pp.layout.shaped.text.is_empty(),
                    _ => false,
                };
                let mut paths: Vec<&[u32]> = Vec::new();
                for it in &page.items {
                    if counts(it) {
                        let Item::Para(pp) = it else { unreachable!() };
                        if !paths.contains(&&pp.path[..]) {
                            paths.push(&pp.path);
                        }
                    }
                }
                let n = paths.len();
                if n < 2 || free <= 0.0 {
                    return;
                }
                let step = free / (n - 1) as f32;
                page.items = page
                    .items
                    .iter()
                    .map(|it| match it {
                        Item::Para(pp) if counts(it) => {
                            let k = paths.iter().position(|p| *p == &pp.path[..]).unwrap_or(0);
                            offset(it, 0.0, step * k as f32)
                        }
                        _ => it.clone(),
                    })
                    .collect();
                return;
            }
            _ => return,
        };
        if dy <= 0.0 {
            return;
        }
        let page = self.page();
        page.items = page.items.iter().map(|it| offset(it, 0.0, dy)).collect();
    }

    /// The pages so far and the items on the last one.
    fn placed(&self) -> (usize, usize) {
        (self.out.pages.len(), self.out.pages.last().map_or(0, |p| p.items.len()))
    }

    fn new_page(&mut self, eng: &mut Engine, explicit: bool) {
        // A continuous section none of which fit on the page it was to go on on starts on this one:
        // it's its first page and has its number (measured in Word).
        if self.section_from == self.placed() && self.pageless_w.is_none() {
            self.page_in_section = 0;
            self.next_number = self.sect.page_num_start.unwrap_or(self.next_number);
        }
        self.chain = None;
        self.start_page(eng, explicit, None);
    }

    fn start_page(&mut self, eng: &mut Engine, explicit: bool, blank_number: Option<u32>) {
        if let Some(pw) = self.pageless_w {
            if !self.out.pages.is_empty() {
                return;
            }
            let w = pw.max(360.0);
            let ml = 54.0_f32.min(w * 0.1);
            let page = Page {
                w,
                h: 100_000_000.0,
                number: 1,
                section: self.section_index,
                margin_left: ml,
                margin_right: ml,
                margin_top: 36.0,
                margin_bottom: 36.0,
                body: (36.0, 100_000_000.0 - 36.0),
                ..Default::default()
            };
            self.out.pages.push(page);
            self.set_columns();
            self.top = 36.0;
            self.bottom = 100_000_000.0;
            self.y = 36.0;
            self.region_top = 36.0;
            self.max_y = 36.0;
            self.at_top = true;
            self.explicit_top = explicit;
            self.after_pg_brk = false;
            self.carry = None;
            self.pending_after = 0.0;
            self.prev = None;
            self.footnote_h = 0.0;
            self.excl.clear();
            self.rooms.clear();
            self.placed_floats.clear();
            if let Some(ln) = self.sect.line_numbers {
                self.line_num = ln.start.max(1);
            }
            return;
        }
        self.finish_column_seps();
        if !self.notes_done {
            self.finish_footnotes(eng);
        }
        self.valign_page();
        if let Some(number) = blank_number
            && let Some(prev) = self.out.pages.last()
        {
            // Keep the preceding paper size without consuming the new section's title page.
            let blank = Page { w: prev.w, h: prev.h, section: prev.section, landscape: prev.landscape, number, ..Default::default() };
            self.blanks.push(self.out.pages.len());
            self.out.pages.push(blank);
        }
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
        let (ml, mr, mt, mb) = s.effective_margins(even, self.doc.settings.mirror_margins, self.doc.settings.gutter_at_top);
        let text_w = pt(s.page_w - ml - mr);
        let mut top = snap_points(pt(mt));
        let mut bottom = top + snap_points(pt(s.page_h - mt - mb));
        let mut page = Page {
            w,
            h,
            number,
            section: self.section_index,
            landscape: s.landscape,
            margin_left: pt(ml),
            margin_right: pt(mr),
            margin_top: pt(mt),
            margin_bottom: pt(mb),
            header,
            footer,
            ..Default::default()
        };
        // Headers and footers push the body in when they outgrow the margins; floating tables and
        // wrapped objects inside them sit at their anchor, and body text goes around those too,
        // even around ones behind it (measured in Word).
        let mut hf_excl = (Vec::new(), Vec::new());
        let hf_frame = |oy: f32, body: (f32, f32)| Frame { w, h, ml: pt(ml), mr: pt(mr), mt: pt(mt), mb: pt(mb), body, ox: pt(ml), oy, grid: crate::DocGrid::default(), text_frame: None, frame_h_space: 0.0, column: None, even, grid_x: 0.0, grid_y: 0.0 };
        let mut hf_h = |eng: &mut Engine, idx: Option<u32>, is_footer: bool| -> f32 {
            let Some(i) = idx else { return 0.0 };
            let Some(hf) = self.doc.header_footers.get(i as usize) else { return 0.0 };
            let mut tmp = Vec::new();
            let probe_info = crate::fields::PageInfo { page: if self.sect.page_num_format == NumberFormatKind::None { crate::fields::UNPRINTABLE } else { "1" }, chapter: "", num_pages: "1", page_num: 1, total_pages: 1, section: 1, section_pages: 1, page_idx: 0 };
            let wraps = |p: &Paragraph, outside: bool| {
                let anchors = p.objects.iter().filter_map(|o| match o {
                    Inline::Image(i) => i.anchor.as_ref(),
                    Inline::Shape(d) => d.anchor.as_ref(),
                    _ => None,
                });
                anchors.into_iter().any(|a| a.wrap != Wrap::None && !(outside && in_cell(self.doc, a)))
            };
            let floats = hf.blocks.iter().any(|b| match b {
                Block::Table(t) => t.props.float.is_some() || t.rows.iter().flat_map(|r| &r.cells).flat_map(|c| &c.blocks).filter_map(|b| b.as_para()).any(|p| wraps(p, true)),
                Block::Para(p) => wraps(p, false) || TextFrame::of(self.doc, p, true).is_some(),
            });
            if !floats {
                return layout_hf(eng, self.doc, &s, i, text_w, &probe_info, None, &mut tmp, None);
            }
            // What's placed by the margins goes by where the header or footer pushes them. From Word
            // 2013 on a footer is laid out from the bottom margin, so that what's wrapped there can
            // push its text on, and again from where that pushes the margin (measured in Word).
            let mut body = (pt(mt), h - pt(mb));
            let mut fr = hf_frame(if is_footer { footer_probe(self.doc, h, body.1) } else { pt(s.header_dist) }, body);
            let mut measure = |eng: &mut Engine, fr: &Frame, excl: Option<&mut _>| {
                tmp.clear();
                layout_hf(eng, self.doc, &s, i, text_w, &probe_info, Some(fr), &mut tmp, excl)
            };
            let mut height = measure(eng, &fr, None);
            if !is_footer {
                if !s.exact_top {
                    fr.body.0 = fr.body.0.max(fr.oy + height);
                }
                measure(eng, &fr, Some(&mut hf_excl));
                return height;
            }
            let top = |height: f32| h - pt(s.footer_dist) - height;
            let pushed = height;
            if !s.exact_bottom && top(height) < body.1 {
                body.1 = top(height);
                fr = hf_frame(footer_probe(self.doc, h, body.1), body);
                height = measure(eng, &fr, None);
            }
            fr.oy = top(height);
            fr.grid_x = fr.ox;
            fr.grid_y = fr.oy;
            measure(eng, &fr, Some(&mut hf_excl));
            pushed
        };
        let hh = hf_h(eng, header, false);
        let fh = hf_h(eng, footer, true);
        page.header_bottom = pt(s.header_dist) + hh;
        page.footer_top = h - pt(s.footer_dist) - fh;
        // Negative (exact) margins don't make room for taller headers/footers, and a page without
        // a header or footer has nothing to make room for (whatever its header distance).
        if !s.exact_top && header.is_some() {
            top = top.max(page.header_bottom);
        }
        if !s.exact_bottom && footer.is_some() {
            bottom = bottom.min(page.footer_top);
        }
        if let Some(pb) = s.page_borders
            && (!pb.first_page_only || first_of_section)
            && (!pb.not_first_page || !first_of_section)
            && !solid_page_box(&pb, &mut page)
        {
            let b = pb.borders;
            let vis = |x: Option<Border>| x.filter(|b| b.style != BorderStyle::None && b.size > 0);
            let (l, r, t, bt) = (vis(b.left), vis(b.right), vis(b.top), vis(b.bottom));
            // Measured from the page, a shadowed box moves in by the shadow on every side.
            // An art border extends to the page edge where an adjoining side is absent.
            let art = [l, t, r, bt].iter().flatten().any(|b| b.style.is_art());
            let from_page = |e: Option<Border>| e.map_or(if art { 0.0 } else { 24.0 }, |e| e.space as f32 + if b.shadow { edge_width(e) } else { 0.0 });
            let (x0, x1, y0, y1) = match pb.offset_from {
                PageBorderOffset::Page => (from_page(l), w - from_page(r), from_page(t), h - from_page(bt)),
                // The spacing lies between the text area and the line, so the line is outside it.
                PageBorderOffset::Text => (
                    (page.margin_left - l.map_or(0.0, |e| e.space as f32 + edge_width(e))).max(0.0),
                    (w - page.margin_right + r.map_or(0.0, |e| e.space as f32 + edge_width(e))).min(w),
                    (page.margin_top - t.map_or(0.0, |e| e.space as f32 + edge_width(e))).max(0.0),
                    (h - page.margin_bottom + bt.map_or(0.0, |e| e.space as f32 + edge_width(e))).min(h),
                ),
            };
            let out = if pb.back { &mut page.hf_items } else { &mut page.border_items };
            if b.shadow {
                box_shadow([x0, y0, x1, y1], [l, t, r, bt], false, out);
            }
            let mut sides = [l, t, r, bt];
            let rect = [x0, y0, x1.max(x0), y1.max(y0)];
            if art {
                art_border(rect, &mut sides, out);
            }
            box_lines(rect, sides, None, &[], false, out);
        }
        // Word's strict "rl" and transitional "tbRl" use the same clockwise body
        // axes. Borders and running heads stay in physical page coordinates.
        page.vertical = self.vertical;
        page.body = (top, bottom);
        if page.vertical {
            page.margin_top = top;
            page.margin_bottom = h - bottom;
            top = pt(mr);
            bottom = w - pt(ml);
            page.hf_items = std::mem::take(&mut page.items);
        }
        self.out.pages.push(page);
        self.set_columns();
        let (top, bottom) = (snap_points(top), snap_points(bottom));
        self.top = top;
        // There can be room for less than a line, or none at all. Word still puts one line there,
        // then breaks at the actual edge.
        self.bottom = bottom.max(snap_points(top + pt(1)));
        self.y = top;
        self.region_top = top;
        self.max_y = top;
        self.at_top = true;
        self.explicit_top = explicit;
        self.after_pg_brk = false;
        let pending = self.pending_after;
        self.above_after = self.prev.as_ref().map_or(pending, |p| p.after.max(pending));
        self.carry = if explicit {
            self.prev.take().map(|mut p| {
                p.after = p.after.max(pending);
                p
            })
        } else {
            None
        };
        self.pending_after = 0.0;
        self.prev = None;
        self.notes_done = false;
        self.note_split = false;
        self.column_notes = false;
        self.footnotes_beneath_text = s.footnote_pr.as_ref().and_then(|p| p.pos.as_deref()) == Some("beneathText");
        // Notes carried over from the previous page sit at the bottom of this one.
        self.footnote_h = self.carried_notes_h(eng);
        // Every column ends above the page's note area, whichever column refers to the
        // notes, so the area found by placing the section before is kept free from the
        // first column on (measured in Word from 2013, two and three columns).
        if self.note_columns().is_some() && let Some(&reserve) = self.note_reserve.get(self.out.pages.len() - 1) {
            self.footnote_h = self.footnote_h.max(reserve);
        }
        self.excl.clear();
        self.rooms.clear();
        self.excl.extend(hf_excl.0);
        self.placed_others = hf_excl.1;
        self.placed_floats.clear();
        self.frames_bottom = 0.0;
        self.raise_floats();
        self.filled = (0.0, 0.0);
        self.begin_balanced();
        if let Some(ln) = self.sect.line_numbers
            && (ln.restart == LineNumberRestart::NewPage || self.line_num == 0)
        {
            self.line_num = ln.start.max(1);
        }
        // A note with more left than a page holds fills the page.
        if self.footnote_h > self.bottom - self.top + EPS {
            let left = self.footnote_h;
            self.finish_footnotes(eng);
            if self.footnote_h < left {
                self.new_page(eng, explicit);
            }
        }
    }

    /// The current page's frame.
    fn frame(&self) -> Frame {
        let p = self.out.pages.last();
        let grid = crate::DocGrid { line: crate::LineGrid::None, char_pitch: 0.0, ..self.grid };
        // What's placed by the margins goes by the page's own, or before Word 2013 by those of a section
        // going on on it (measured in Word).
        let own = |p: &Page| if legacy(self.doc) && !p.vertical && self.pageless_w.is_none() { self.side_margins() } else { (p.margin_left, p.margin_right) };
        p.map(|p| Frame { w: p.w, h: p.h, ml: own(p).0, mr: own(p).1, mt: p.margin_top, mb: p.margin_bottom, body: p.body, ox: 0.0, oy: 0.0, grid, text_frame: None, frame_h_space: 0.0, column: Some((self.col_x, self.col_x + self.col_w)), even: p.number % 2 == 0, grid_x: 0.0, grid_y: 0.0 }).unwrap_or_default()
    }

    /// The areas text `span` tall from the current y down, and `up` above it, keeps clear of, `down`
    /// further down in its paragraph.
    fn bands(&self, up: f32, span: f32, down: f32) -> Vec<Band> {
        let (y, cx, cw) = (self.y, self.col_x, self.col_w);
        self.excl
            .iter()
            .filter(|e| e.wrap_bottom() > y - up && e.y0 < y + span && e.x1 > cx && e.x0 < cx + cw)
            .map(|e| e.band(cx, cw, y, down, legacy(self.doc)))
            .collect()
    }

    /// Positions the paragraph's floating images anchored before `late` in it at the current y (into
    /// `floats`, recording what
    /// text wraps around) and lays it out around everything on the page that it overlaps.
    #[allow(clippy::too_many_arguments)]
    fn wrap_para(&mut self, eng: &mut Engine, para: &Paragraph, path: &Path, base: &Arc<ParaLayout>, label: Option<Label>, before_up: f32, wrap_after: f32, late: usize, join: &BorderJoin, floats: &mut Vec<Item>) -> Arc<ParaLayout> {
        let fr = self.frame();
        if let Some(f) = self.raised(path[0]).cloned() {
            floats.extend_from_slice(&f.items);
            self.placed_floats.extend_from_slice(&f.placed);
            self.last_float = Some(f);
        } else {
            let marks = (self.excl.len(), floats.len(), self.placed_floats.len());
            // Before Word 2013 they go down with a first line that earlier tight or through objects
            // push below them (measured in Word).
            let mut down = 0.0;
            if legacy(self.doc) && self.excl.iter().any(|e| e.poly) && para.objects.iter().any(|o| matches!(o, Inline::Image(Image { anchor: Some(_), .. })) || matches!(o, Inline::Shape(d) if d.anchor.is_some())) {
                let bands: Vec<Band> = self.bands(before_up, 1000.0, 0.0).into_iter().filter(|b| b.poly).collect();
                down = eng.para_layout_bands(self.doc, para, self.col_w, label.clone(), None, &bands, self.grid, [before_up, wrap_after]).lines.first().map_or(0.0, |l| l.gap);
            }
            floating_images(eng, self.doc, para, Story::Body, path, 0..late, (self.col_x, self.col_w), self.y + down, before_up + join.above(), &fr, None, floats, &mut self.excl, &mut self.placed_floats);
            if self.excl.len() > marks.0 {
                self.last_float = Some(Raised {
                    block: path[0] as usize,
                    page: self.out.pages.len(),
                    at: (0.0, 0.0),
                    excl: self.excl[marks.0..].to_vec(),
                    items: floats[marks.1..].to_vec(),
                    placed: self.placed_floats[marks.2..].to_vec(),
                });
            }
        }
        if self.excl.is_empty() {
            return base.clone();
        }
        let mut pl = base.clone();
        for _ in 0..64 {
            let mut bands = self.bands(before_up, pl.height + wrap_after, 0.0);
            if bands.is_empty() {
                return pl;
            }
            join.clear(&mut bands, &pl);
            let next = eng.para_layout_bands(self.doc, para, self.col_w, label.clone(), None, &bands, self.grid, [before_up, wrap_after]);
            let grew = next.height > pl.height;
            pl = next;
            if !grew {
                break;
            }
        }
        if self.no_room(para, &pl, 0) { base.clone() } else { pl }
    }

    /// Whether line `li` of a paragraph, the first on its page, clears the objects placed by the
    /// paragraph only below the page's bottom. Word then takes no notice of them (measured).
    fn no_room(&self, para: &Paragraph, pl: &ParaLayout, li: usize) -> bool {
        let line = &pl.lines[li];
        let mut anchors = para.objects.iter().filter_map(|o| match o {
            Inline::Image(i) => i.anchor.as_ref(),
            Inline::Shape(d) => d.anchor.as_ref(),
            _ => None,
        });
        if !anchors.any(|a| a.wrap != Wrap::None && matches!(a.rel_y, AnchorRel::Paragraph | AnchorRel::Line)) {
            return false;
        }
        self.at_top && line.gap > EPS && self.y + line.height > self.bottom + EPS && line.height - line.gap <= self.bottom - self.y
    }

    fn begin_section(&mut self, eng: &mut Engine, i: u32, sect: &Arc<Section>) {
        // A page break right before the end of the section and the break of the next, which starts the
        // page then even when continuous: it has its header (measured in Word).
        let fresh = self.at_top
            && self.after_pg_brk
            && self.out.pages.len() > 1
            && self.out.pages.last().is_some_and(|p| p.items.iter().all(|it| matches!(it, Item::Para(pp) if pp.layout.shaped.text.is_empty())));
        let continuous = (runs_on(&self.sect, sect) && !fresh && !self.notes_end_page() || self.pageless_w.is_some()) && !self.out.pages.is_empty();
        // A next-column break between sections of the same column count moves to the next column;
        // after the last one (or when the count changes, which Word breaks to a new page) it starts
        // a new page.
        let next_col = sect.start == SectionStart::NextColumn
            && self.pageless_w.is_none()
            && !self.out.pages.is_empty()
            && self.col + 1 < self.cols.len()
            && sect.columns as usize == self.cols.len();
        // Empty section-mark paragraphs from a page dropped below, re-placed on the next page.
        let mut carried = Vec::new();
        if continuous {
            self.finish_column_seps();
        } else if !next_col && (self.note_split || !self.footnote_defer.is_empty() || !self.footnote_cont.is_empty()) {
            // A new-page section starts after the preceding section's notes, even when
            // that means a page of just notes with the old margins and headers (Word).
            self.finish_footnotes(eng);
            self.drain_footnotes(eng);
        } else if fresh {
            // They don't stack into a blank page.
            carried = self.out.pages.pop().map(|p| p.items).unwrap_or_default();
            self.next_number -= 1;
        }
        self.sect = sect.clone();
        self.grid = if self.pageless_w.is_some() { crate::DocGrid::default() } else { crate::DocGrid::for_section(self.doc, sect) };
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
        // A continuous section starts on the page in hand: its restart numbers that page, and the
        // next page follows on (Word).
        let continued = self.next_number;
        if let Some(n) = sect.page_num_start {
            self.next_number = if continuous { n + 1 } else { n };
        }
        if let Some(ln) = sect.line_numbers
            && (ln.restart != LineNumberRestart::Continuous || self.line_num == 0)
        {
            self.line_num = ln.start.max(1);
        }
        if next_col {
            self.advance(eng, true);
            return;
        }
        if continuous {
            // The new column set starts below everything placed so far on this page, after the
            // previous paragraph's space after. The spacing consolidates across the break (the next
            // paragraph's space before against this one's space after) like any two paragraphs.
            // Contextual spacing drops both.
            let next = |i: u32| self.doc.sections().get(i as usize).and_then(|(r, _)| first_style(self.doc, self.doc.body.get(r.start)));
            let dropped = self.prev.as_ref().is_some_and(|p| p.contextual && p.style == next(i));
            let above = if dropped { 0.0 } else { self.pending_after };
            self.max_y = self.max_y.max(self.y + above);
            self.region_top = self.max_y;
            // (An empty section mark leaves its own space after here, not the one above it.)
            self.pending_after = self.prev.as_ref().filter(|_| !dropped).map_or(0.0, |p| p.after);
            self.y = self.region_top - self.pending_after;
            self.explicit_top |= self.at_top;
            self.section_from = self.placed();
            self.set_columns();
            return;
        }
        self.page_in_section = 0;
        if matches!(sect.start, SectionStart::EvenPage | SectionStart::OddPage) {
            let want_even = sect.start == SectionStart::EvenPage;
            if (self.next_number % 2 == 0) != want_even {
                self.next_number += 1;
            }
        }
        // A restart can change sides freely unless the document has facing pages. With
        // mirrored margins or even/odd headers Word inserts a completely blank sheet side
        // to keep the restarted number on its side, even for an implicit nextPage.
        let facing = self.doc.settings.mirror_margins || self.doc.settings.even_and_odd_headers;
        let pad = !self.out.pages.is_empty() && (facing || sect.page_num_start.is_none()) && continued % 2 != self.next_number % 2;
        // The space after the section's end still takes from the next one's before.
        let carry = self.carry.take().filter(|_| fresh);
        self.start_page(eng, true, pad.then_some(continued));
        self.carry = self.carry.take().or(carry);
        for mut it in carried {
            if let Item::Para(pp) = &mut it {
                pp.oy = self.y;
                pp.x = self.col_x;
            }
            self.push(it);
        }
    }

    /// A note's height, and the least of it that may end a page: its first paragraph whole
    /// when widow control keeps it from splitting, else its first line or two.
    /// `prev` is the note above it on the page.
    fn footnote_heights(&self, eng: &mut Engine, id: u32, prev: Option<u32>) -> (f32, f32) {
        let (h, tmp) = self.footnote_items(eng, id, prev, self.col_w);
        let head = match tmp.first() {
            Some(Item::Para(pp)) => {
                let lines = &pp.layout.lines[pp.lines.start as usize..pp.lines.end as usize];
                let k = match (pp.layout.geom.widow_control, lines.len()) {
                    (_, n) if pp.layout.geom.keep_lines => n,
                    (true, n) if n <= 3 => n,
                    (true, _) => 2,
                    _ => 1,
                };
                // Word needs the gap above the first line even when a note splits. From
                // Word 2013 a note that must stay whole needs its trailing space too.
                if k == lines.len() && tmp.len() == 1 && self.doc.settings.compat_mode >= 15 {
                    h
                } else {
                    pp.top() + lines[..k].iter().map(|l| l.height).sum::<f32>()
                }
            }
            _ => h,
        };
        (h, head.min(h))
    }

    /// Lays out a footnote's text, which snaps to the line grid of the section that refers to it
    /// (measured in Word).
    fn lay_note(&self, eng: &mut Engine, note: &Note, width: f32, items: &mut Vec<Item>) -> f32 {
        fn noted(id: u32, b: &Block) -> bool {
            match b {
                Block::Para(p) => p.objects.iter().any(|o| matches!(o, Inline::FootnoteRef(i) if *i == id)),
                Block::Table(t) => t.rows.iter().flat_map(|r| &r.cells).flat_map(|c| &c.blocks).any(|b| noted(id, b)),
            }
        }
        let grid = self
            .doc
            .sections()
            .into_iter()
            .find(|(range, _)| self.doc.body[range.clone()].iter().any(|b| noted(note.id, b)))
            .map_or(self.grid, |(_, sect)| crate::DocGrid::for_section(self.doc, &sect));
        let frame = Frame { grid, ..Frame::of_box(width) };
        layout_unpaged(eng, self.doc, &note.blocks, Story::Footnote(note.id), &Path::new(), width, &mut Counter::default(), None, Some(&frame), items)
    }

    /// A footnote laid out below note `prev`, or first below the separator: its height and items.
    /// Notes share the space between them as paragraphs do, but the first note's space before
    /// adds to the separator's space after, and auto spacing is none there (measured in Word).
    fn footnote_items(&self, eng: &mut Engine, id: u32, prev: Option<u32>, width: f32) -> (f32, Vec<Item>) {
        let mut lay = |id: u32| {
            let mut items = Vec::new();
            let note = self.doc.footnotes.iter().find(|n| n.id == id)?;
            let h = self.lay_note(eng, note, width, &mut items);
            Some((h, items))
        };
        let Some((h, mut items)) = lay(id) else { return (0.0, Vec::new()) };
        let Some(Item::Para(first)) = items.first() else { return (h, items) };
        let pl = first.layout.clone();
        let above = prev.and_then(&mut lay).and_then(|(_, items)| match items.last() {
            Some(Item::Para(pp)) => Some(pp.layout.clone()),
            _ => None,
        });
        let gap = match above {
            Some(p) => {
                let g = &p.geom;
                let prev = Prev { style: g.style.clone(), contextual: g.contextual, after: g.after, boxed: Some(ParaBox::of(g)), list: p.label.as_ref().map(|l| l.0.list), after_auto: g.after_auto };
                gap_before(Some(&prev), &pl) - g.after
            }
            None if pl.geom.before_auto => 0.0,
            None => pl.geom.before,
        };
        let shift = gap - if pl.geom.before_auto { 0.0 } else { pl.geom.before };
        if shift != 0.0 {
            items = items.iter().map(|it| offset(it, 0.0, shift)).collect();
        }
        (h + shift, items)
    }

    /// The footnotes referenced from a table row's paragraphs.
    fn row_footnotes(&self, items: &[Item]) -> Vec<u32> {
        let mut v = Vec::new();
        for it in items {
            if let Item::Para(pp) = it
                && pp.story == Story::Body
                && let Some(Block::Para(para)) = block_at(&self.doc.body, &pp.path)
            {
                for o in &pp.layout.objs {
                    if pp.lines.contains(&o.line)
                        && let Some(Inline::FootnoteRef(id)) = para.objects.get(o.index as usize)
                    {
                        v.push(*id);
                    }
                }
            }
        }
        v
    }

    /// The notes of a table row's lines, with the top and bottom of the `blocks` those are in.
    fn row_notes(&self, items: &[Item], blocks: &[(u32, f32, f32)]) -> Vec<(f32, f32, u32)> {
        let mut out = Vec::new();
        for it in items {
            let Item::Para(pp) = it else { continue };
            for li in pp.lines.clone() {
                let line = &pp.layout.lines[li as usize];
                let only = ParaPlace { lines: li..li + 1, ..pp.clone() };
                let top = pp.oy + line.top;
                let bottom = top + line.height;
                let (top, bottom) = blocks.iter().find(|b| b.1 <= top + EPS && b.2 >= bottom - EPS).map_or((top, bottom), |b| (b.1, b.2));
                out.extend(self.row_footnotes(&[Item::Para(only)]).into_iter().map(|id| (top, bottom, id)));
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// How far a row's part from `from` can go in `space` with its `notes` below it: the room
    /// those take, the part's greatest height, and whether the last of them runs over. Before Word
    /// 2013 the line before one whose note doesn't fit moves on with it (measured in Word).
    fn part_notes(&self, eng: &mut Engine, notes: &[(f32, f32, u32)], blocks: &[(u32, f32, f32)], from: f32, space: f32) -> (f32, f32, bool) {
        let mut prev = self.footnotes.last().copied();
        let mut h = if notes.is_empty() || !(self.footnotes.is_empty() && self.footnote_cont.is_empty()) { 0.0 } else { self.footnote_sep_h(eng, false) };
        let mut taken = 0.0;
        for (i, &(top, bottom, id)) in notes.iter().enumerate() {
            if top - from > space - taken + EPS {
                break;
            }
            let (all, head) = self.footnote_heights(eng, id, prev.replace(id));
            let first = i == 0 && self.at_top && top - from <= EPS;
            if bottom - from + h + all > space + EPS {
                if !self.note_split && (bottom - from + h + head <= space + EPS || first) {
                    return (h + head, bottom - from, true);
                }
                let above = |at: f32| blocks.iter().filter(|b| b.1 < at - EPS && b.2 <= at + EPS).map(|b| b.1).fold(from, f32::max);
                let fits = bottom - from + taken <= space + EPS;
                let cut = if legacy(self.doc) && fits && above(top) > from + EPS { above(top) } else { top };
                return (taken, cut - from, false);
            }
            h += all;
            taken = h;
        }
        (taken, f32::INFINITY, false)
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

    /// The room the separator needs, with that kept below the notes.
    fn footnote_sep_h(&self, eng: &mut Engine, continued: bool) -> f32 {
        let notice = if self.doc.settings.compat_mode < 15 { self.footnote_notice(eng, self.col_w).0 } else { 0.0 };
        self.footnote_separator(eng, self.col_w, continued, None).0 + notice
    }

    /// The notice below notes that go on on the next page. Before Word 2013 its room is kept on
    /// every page with notes (measured in Word).
    fn footnote_notice(&self, eng: &mut Engine, width: f32) -> (f32, Vec<Item>) {
        let mut items = Vec::new();
        if self.doc.footnote_notice.is_empty() || self.footnotes_beneath_text {
            return (0.0, items);
        }
        let h = layout_unpaged(eng, self.doc, &self.doc.footnote_notice, Story::Footnote(u32::MAX), &Path::new(), width, &mut Counter::default(), None, None, &mut items);
        (h, items)
    }

    /// The separator's height and line. At the bottom of the page its space before doesn't count
    /// (measured in Word).
    fn footnote_separator(&self, eng: &mut Engine, width: f32, continued: bool, at: Option<(f32, f32)>) -> (f32, Vec<Item>) {
        // Mode 15 uses the regular footnote separator even on continuation pages.
        let full = continued && self.doc.settings.compat_mode < 15;
        let blocks = &self.doc.footnote_separators[full as usize];
        self.note_separator(eng, blocks, width, full, !self.footnotes_beneath_text, at)
    }

    /// Word leaves the mandatory paragraph after a final table before document-end notes.
    fn add_final_table_gap(&mut self, eng: &mut Engine) {
        if !self.table_tail_done && matches!(self.doc.body.last(), Some(Block::Table(_))) {
            let empty = [Block::para(Paragraph::default())];
            self.y += layout_unpaged(eng, self.doc, &empty, Story::Body, &Path::new(), self.col_w, &mut Counter::default(), None, None, &mut Vec::new());
            self.table_tail_done = true;
        }
    }

    /// The columns of this page's note area in Word 2013 and later: the columns of the section
    /// that opened the page, all the same width, and where the first of them starts. `None`
    /// before 2013, under `w:footnoteLayoutLikeWW8`, for notes beneath the text, and for
    /// unequal columns, which are unchecked.
    fn note_columns(&self) -> Option<(Arc<Section>, f32, Vec<(f32, f32)>)> {
        if self.doc.settings.compat_mode < 15 || self.doc.settings.footnote_layout_like_ww8
            || self.footnotes_beneath_text || self.pageless_w.is_some() || self.out.pages.is_empty()
        {
            return None;
        }
        let (section, left) = self.note_section();
        let (ml, mr) = self.margins_of(&section);
        let boxes = section.column_boxes_for(((self.out.pages.last().unwrap().w - ml - mr) * 20.0).round() as i32);
        if boxes.len() < 2 || boxes.iter().any(|c| c.1 != boxes[0].1) {
            return None;
        }
        let cols = boxes.iter().map(|&(x, w)| (left + units::twips_to_pt(x), units::twips_to_pt(w))).collect();
        Some((section, left, cols))
    }

    /// This page's notes as one stream of lines at `width`: what goes on from the page before,
    /// then `ids` in order, each note spaced as it is below the one before. The last note is
    /// cut to `head` points of it when that is given, for deciding whether it may split.
    fn note_stream(&self, eng: &mut Engine, cont: &[(Item, f32)], ids: &[u32], head: Option<f32>, width: f32) -> NoteStream {
        let mut stream = NoteStream::default();
        let mut top = 0.0;
        let mut para = 0usize;
        // A paragraph's lines, and anything drawn with it, from `items` laid out at `top`.
        let add = |stream: &mut NoteStream, items: Vec<Item>, height: f32, top: f32, para: &mut usize| {
            let mut pending: Vec<Item> = Vec::new();
            for item in items {
                match &item {
                    Item::Para(pp) => {
                        let (start, end) = (pp.lines.start as usize, pp.lines.end as usize);
                        let src = stream.sources.len();
                        stream.sources.push(offset(&item, 0.0, top));
                        for line in start..end {
                            stream.units.push(NoteUnit {
                                src,
                                line,
                                top: top + pp.line_top(line),
                                end: 0.0,
                                para: *para,
                                at: line - start,
                                of: end - start,
                                widow: pp.layout.geom.widow_control,
                                keep: pp.layout.geom.keep_lines,
                                extra: std::mem::take(&mut pending),
                            });
                        }
                        if start == end {
                            pending.push(offset(&item, 0.0, top));
                        }
                        *para += 1;
                    }
                    _ => pending.push(offset(&item, 0.0, top)),
                }
            }
            if let Some(last) = stream.units.last_mut() {
                last.extra.extend(pending);
            } else {
                stream.sources.extend(pending);
            }
            top + height
        };
        for (item, height) in cont {
            top = add(&mut stream, vec![item.clone()], *height, top, &mut para);
        }
        let mut prev = None;
        for (k, &id) in ids.iter().enumerate() {
            let (height, items) = self.footnote_items(eng, id, prev.replace(id), width);
            if k + 1 == ids.len() && let Some(head) = head && head < height {
                // Only the head of the last note: its lines that end within `head` of its top.
                let cut = top + head;
                top = add(&mut stream, items, height, top, &mut para);
                stream.units.retain(|u| u.top < cut - EPS);
                stream.total = cut;
                break;
            }
            top = add(&mut stream, items, height, top, &mut para);
        }
        if head.is_none_or(|_| ids.is_empty()) {
            stream.total = top;
        }
        for k in 0..stream.units.len() {
            stream.units[k].end = stream.units.get(k + 1).map_or(stream.total, |u| u.top);
        }
        stream
    }

    /// The height of the note area for `cont` and `ids`: the separator and the tallest of the
    /// area's columns when the notes are balanced across them, or 0 with no notes. From Word
    /// 2013 the notes run through the columns of one area in order, splitting inside a note,
    /// filled to nearly the same height (measured in 20 prints, two and three columns).
    fn note_area_h(&self, eng: &mut Engine, cont: &[(Item, f32)], ids: &[u32], head: Option<f32>) -> Option<f32> {
        let (_, _, cols) = self.note_columns()?;
        if cont.is_empty() && ids.is_empty() {
            return Some(0.0);
        }
        let key: NoteAreaKey = (
            cols.len(),
            cols[0].1.to_bits(),
            cont.iter()
                .map(|(item, h)| match item {
                    Item::Para(pp) => {
                        let (kind, id) = match pp.story {
                            Story::Body => (0, 0),
                            Story::HeaderFooter(n) => (1, n),
                            Story::Footnote(n) => (2, n),
                            Story::Endnote(n) => (3, n),
                            Story::Comment(n) => (4, n),
                        };
                        let first = if pp.lines.is_empty() { 0.0 } else { pp.line_top(pp.lines.start as usize) };
                        let last = if pp.lines.is_empty() { 0.0 } else { pp.line_top(pp.lines.end as usize - 1) };
                        [kind, id, pp.lines.start, pp.lines.end, h.to_bits(), first.to_bits() ^ last.to_bits().rotate_left(16)]
                    }
                    _ => [9, 0, 0, 0, h.to_bits(), 0],
                })
                .collect(),
            ids.to_vec(),
            head.map(f32::to_bits),
        );
        if let Some(h) = self.note_area_cache.borrow().get(&key) {
            return Some(*h);
        }
        let stream = self.note_stream(eng, cont, ids, head, cols[0].1);
        let (sep_h, _) = self.footnote_separator(eng, cols[0].1, false, None);
        let h = sep_h + stream.balanced(cols.len()).1;
        self.note_area_cache.borrow_mut().insert(key, h);
        Some(h)
    }

    /// The area height with `add` after the notes already on the page, the last of them
    /// cut to `head` when given.
    fn note_area_for(&self, eng: &mut Engine, before: &[u32], add: &[u32], head: Option<f32>) -> f32 {
        let mut all = before.to_vec();
        all.extend_from_slice(add);
        self.note_area_h(eng, &self.footnote_cont.clone(), &all, head).unwrap_or(0.0)
    }

    /// How much less room the last note needs split at its head than whole: in columns
    /// from Word 2013, how much less its area grows.
    fn note_split_shrink(&self, eng: &mut Engine, before: &[u32], last: u32) -> f32 {
        if self.note_columns().is_some() {
            let head = self.footnote_heights(eng, last, before.last().copied()).1;
            (self.note_area_for(eng, before, &[last], None) - self.note_area_for(eng, before, &[last], Some(head))).max(0.0)
        } else {
            let (h, head) = self.footnote_heights(eng, last, None);
            h - head
        }
    }

    /// Draws this page's notes in one area under all the columns, as Word does from 2013:
    /// one separator at the first column, the notes balanced across the area's columns, and
    /// what doesn't fit below the text going on to the next page in the same way. Returns
    /// whether it drew them; before 2013 each column has its own notes, drawn elsewhere.
    fn column_footnotes(&mut self, eng: &mut Engine) -> bool {
        let Some((section, _, cols)) = self.note_columns() else { return false };
        let width = cols[0].1;
        let ids = std::mem::take(&mut self.footnotes);
        let defer = std::mem::take(&mut self.footnote_defer);
        let cont = std::mem::take(&mut self.footnote_cont);
        let stream = self.note_stream(eng, &cont, &ids, None, width);
        let (sep_h, _) = self.footnote_separator(eng, width, false, None);
        let (splits, balanced) = stream.balanced(cols.len());
        let tallest = balanced;
        // The area ends at the bottom margin. A note that runs over fills the area below
        // the text instead, and the rest goes on to the next page.
        let text_end = self.max_y.max(self.y + self.pending_after);
        let room = (self.bottom - sep_h - text_end).max(0.0);
        // Notes whose area was kept free on the page go in whole, even if the text's
        // last line ends a little below where the area starts on paper: Word draws
        // them whole there, and filling instead would send the last lines on.
        // (Never more than the page holds: a longer note runs over.)
        let kept = self.note_reserve.get(self.out.pages.len() - 1).copied().unwrap_or(0.0).min(self.bottom - self.top);
        // While a page is settled with its last note splitting, the area is
        // capped and the notes fill the cap; otherwise a note that runs over
        // the room below the text fills that room.
        let cap = self.note_cap.get(self.out.pages.len() - 1).copied().flatten();
        let whole = sep_h + balanced;
        let over = cap.is_some_and(|cap| whole > cap + EPS) || cap.is_none() && whole > kept + EPS && tallest > room + EPS;
        let fill = cap.map_or(room, |cap| (cap - sep_h).max(0.0));
        let (splits, tallest, rest) = if over {
            let (splits, used) = stream.filled(cols.len(), fill);
            (splits, fill, used)
        } else {
            (splits, tallest, stream.units.len())
        };
        // The area as drawn: the separator and the tallest column of notes.
        let actual = sep_h + splits.windows(2).map(|p| stream.height(p[0], p[1])).fold(0.0f32, f32::max);
        let top = self.bottom - tallest;
        let (_, sep) = self.footnote_separator(eng, width, false, Some((cols[0].0, top - sep_h)));
        for it in &sep {
            self.push(it.clone());
        }
        if section.column_sep {
            for pair in cols.windows(2) {
                let x = (pair[0].0 + pair[0].1 + pair[1].0) / 2.0;
                self.push(Self::column_rule(x, top, self.bottom));
            }
        }
        for (col, pair) in splits.windows(2).enumerate() {
            stream.draw(self, pair[0]..pair[1], cols[col].0, top);
        }
        // What is left, and notes put off whole, go on to the next page.
        let mut next = stream.rest(rest);
        let mut prev = ids.last().copied();
        for id in defer {
            let (height, items) = self.footnote_items(eng, id, prev.replace(id), width);
            let ends = item_ends(&items, height);
            for (it, end) in items.into_iter().zip(ends) {
                let space = para_lines(&it).map_or(0.0, |(top, h)| (end - top - h).max(0.0));
                let h = para_lines(&it).map_or(12.0, |(_, h)| h + space);
                let it = match it {
                    Item::Para(mut pp) => {
                        pp.oy = -pp.layout.lines[pp.lines.start as usize].top;
                        Item::Para(pp)
                    }
                    other => other,
                };
                next.push((it, h));
            }
        }
        let carried = if next.is_empty() { 0.0 } else { self.note_area_h(eng, &next, &[], None).unwrap_or(0.0) };
        if self.note_trial {
            let page = self.out.pages.len() - 1;
            if self.note_areas.len() <= page {
                self.note_areas.resize_with(page + 1, NotePage::default);
            }
            // The smallest area holding the head of the last note, worked out
            // only when the whole area may not fit and the note may split.
            // When the whole area is taller than the page, the note that
            // first makes it so is the one that splits, however many notes
            // after it a full page of text referred to: `head` is then the
            // smallest area holding the notes before it whole and its head.
            let room = self.bottom - self.top;
            let mut over_ref = None;
            let head = if whole > room + EPS && !ids.is_empty() {
                let mut head = 0.0;
                for k in 0..ids.len() {
                    if self.note_area_h(eng, &cont, &ids[..=k], None).unwrap_or(0.0) > room + EPS {
                        over_ref = Some(ids[k]);
                        let head_h = self.footnote_heights(eng, ids[k], ids[..k].last().copied()).1;
                        head = self.note_area_h(eng, &cont, &ids[..=k], Some(head_h)).unwrap_or(0.0);
                        break;
                    }
                }
                head
            } else if (over || whole > kept + EPS) && let Some(&last) = ids.last() {
                let head_h = self.footnote_heights(eng, last, ids[..ids.len() - 1].last().copied()).1;
                self.note_area_h(eng, &cont, &ids, Some(head_h)).unwrap_or(0.0)
            } else {
                0.0
            };
            self.note_areas[page] = NotePage {
                whole,
                actual,
                head,
                text_end,
                bottom: self.bottom,
                split: rest < stream.units.len(),
                ids: ids.clone(),
                over_ref,
                started: {
                    let mut started: Vec<u32> = Vec::new();
                    for unit in &stream.units[..rest] {
                        if let Item::Para(pp) = &stream.sources[unit.src]
                            && let Story::Footnote(id) = pp.story
                            && !started.contains(&id)
                        {
                            started.push(id);
                        }
                    }
                    started
                },
            };
        }
        if !next.is_empty() {
            self.footnote_h = carried;
            self.footnote_cont = next;
        }
        true
    }

    /// Puts what fits of a note's item at `y` on the page, a paragraph line by line, and the rest in
    /// `rest` for the next one. `space` is what's between it and the next.
    fn split_note_item(&mut self, it: Item, space: f32, x: f32, y: &mut f32, rest: &mut Vec<(Item, f32)>) {
        match &it {
            Item::Para(pp) => {
                let mut s_line = pp.lines.start as usize;
                let e_all = pp.lines.end as usize;
                if rest.is_empty() && s_line < e_all {
                    let mut take_end = s_line;
                    let mut dy = 0.0f32;
                    while take_end < e_all {
                        // The last line must also fit with its space after in modern Word.
                        // Before, no line has to fit its trailing leading (measured in Word:
                        // 96 long notes in modes 14 and 15, and 288 with the page end moved in small steps).
                        let after = if take_end + 1 == e_all && self.doc.settings.compat_mode >= 15 { space.min(pp.layout.geom.after) } else { 0.0 };
                        let line = &pp.layout.lines[take_end];
                        let height = if legacy(self.doc) { line.fit_height() } else { line.height };
                        if *y + dy + height + after > self.bottom - self.notice_h + EPS {
                            break;
                        }
                        dy += line.height;
                        take_end += 1;
                    }
                    // Widow control: no single first or last line of the note paragraph alone.
                    if pp.layout.geom.widow_control && take_end < e_all {
                        if e_all - take_end == 1 && take_end > s_line {
                            take_end -= 1;
                        }
                        if take_end - s_line == 1 && s_line == 0 {
                            take_end = s_line;
                        }
                        dy = pp.layout.lines[s_line..take_end].iter().map(|l| l.height).sum();
                    }
                    if take_end > s_line {
                        let mut piece = pp.clone();
                        let top0 = piece.layout.lines[s_line].top;
                        piece.lines = s_line as u32..take_end as u32;
                        piece.x += x;
                        piece.oy = *y - top0;
                        self.push(Item::Para(piece));
                        *y += dy;
                        s_line = take_end;
                        if s_line == e_all {
                            *y += space;
                        }
                    }
                }
                if s_line < e_all {
                    let mut rem = pp.clone();
                    let top0 = rem.layout.lines[s_line].top;
                    let rem_h: f32 = rem.layout.lines[s_line..e_all].iter().map(|l| l.height).sum();
                    rem.lines = s_line as u32..e_all as u32;
                    rem.oy = -top0;
                    rest.push((Item::Para(rem), rem_h + space));
                }
            }
            other => {
                if rest.is_empty() && *y + 12.0 <= self.bottom - self.notice_h + EPS {
                    self.push(offset(other, x, *y));
                } else {
                    rest.push((other.clone(), 12.0));
                }
            }
        }
    }

    /// Draws this page's footnotes above the bottom margin (or immediately below the body text
    /// when `w:footnotePr/w:pos="beneathText"`), carrying any multi-page overflow onto the next
    /// page beneath a full-width continuation separator.
    fn finish_footnotes(&mut self, eng: &mut Engine) {
        self.notes_done = true;
        if (self.footnotes.is_empty() && self.footnote_cont.is_empty() && self.footnote_defer.is_empty()) || self.out.pages.is_empty() {
            self.footnotes.clear();
            return;
        }
        if self.column_footnotes(eng) {
            return;
        }
        let (section, left) = self.note_section();
        let ids = std::mem::take(&mut self.footnotes);
        let defer = std::mem::take(&mut self.footnote_defer);
        let cont = std::mem::take(&mut self.footnote_cont);
        let is_cont = !cont.is_empty();
        // Footnotes span the full page text margins in modern Word, or stay within the column under `w:footnoteLayoutLikeWW8`.
        let by_column = self.notes_by_column();
        let (x, fn_w) = if by_column || self.doc.settings.footnote_layout_like_ww8 && !legacy(self.doc) {
            (self.col_x, self.col_w)
        } else {
            let (ml, mr) = self.margins_of(&section);
            (left, (self.page().w - ml - mr).max(1.0))
        };
        let base = if self.footnotes_beneath_text {
            self.max_y.max(self.y + if !self.at_top { self.pending_after } else { 0.0 })
        } else {
            // A note running over to the next page fills the page from just below the text and the
            // space after it (measured in Word).
            let text_end = if by_column { 0.0 } else { self.max_y }.max(self.y + self.pending_after);
            let avail_h = if self.note_split { self.bottom - text_end } else { self.footnote_h };
            // The notes end flush with the bottom margin below their separator (measured in Word).
            (self.bottom - avail_h).max(self.top)
        };
        let (sep_h, sep) = self.footnote_separator(eng, fn_w, is_cont, Some((x, base)));
        let from = self.out.pages.last().map_or(0, |p| p.items.len());
        for it in &sep {
            self.push(it.clone());
        }
        let mut y = base + sep_h;
        let (notice_h, notice) = self.footnote_notice(eng, fn_w);
        self.notice_h = 0.0;
        if notice_h > 0.0 {
            let mut need: f32 = cont.iter().map(|(_, h)| *h).sum();
            for (k, &id) in ids.iter().enumerate() {
                need += self.footnote_items(eng, id, k.checked_sub(1).map(|k| ids[k]), fn_w).0;
            }
            if self.doc.settings.compat_mode < 15 || !defer.is_empty() || y + need > self.bottom + EPS {
                self.notice_h = notice_h;
            }
        }
        let limit_y = self.bottom - self.notice_h;
        let mut next_overflow: Vec<(Item, f32)> = Vec::new();
        for (it, ih) in cont {
            if next_overflow.is_empty() && y + ih <= limit_y + EPS {
                self.push(offset(&it, x, y));
                y += ih;
            } else {
                let space = para_lines(&it).map_or(0.0, |(_, h)| ih - h);
                self.split_note_item(it, space, x, &mut y, &mut next_overflow);
            }
        }
        for (k, &id) in ids.iter().enumerate() {
            let (h, tmp) = self.footnote_items(eng, id, k.checked_sub(1).map(|k| ids[k]), fn_w);
            if next_overflow.is_empty() && y + h <= limit_y + EPS {
                for it in &tmp {
                    self.push(offset(it, x, y));
                }
                y += h;
            } else {
                // Split footnote by paragraph/line across pages.
                // Subsequent gaps are charged to the preceding paragraph by item_ends.
                if let Some(Item::Para(first)) = tmp.first() {
                    y += first.top();
                }
                let ends = item_ends(&tmp, h);
                for (it, end) in tmp.into_iter().zip(ends) {
                    let space = para_lines(&it).map_or(0.0, |(top, h)| (end - top - h).max(0.0));
                    self.split_note_item(it, space, x, &mut y, &mut next_overflow);
                }
            }
        }
        // What's on this page of a note that runs over ends flush with the bottom margin too:
        // up by the last line's trailing leading when that alone ran past it, as above.
        if !next_overflow.is_empty() && !self.footnotes_beneath_text && y != limit_y {
            for it in &mut self.out.pages.last_mut().unwrap().items[from..] {
                *it = offset(it, 0.0, limit_y - y);
            }
        }
        for id in defer {
            let Some(note) = self.doc.footnotes.iter().find(|n| n.id == id) else { continue };
            let mut tmp = Vec::new();
            let h = self.lay_note(eng, note, fn_w, &mut tmp);
            let ends = item_ends(&tmp, h);
            for (it, end) in tmp.into_iter().zip(ends) {
                let space = para_lines(&it).map_or(0.0, |(top, h)| (end - top - h).max(0.0));
                let h = para_lines(&it).map_or(12.0, |(_, h)| h + space);
                let it = match it {
                    Item::Para(mut pp) => {
                        pp.oy = -pp.layout.lines[pp.lines.start as usize].top;
                        Item::Para(pp)
                    }
                    other => other,
                };
                next_overflow.push((it, h));
            }
        }
        if !next_overflow.is_empty() {
            for it in &notice {
                self.push(offset(it, x, limit_y));
            }
            let cont_h: f32 = next_overflow.iter().map(|(_, h)| *h).sum::<f32>() + self.footnote_sep_h(eng, true);
            self.footnote_cont = next_overflow;
            self.footnote_h = cont_h;
        } else if self.footnotes_beneath_text {
            self.footnote_h = 0.0;
        }
        if self.footnotes_beneath_text {
            self.y = y;
            self.max_y = self.max_y.max(y);
            self.pending_after = 0.0;
            self.at_top = false;
        }
    }

    fn drain_footnotes(&mut self, eng: &mut Engine) {
        for _ in 0..16 {
            if self.footnote_cont.is_empty() {
                break;
            }
            self.advance(eng, false);
            self.finish_footnotes(eng);
        }
    }

    /// The line between text columns: 0.75 pt wide, centred in the gap, with
    /// each edge rounded to a printer dot by itself (six or seven dots), and
    /// its top and bottom snapped to dots. All 16 drawn rules in the lab's
    /// `column-rule` prints fit; the footnote-column line uses the same
    /// rule, unchecked there.
    fn column_rule(centre: f32, top: f32, bottom: f32) -> Item {
        let dot = |pt: f32| quire_place::dots(quire_place::from_points(pt));
        let to_pt = crate::print::dots_to_points;
        let (l, r) = (dot(centre - 0.375), dot(centre + 0.375));
        let (t, b) = (dot(top), dot(bottom));
        Item::Line { x: to_pt(l), y: to_pt(t), w: to_pt(r - l), h: to_pt(b - t), color: Rgb::BLACK, style: crate::print::Rule::Plain(BorderStyle::Single), grid: true }
    }

    /// Draws vertical separator lines between columns when `w:cols/@w:sep` is enabled.
    fn finish_column_seps(&mut self) {
        // (Only up to the last column with text: measured in Word.)
        if !self.column_sep || self.col == 0 || self.out.pages.is_empty() {
            return;
        }
        let end_y = self.max_y.max(self.y + self.pending_after);
        if end_y <= self.region_top {
            return;
        }
        let xs: Vec<f32> = self.cols.windows(2).take(self.col).map(|w| {
            let (left, right) = if w[0].0 < w[1].0 { (w[0], w[1]) } else { (w[1], w[0]) };
            (left.0 + left.1 + right.0) / 2.0
        }).collect();
        for x in xs {
            self.push(Self::column_rule(x, self.region_top, end_y));
        }
    }

    /// Lays out document endnotes (or a subset for section-end endnotes), paginating across pages if needed.
    fn place_endnotes_for(&mut self, eng: &mut Engine, ids: Option<&[u32]>) {
        let notes: Vec<&Note> = match ids {
            Some(list) => list.iter().filter_map(|id| self.doc.endnotes.iter().find(|n| n.id == *id)).collect(),
            None => {
                fn collect(blocks: &[Block], ids: &mut Vec<u32>) {
                    for b in blocks {
                        match b {
                            Block::Para(p) => {
                                for o in &p.objects {
                                    if let Inline::EndnoteRef(id) = o
                                        && !ids.contains(id)
                                    {
                                        ids.push(*id);
                                    }
                                }
                            }
                            Block::Table(t) => {
                                for r in &t.rows {
                                    for c in &r.cells {
                                        collect(&c.blocks, ids);
                                    }
                                }
                            }
                        }
                    }
                }
                let mut order = Vec::new();
                collect(&self.doc.body, &mut order);
                order.iter().filter_map(|id| self.doc.endnotes.iter().find(|n| n.id == *id)).collect()
            }
        };
        if notes.is_empty() {
            return;
        }
        if self.cols.len() > 1 {
            self.finish_column_seps();
        }
        if !self.at_top {
            self.y += self.pending_after;
        }
        self.pending_after = 0.0;
        self.prev = None;
        // After balanced columns the notes start below the longer column, in the first one: Word
        // keeps the section's column width for them.
        if self.cols.len() > 1 {
            self.max_y = self.max_y.max(self.y);
            self.y = self.max_y;
            self.col = 0;
            (self.col_x, self.col_w) = self.cols[0];
        }
        // Word leaves the mandatory paragraph after a final table before document-end endnotes.
        if ids.is_none() {
            self.add_final_table_gap(eng);
        }
        let doc = self.doc;
        // Notes snap to the section's line grid, the separator doesn't (measured in Word).
        let frame = Frame { grid: self.grid, ..Frame::of_box(self.col_w) };
        let (sep_h, _) = self.endnote_separator(eng, false, None);
        let mut prev_last: Option<Arc<ParaLayout>> = None;
        for (i, note) in notes.into_iter().enumerate() {
            let mut tmp = Vec::new();
            let h = layout_unpaged(
                eng,
                doc,
                &note.blocks,
                Story::Endnote(note.id),
                &Path::new(),
                self.col_w,
                &mut Counter::default(),
                None,
                Some(&frame),
                &mut tmp,
            );
            // Notes of plain text run over to the next page line by line, others move whole.
            let split = tmp.iter().all(|it| matches!(it, Item::Para(_)));
            let limit = self.bottom - self.footnote_h + EPS;
            let first_h = match tmp.first() {
                Some(Item::Para(pp)) if split => {
                    let least = match pp.layout.lines.len() {
                        n if !pp.layout.geom.widow_control => n.min(1),
                        n @ 0..=3 => n,
                        _ => 2,
                    };
                    pp.oy + pp.layout.lines[..least].iter().map(|l| l.height).sum::<f32>()
                }
                _ => h,
            };
            if i == 0 {
                // The separator stays with the first line of the notes.
                if self.y + sep_h + first_h > limit && !self.at_top {
                    self.new_page(eng, false);
                }
                let (_, sep) = self.endnote_separator(eng, false, Some((self.col_x, self.y)));
                for it in &sep {
                    self.push(it.clone());
                }
                self.y += sep_h;
                self.at_top = false;
            } else if self.y + first_h > limit && !self.at_top {
                self.continue_endnotes(eng);
            }
            // Consecutive notes share the space between them as paragraphs do.
            let shift = match (&prev_last, tmp.first()) {
                (Some(above), Some(Item::Para(first))) => {
                    let pl = first.layout.clone();
                    let g = &above.geom;
                    let prev = Prev {
                        style: g.style.clone(),
                        contextual: g.contextual,
                        after: g.after,
                        boxed: Some(ParaBox::of(g)),
                        list: None,
                        after_auto: g.after_auto,
                    };
                    let gap = gap_before(Some(&prev), &pl) - g.after;
                    gap - if pl.geom.before_auto { 0.0 } else { pl.geom.before }
                }
                _ => 0.0,
            };
            let mut dy = self.y + shift;
            for it in &tmp {
                let Item::Para(pp) = it else {
                    self.push(offset(it, self.col_x, dy));
                    continue;
                };
                let (mut from, n) = (pp.lines.start as usize, pp.lines.end as usize);
                while split && from < n {
                    let room = self.bottom - self.footnote_h + EPS - (dy + pp.oy + pp.layout.lines[from].top);
                    let take = lines_fitting(pp, from, room);
                    if from + take >= n {
                        break;
                    }
                    if take > 0 {
                        let mut piece = pp.clone();
                        piece.lines = from as u32..(from + take) as u32;
                        self.push(offset(&Item::Para(piece), self.col_x, dy));
                        from += take;
                    }
                    self.continue_endnotes(eng);
                    dy = self.y - pp.oy - pp.layout.lines[from].top;
                    if lines_fitting(pp, from, self.bottom - self.footnote_h + EPS - self.y) == 0 {
                        break;
                    }
                }
                let mut piece = pp.clone();
                piece.lines = from as u32..n as u32;
                self.push(offset(&Item::Para(piece), self.col_x, dy));
            }
            self.y = dy + h;
            self.max_y = self.max_y.max(self.y);
            self.at_top = false;
            prev_last = tmp.iter().rev().find_map(|it| match it {
                Item::Para(pp) => Some(pp.layout.clone()),
                _ => None,
            });
        }
    }

    /// Starts the next page of endnotes beneath the continuation separator.
    fn continue_endnotes(&mut self, eng: &mut Engine) {
        self.new_page(eng, false);
        let (h, _) = self.endnote_separator(eng, true, None);
        let (_, sep) = self.endnote_separator(eng, true, Some((self.col_x, self.y)));
        for it in &sep {
            self.push(it.clone());
        }
        self.y += h;
        self.at_top = false;
    }

    /// The height of the separator paragraphs above endnotes and the lines they draw. Word lays
    /// them out as ordinary paragraphs, without the first one's space before. The line has the
    /// position and thickness of the font's strikeout (measured in Word); the continuation
    /// separator's spans the column.
    fn endnote_separator(&self, eng: &mut Engine, continued: bool, at: Option<(f32, f32)>) -> (f32, Vec<Item>) {
        self.note_separator(eng, &self.doc.endnote_separators[continued as usize], self.col_w, continued, true, at)
    }

    fn note_separator(&self, eng: &mut Engine, blocks: &[Block], width: f32, continued: bool, drop_before: bool, at: Option<(f32, f32)>) -> (f32, Vec<Item>) {
        let mut tmp = Vec::new();
        let mut h = layout_unpaged(eng, self.doc, blocks, Story::Body, &Path::new(), width, &mut Counter::default(), None, None, &mut tmp);
        let before = if drop_before {
            match tmp.first() {
                Some(Item::Para(pp)) if !pp.layout.geom.before_auto => pp.layout.geom.before,
                _ => 0.0,
            }
        } else {
            0.0
        };
        let mut lines = Vec::new();
        for it in &tmp {
            let Item::Para(pp) = it else { continue };
            let Some(Block::Para(para)) = blocks.get(pp.path[0] as usize) else { continue };
            for o in &pp.layout.objs {
                if !matches!(para.objects.get(o.index as usize), Some(Inline::Opaque(xml)) if crate::shape::is_note_separator(xml)) {
                    continue;
                }
                let line = &pp.layout.lines[o.line as usize];
                let sh = &pp.layout.shaped;
                let Some(c) = sh.clusters[line.clusters.start as usize..line.clusters.end as usize].iter().find(|c| c.kind == crate::shape::Kind::Object(o.index)) else { continue };
                let st = &sh.styles[c.style as usize];
                // Word places the rule from the font's strikeout metrics in whole dots:
                // thickness round(size/2048/dot), bottom round((pos - size) likewise).
                let dot = crate::print::dots_to_points(1);
                let (up, thick_pt) = eng.shaper.strikeout(st);
                let scale = 1.0 / dot;
                let thick = (thick_pt * scale + 0.5).floor().max(1.0);
                let bottom = ((up - thick_pt) * scale + 0.5).floor();
                let (mut x, w) = if continued { (0.0, width) } else { (o.x, o.w.min(width)) };
                let mut y = pp.oy - before + line.top + line.baseline - st.shift - (bottom + thick) * dot;
                // Before Word 2013 an auto-spaced separator's height is the larger of its run's
                // and its paragraph mark's single line (measured in Word).
                let mut parts = line.parts;
                parts.before = 0.0;
                if legacy(self.doc)
                    && let LineSpacing::Multiple(k) = pp.layout.geom.line
                    && k > 0.0
                {
                    let pmark = quire_place::from_points(pp.layout.shaped.mark_ascent + pp.layout.shaped.mark_descent);
                    if pmark > 0.0 {
                        let k = f64::from(k);
                        let (run_h, run_desc) = if k <= 1.0 { ((parts.ascent + parts.descent) / k, parts.descent / k) } else { (parts.ascent + parts.descent, parts.descent) };
                        let max_single = run_h.max(pmark);
                        let (new_h, new_desc, new_asc, new_extra) = if k <= 1.0 {
                            let h = max_single * k;
                            let d = run_desc * k;
                            (h, d, h - d, 0.0)
                        } else {
                            let extra = (k - 1.0) * pmark;
                            (max_single + extra, run_desc, max_single - run_desc, extra)
                        };
                        let old_h = parts.height();
                        parts.ascent = new_asc;
                        parts.descent = new_desc;
                        parts.extra = new_extra;
                        parts.lead = 0.0;
                        h += (new_h - old_h) as f32 * dot;
                    }
                }
                if let Some((ox, oy)) = at {
                    x += ox;
                    // The rule sits off the line's whole-dot baseline, which Word rounds itself.
                    let top = quire_place::from_points(oy + pp.oy - before + line.top);
                    let after = if o.line as usize + 1 == pp.layout.lines.len() { quire_place::from_points(pp.after) } else { 0.0 };
                    let base = parts.baseline(top, after) as f32;
                    y = (base - bottom - thick) * dot;
                }
                lines.push(Item::Line { x, y, w, h: thick * dot, color: st.color, style: crate::print::Rule::Plain(BorderStyle::Single), grid: true });
            }
        }
        if let Some((ox, oy)) = at
            && tmp.iter().any(|it| matches!(it, Item::Para(pp) if !pp.layout.shaped.text.is_empty()))
        {
            for it in &tmp {
                lines.push(offset(it, ox, oy - before));
            }
        }
        (h - before, lines)
    }

    /// The room footnotes `ids` need besides those on the page, the last one's first lines at least.
    fn notes_need(&self, eng: &mut Engine, ids: &[u32]) -> f32 {
        let Some((last, before)) = ids.split_last() else { return self.footnote_h };
        if self.note_columns().is_some() {
            let mut all = self.footnotes.clone();
            all.extend_from_slice(ids);
            let head = self.footnote_heights(eng, *last, before.last().or(self.footnotes.last()).copied()).1;
            let area = self.note_area_h(eng, &self.footnote_cont.clone(), &all, Some(head)).unwrap_or(0.0);
            let cap = self.note_cap.get(self.out.pages.len() - 1).copied().flatten();
            return self.footnote_h.max(cap.map_or(area, |cap| area.min(cap)));
        }
        let mut h = if self.footnotes.is_empty() && self.footnote_cont.is_empty() { self.footnote_sep_h(eng, false) } else { self.footnote_h };
        let mut prev = self.footnotes.last().copied();
        for &id in before {
            h += self.footnote_heights(eng, id, prev.replace(id)).0;
        }
        h + self.footnote_heights(eng, *last, prev).1
    }

    /// Where the page ends if `para`, laid out as `pl` with line `from` at `y`, is kept with the next:
    /// before the last line that all settings allow, up to the first that doesn't fit. If there's
    /// none, keep with next is given up first, then keep lines, then widow control (measured in Word).
    fn keep_with_next(&self, eng: &mut Engine, para: &Paragraph, pl: &Arc<ParaLayout>, from: usize, at: usize, next: Option<&Block>, mut y: f32, counter: &Counter) -> Chain {
        let doc = self.doc;
        let mut current = pl.clone();
        let mut text = para;
        let mut from = from;
        let mut ids = Vec::new();
        let mut index = at;
        let mut block = next;
        let mut chain = Chain::default();
        // Each paragraph, the line it starts with here, and whether it may split at all.
        let mut paras: Vec<(Arc<ParaLayout>, usize, bool)> = Vec::new();
        // The paragraph before was already found not to fit a page with this one.
        let broken = self.chain.as_ref().is_some_and(|c| c.broken);
        // Whether the page may end before line `li` of the `step`th, if one of the `full`th didn't fit.
        let may_end = |paras: &[(Arc<ParaLayout>, usize, bool)], step: usize, li: usize, full: usize, level: u8| {
            let (pl, from, splits) = &paras[step];
            let g = &pl.geom;
            if li == *from {
                return if step == 0 { !self.at_top && (level > 0 || !broken) } else { level > 0 };
            }
            if !splits || legacy(doc) && level == 0 && g.keep_next && step != full {
                return false;
            }
            let two_each = li - from >= 2 && pl.lines.len() - li >= 2;
            level > 2 || (level > 1 || !g.keep_lines) && (!g.widow_control || two_each)
        };
        // Line `li` of the last paragraph doesn't fit.
        let ends = |mut chain: Chain, paras: &[(Arc<ParaLayout>, usize, bool)], li: usize| {
            let full = paras.len() - 1;
            for level in 0..4 {
                for step in (0..=full).rev() {
                    let (pl, from, _) = &paras[step];
                    let last = if step == full { li } else { pl.lines.len().saturating_sub(1).max(*from) };
                    if let Some(li) = (*from..=last).rev().find(|&li| may_end(paras, step, li, full, level)) {
                        chain.paras.truncate(step + 1);
                        chain.end = Some(li);
                        chain.broken = level > 0;
                        return chain;
                    }
                }
            }
            chain.broken = true;
            chain
        };
        loop {
            let g = &current.geom;
            let n = current.lines.len();
            let step = paras.len();
            // What follows a page break is on the next page anyway.
            if step > 0 && (g.page_break_before || n > 0 && break_stays(&current, 0) && (y <= self.bottom + EPS || !legacy(doc))) {
                return chain;
            }
            // A forced column break ends the keep chain, but the lines leading up to
            // it can still split. Word 2013+ counts widows up to the break; older
            // modes also count the text beyond it (measured in Word).
            let forced = current.lines.iter().skip(from).position(|l| l.page_break_after || l.column_break_after).map(|k| k + from);
            let need = forced.map(|k| {
                if !current.lines[k].column_break_after {
                    return k + 1;
                }
                let count = if legacy(doc) { n } else { k + 1 };
                let first = if g.keep_lines || g.widow_control && count - from < 4 { count } else { from + if g.widow_control { 2 } else { 1 } };
                first.min(k + 1)
            });
            paras.push((current.clone(), from, forced.is_none()));
            chain.paras.push((index, y));
            for li in from..need.unwrap_or(n) {
                // One not kept with the next only has to start here.
                if step > 0 && !g.keep_next && li > from && may_end(&paras, step, li, step, 0) {
                    chain.paras.pop();
                    return chain;
                }
                // (Their notes need room too.)
                ids.extend(Self::line_footnotes(&current, text, li));
                let line = &current.lines[li];
                if y + self.fit_height(line) > self.bottom - self.notes_need(eng, &ids) + EPS {
                    return ends(chain, &paras, if forced.is_some() { from } else { li });
                }
                y += line.height;
            }
            if step > 0 && !g.keep_next || forced.is_some() {
                chain.paras.pop();
                return chain;
            }
            let Some(b) = block else { return chain };
            index = doc.body.iter().skip(index + 1).position(|o| std::ptr::eq(o, b)).map_or(doc.body.len(), |i| i + index + 1);
            if let Block::Table(t) = b {
                // The start of a table is kept too (measured in Word).
                let tl = crate::table::layout_table(eng, doc, t, Story::Body, &Path::from_slice(&[index as u32]), self.col_w, &mut counter.clone(), None, Some(&self.frame()), g.style.clone());
                let after = if g.contextual && g.style == first_style(doc, block) { 0.0 } else { g.after };
                let need = self.rows_need(eng, t, &tl, 0, index);
                let over = y + after + need > self.bottom - self.notes_need(eng, &ids) + EPS && (need <= self.bottom - self.top + EPS || t.props.float.is_none() && tl.rows.first().is_some_and(|r| r.kept));
                if !over {
                    return chain;
                }
                // If they can't stay together the table goes on from here.
                let li = n.saturating_sub(1).max(from);
                let found = ends(chain.clone(), &paras, li);
                return if found.broken { Chain { broken: true, ..chain } } else { found };
            }
            let Block::Para(np) = b else { return chain };
            let nl = eng.para_layout_grid(doc, np, self.col_w, None, None, &[], self.grid);
            // (The space before a line that is only a break needs no room: measured in Word.)
            let bare = !nl.lines.is_empty() && only_break(&nl, 0);
            // Fit the same contextual gap that placement will leave between the paragraphs.
            let prev = Prev { style: g.style.clone(), contextual: g.contextual, after: g.after, ..Default::default() };
            y += if bare { g.after } else { gap_before(Some(&prev), &nl) };
            // Its own objects may leave its first line no room above the page's end.
            if let Some(line) = nl.lines.first() {
                let (mut excl, mut placed) = (Vec::new(), self.placed_floats.clone());
                floating_images(eng, doc, np, Story::Body, &Path::from_slice(&[index as u32]), 0..usize::MAX, (self.col_x, self.col_w), y, 0.0, &self.frame(), None, &mut Vec::new(), &mut excl, &mut placed);
                // (Word sets no text beside one in less than an inch.)
                let across = |e: &&Excl| e.full || e.x0 - self.col_x < 72.0 && self.col_x + self.col_w - e.x1 < 72.0;
                let mut top = y;
                for e in excl.iter().filter(across) {
                    if e.y0 < top + line.height && e.y1 > top {
                        top = e.y1;
                    }
                }
                if top > y && top + self.fit_height(line) > self.bottom + EPS {
                    paras.push((nl, 0, false));
                    chain.paras.push((index, y));
                    return ends(chain, &paras, 0);
                }
            }
            current = nl;
            text = np;
            from = 0;
            block = next_shown(&doc.body[(index + 1).min(doc.body.len())..]);
        }
    }

    fn place_para(&mut self, eng: &mut Engine, para: &Paragraph, path: Path, counter: &mut Counter, next_from: usize, after: usize) {
        let doc = self.doc;
        let next = next_shown(&doc.body[next_from.min(doc.body.len())..]);
        // Drop cap: split off the leading character, emit its framed Label, and exclude its box.
        let props = doc.styles.resolve_para(&para.props, &doc.numbering);
        let mut drop_cap_para: Option<Paragraph> = None;
        let mut drop_cap_draw: Option<(Arc<str>, crate::DrawStyle, f32, f32, f32, DropCapKind)> = None;
        if let Some(dc) = props.drop_cap
            && let Some(ch) = para.text.chars().next()
            && !ch.is_whitespace()
            && ch != OBJ
        {
            let first_len = ch.len_utf8();
            let para_style = doc.styles.para_style_id(&para.props).map(str::to_owned);
            let cap_style = eng.shaper.draw_style(doc, para_style.as_deref(), &para.props_at(first_len)).0;
            // Word treats framePr as a frame around the run, not as an instruction to enlarge
            // the glyph. Producers that want a large initial encode its size on the run; the
            // frame's wrap height follows that glyph size rather than multiplying it by w:lines.
            let cap_h = (cap_style.size * 1.15).max(12.0);
            let cap_space = units::twips_to_pt(dc.h_space.unwrap_or(120));
            let cap_txt: Arc<str> = if para.text.len() == first_len {
                para.text.as_str().into()
            } else {
                ch.to_string().into()
            };
            let cap_w = eng.shaper.measure(&cap_txt, &cap_style);
            if para.text.len() == first_len {
                // Standalone Word-style 1-char drop cap paragraph: place it and let the next paragraph wrap around it.
                let cap_x = match dc.kind {
                    DropCapKind::Drop => self.col_x,
                    DropCapKind::Margin => (self.col_x - cap_w - cap_space).max(4.0),
                };
                let baseline = self.y + cap_h * 0.82;
                self.push(Item::Label { x: cap_x, baseline, text: cap_txt, style: cap_style });
                if dc.kind == DropCapKind::Drop {
                    self.excl.push(Excl {
                        x0: cap_x,
                        x1: cap_x + cap_w + cap_space,
                        y0: self.y,
                        y1: self.y + cap_h,
                        full: false,
                        side: WrapSide::Right,
                       poly: false,
                       out: 0.0,
                       drawn: false, frame: false,
                   });
                }
                return;
            }
            let mut rest = para.clone();
            rest.remove_range(0, first_len);
            rest.touch();
            drop_cap_para = Some(rest);
            drop_cap_draw = Some((cap_txt, cap_style, cap_w, cap_h, cap_space, dc.kind));
        }
        let para = drop_cap_para.as_ref().unwrap_or(para);
        let label = label_with_props(eng, doc, para, counter, &props);
        eng.column = self.col_w;
        let base = eng.para_layout_grid(doc, para, self.col_w, label.clone(), None, &[], self.grid);
        let pl = base.clone();
        let g = pl.geom.clone();
        // A displayed equation keeps the part of its space before not already supplied
        // by the preceding paragraph, even when it moves to the next page (Word 11–15).
        let equation_gap = if g.before > 0.0 && matches!(pl.shaped.objects.first(), Some(crate::ObjBox::Math { display: Some(_), .. }))
            && para.text.starts_with(quire_model::OBJ)
        {
            gap_before(self.prev.as_ref(), &pl) - gap_with(self.prev.as_ref(), &pl, 0.0)
        } else {
            0.0
        };
        if g.page_break_before && !self.at_top && self.pageless_w.is_none() {
            self.new_page(eng, true);
            self.after_pg_brk = true;
            // From Word 2013 the paragraph's own page break drops its space before too.
            self.explicit_top = legacy(doc);
        }
        // A wrapping shape placed down from its paragraph that would run past the bottom margin
        // takes the paragraph on to the next page with it (Word).
        if !self.at_top && self.pageless_w.is_none() && !legacy(doc) {
            let (top, room) = (self.y, self.bottom - self.top);
            let runs_over = para.objects.iter().any(|o| {
                // (Pictures stay with the page; Word moves them up instead.)
                let (a, h) = match o {
                    Inline::Shape(d) => (d.anchor.as_ref(), d.size().1),
                    _ => (None, 0.0),
                };
                a.is_some_and(|a| a.rel_y == AnchorRel::Paragraph && a.align_y.is_none() && a.wrap != Wrap::None && !a.behind && h < room && top + units::emu_to_pt(a.y) + h > self.bottom + EPS)
            });
            if runs_over {
                self.new_page(eng, false);
            }
        }
        let n0 = pl.lines.len();
        let block = path[0] as usize;
        // Word drops `beforeAutospacing` on the paragraph immediately following a floating table
        // (modes 11-15, `word-text.md`), while preserving the preceding paragraph's space after.
        let after_float_table = block > 0
            && path.len() == 1
            && matches!(&doc.body[block - 1], Block::Table(t) if t.props.float.is_some());
        let auto_before = if pl.geom.before_auto && after_float_table { 0.0 } else { pl.geom.before };
        debug_assert!([self.y, self.bottom, self.footnote_h].into_iter().all(whole), "{} {} {}", self.y, self.bottom, self.footnote_h);
        // What's left of its space before under the paragraph above, if it doesn't start a page.
        let kept_before = (!self.at_top).then(|| gap_with(self.prev.as_ref(), &pl, auto_before) - gap_with(self.prev.as_ref(), &pl, 0.0));
        // Breaks opening the paragraph stand on bare lines: its space before, borders, label and
        // first-line indent go with the text after them (measured in Word).
        let lead = if self.pageless_w.is_none() { pl.lead } else { 0 };
        let gap = |s: &Self| -> f32 {
            if lead > 0 {
                if s.at_top { 0.0 } else { gap_with(s.prev.as_ref(), &pl, 0.0) }
            } else if s.at_top {
                // Space before is dropped at the top of a page the text flowed onto, or after an
                // explicit page break under `suppressSpBfAfterPgBrk`.
                let drop = !s.explicit_top
                    || (s.after_pg_brk && doc.settings.suppress_sp_bf_after_pg_brk);
                if drop {
                    equation_gap
                } else if pl.geom.before_auto && (path.as_slice() == [0] || after_float_table) {
                    0.0
                } else if let Some(c) = &s.carry {
                    // Consolidated with the space after left before the break, unless they add up.
                    let same = c.style == pl.geom.style;
                    if pl.geom.contextual && same {
                        0.0
                    } else {
                        space_left(auto_before, if pl.geom.cumulative_spacing { 0.0 } else { c.after })
                    }
                } else {
                    auto_before
                }
            } else {
                gap_with(s.prev.as_ref(), &pl, auto_before)
            }
        };
        // Keep rules decide whether to start on the next page.
        if !self.at_top {
            let before = gap(self);
            let lines_need = |ls: &[crate::LineBox]| -> f32 {
                match ls.split_last() {
                    Some((last, init)) => init.iter().map(|l| l.height).sum::<f32>() + self.fit_height(last),
                    None => 0.0,
                }
            };
            // (The mark of a section's end after a line break needs no room: measured in Word.)
            let marks = para.section.is_some() && n0 > 1 && pl.lines[n0 - 1].clusters.is_empty();
            let n0 = n0 - usize::from(marks);
            // Keep lines together only up to the first forced break. The lines after
            // it need no space in this column (measured in Word, modes 11, 14 and 15).
            let n0 = if g.keep_lines {
                pl.lines[..n0].iter().position(|l| l.page_break_after || l.column_break_after).map_or(n0, |i| i + 1)
            } else {
                n0
            };
            // A line that is only a break with more after it needs no room below the ones above, but
            // before Word 2013 has to start on the page (measured in Word).
            let above_break = |ls: &[crate::LineBox]| {
                let k = (1..ls.len()).find(|&i| break_stays(&pl, i))?;
                Some(if legacy(doc) { ls[..k].iter().map(|l| l.height).sum() } else { lines_need(&ls[..k]) })
            };
            // (The space before a line that is only a break needs no room: measured in Word.)
            let need = if !pl.lines.is_empty() && only_break(&pl, 0) { 0.0 } else { before }
                + if let Some(h) = above_break(&pl.lines[..if g.keep_lines { n0 } else if g.widow_control { n0.min(2) } else { 1 }]) {
                    h
                } else if g.keep_lines {
                    lines_need(&pl.lines[..n0])
                } else {
                    // Orphan control keeps two lines together, unless the first ends in a
                    // page or column break and the second goes on anyway.
                    let first_breaks = pl.lines.first().is_some_and(|l| l.page_break_after || l.column_break_after);
                    let blocked = pl.lines.len() > 1 && self.blocked(self.y + before, self.y + before + pl.lines[0].height + pl.lines[1].height);
                    let k = if g.widow_control && !first_breaks && !blocked { n0.min(2) } else { 1 };
                    lines_need(&pl.lines[..k])
                };
            // A kept paragraph has to fit with both borders. A forced
            // break can leave the bottom border in a later column.
            let need = if g.keep_lines && lead == 0 && has_borders(&g.borders) {
                let prev = self.prev.as_ref().and_then(|p| p.boxed.as_ref());
                let join = border_join(doc, &pl, prev, next, before);
                need + join.top_pad + if n0 == pl.lines.len() || legacy(doc) { join.bottom_pad } else { 0.0 }
            } else { need };
            let on_page = self.y <= self.bottom + EPS;
            let stays = !pl.lines.is_empty() && break_stays(&pl, 0) && (on_page || !legacy(doc))
                || on_page && para.section.is_some() && para.text.is_empty() && para.objects.is_empty();
            let y = self.y + before;
            if !self.chain.as_ref().is_some_and(|c| c.covers(block, y)) && g.keep_next {
                self.note_chain_used |= self.note_trial;
                self.chain = Some(self.keep_with_next(eng, para, &pl, 0, block, next, y, counter));
            }
            let chain = self.chain.as_ref().filter(|c| c.covers(block, y));
            let over = if let Some(chain) = chain {
                chain.end_in(block) == Some(0)
            } else {
                let ids: Vec<u32> = if g.keep_lines { (0..n0).flat_map(|i| Self::line_footnotes(&pl, para, i)).collect() } else { Vec::new() };
                self.y + need > self.bottom - self.notes_need(eng, &ids) + EPS
            };
            if over && !stays {
                self.advance(eng, false);
            }
        }
        let before = gap(self);
        // Before Word 2013, balanced columns make room for the space before their first paragraph
        // though it isn't drawn (measured in Word).
        if let Some(bottom) = self.balance
            && self.at_top && self.col > 0 && lead == 0 && self.region_top <= self.top + EPS && legacy(doc)
        {
            self.bottom = bottom - (g.before - before);
        }
        let own_before = if lead > 0 {
            0.0
        } else if let Some(b) = kept_before {
            b
        } else if !self.explicit_top || (self.after_pg_brk && doc.settings.suppress_sp_bf_after_pg_brk) {
            // Rule 16 (`word-text.md`): space before dropped at a page break still rounds in rule 14.
            if g.cumulative_spacing { auto_before } else { space_left(auto_before, self.above_after) }
        } else {
            before
        };
        let above_gap = self.y;
        self.y += before;
        let chain_y = self.y;
        if self.at_top && g.keep_next {
            self.note_chain_used |= self.note_trial;
            self.chain = Some(self.keep_with_next(eng, para, &pl, 0, block, next, self.y, counter));
        }
        // `suppressTopSpacing` leaves the first line of a page 9.6 pt of a line height set in points,
        // or of the part of an exact one above the baseline (measured in Word).
        if doc.settings.suppress_top_spacing && self.at_top && self.pageless_w.is_none() {
            let above = match pl.geom.line {
                LineSpacing::AtLeast(l) => l as f32 / 20.0,
                LineSpacing::Exact(l) => l as f32 / 20.0 * 0.8,
                _ => 0.0,
            };
            self.y -= snap_points((above - 9.6).max(0.0));
        }
        // Before Word 2013, or in a column starting below the page's top, text after an opening break
        // keeps the paragraph's space before, less the previous paragraph's space after.
        let lead_before = if lead > 0 {
            let after = gap_with(self.prev.as_ref(), &pl, 0.0);
            (gap_with(self.prev.as_ref(), &pl, g.before) - after).max(0.0)
        } else {
            0.0
        };
        // How far up a paragraph that is only a break draws its bare line, though its space before
        // still counts for what fits on the page.
        let bare = self.pageless_w.is_none() && !pl.lines.is_empty() && only_break(&pl, 0);
        let bare_up = if self.at_top { before } else { before - gap_with(self.prev.as_ref(), &pl, 0.0) };
        let open_box = self.open_box.take();
        // (The box takes in the space before the page break dropped, running up into the margin.)
        let (above, join_gap) = match &open_box {
            Some((b, after)) if self.prev.is_none() => (Some(b), before.max(g.before - after)),
            _ => (self.prev.as_ref().and_then(|p| p.boxed.as_ref()), before - gap_with(self.prev.as_ref(), &pl, 0.0)),
        };
        let mut join = if lead == 0 { border_join(doc, &pl, above, next, join_gap) } else { BorderJoin::default() };
        if join.joined && self.prev.is_none() {
            // A line between paragraphs has no room above it there.
            join.top_pad = join.top_line;
        }
        if !bare {
            self.y += join.top_pad;
        }
        if let Some((cap_txt, cap_style, cap_w, cap_h, cap_space, kind)) = drop_cap_draw {
            let cap_x = match kind {
                DropCapKind::Drop => self.col_x + g.left,
                DropCapKind::Margin => (self.col_x - cap_w - cap_space).max(4.0),
            };
            let baseline = self.y + cap_h * 0.82;
            self.push(Item::Label { x: cap_x, baseline, text: cap_txt, style: cap_style });
            if kind == DropCapKind::Drop {
                self.excl.push(Excl {
                    x0: cap_x,
                    x1: cap_x + cap_w + cap_space,
                    y0: self.y,
                    y1: self.y + cap_h,
                    full: false,
                    side: WrapSide::Right,
                   poly: false,
                   out: 0.0,
                   drawn: false, frame: false,
               });
            }
        }
        let anchors: Vec<usize> = para
            .text
            .match_indices(OBJ)
            .zip(&para.objects)
            .filter(|(_, o)| matches!(o, Inline::Image(Image { anchor: Some(_), .. })) || matches!(o, Inline::Shape(d) if d.anchor.is_some()))
            .map(|((at, _), _)| at)
            .collect();
        let float_anchor_only = path.len() == 1
            && path[0] as usize + 1 == doc.body.len()
            && !anchors.is_empty()
            && para.text.chars().all(|c| c == PAGE_BREAK || c == OBJ || c.is_whitespace());
        self.place_para_loop(eng, ParaRun {
            para,
            path,
            after,
            next_from,
            label,
            base,
            pl,
            lead,
            join,
            own_before,
            bare,
            bare_up,
            lead_up: 0.0,
            wrap_before: bare_up,
            start: 0,
            page_ends: Vec::new(),
            anchors,
            late: usize::MAX,
            rewrapped: false,
            float_anchor_only,
            above_gap,
            chain_y,
            lead_before,
            before,
        }, counter)
    }

    /// Goes on with a paragraph stopped at the top of a page.
    fn place_para_cont(&mut self, eng: &mut Engine, cont: &ParaCont, counter: &mut Counter) {
        eng.joined = cont.joined.clone();
        self.place_para_loop(eng, ParaRun {
            para: &cont.para,
            path: cont.path.clone(),
            after: cont.after,
            next_from: cont.next_from,
            label: cont.label.clone(),
            base: cont.base.clone(),
            pl: cont.pl.clone(),
            lead: cont.lead,
            join: cont.join,
            own_before: cont.own_before,
            bare: cont.bare,
            bare_up: cont.bare_up,
            lead_up: cont.lead_up,
            wrap_before: cont.wrap_before,
            start: cont.start,
            page_ends: cont.page_ends.clone(),
            anchors: cont.anchors.clone(),
            late: cont.late,
            rewrapped: cont.rewrapped,
            float_anchor_only: cont.float_anchor_only,
            above_gap: cont.above_gap,
            chain_y: cont.chain_y,
            lead_before: cont.lead_before,
            before: cont.before,
        }, counter);
        eng.joined = None;
    }

    fn place_para_loop(&mut self, eng: &mut Engine, run: ParaRun, counter: &mut Counter) {
        let doc = self.doc;
        let ParaRun {
            para,
            path,
            after,
            next_from,
            label,
            mut base,
            mut pl,
            lead,
            mut join,
            own_before,
            bare,
            bare_up,
            mut lead_up,
            mut wrap_before,
            mut start,
            mut page_ends,
            anchors,
            mut late,
            mut rewrapped,
            float_anchor_only,
            above_gap,
            chain_y,
            lead_before,
            before,
        } = run;
        let next = next_shown(&doc.body[next_from.min(doc.body.len())..]);
        let g = pl.geom.clone();
        let block = path[0] as usize;
        // Where floating images were placed for: (page count, column, excl len, placed_floats len).
        let mut floats_at: Option<(usize, usize, usize, usize)> = None;
        let mut floats: Vec<Item> = Vec::new();
        // Lay this part out again now that `late` is known.
        let mut retry = false;
        // Stop at the top of a page while its notes are settled, keeping
        // everything the loop needs to go on from there. A paragraph with
        // floating objects goes on whole: its floats wrap the text above
        // them, which a settled page can no longer change.
        macro_rules! stop_at_page_top {
            () => {
                if self.note_stop.is_some_and(|lim| self.out.pages.len() > lim) && anchors.is_empty() {
                    self.note_cont = Some(ParaCont {
                        para: para.clone(),
                        path: path.clone(),
                        after,
                        next_from,
                        label: label.clone(),
                        base: base.clone(),
                        pl: pl.clone(),
                        lead,
                        join,
                        own_before,
                        bare,
                        bare_up,
                        lead_up,
                        wrap_before,
                        start,
                        page_ends: page_ends.clone(),
                        anchors: anchors.clone(),
                        late,
                        rewrapped,
                        float_anchor_only,
                        above_gap,
                        chain_y,
                        lead_before,
                        before,
                        joined: eng.joined.clone(),
                    });
                    return;
                }
            };
        }
        stop_at_page_top!();
        loop {
            // The paragraph may have moved on to a wider or narrower column.
            if start == 0 && base.width != self.col_w {
                base = eng.para_layout_grid(doc, para, self.col_w, label.clone(), None, &[], self.grid);
                pl = base.clone();
            }
            if start == 0 && (retry || floats_at.is_none_or(|(pg, col, _, _)| (pg, col) != (self.out.pages.len(), self.col))) {
                if let Some((pg, _, mark, pmark)) = floats_at
                    && pg == self.out.pages.len()
                {
                    self.excl.truncate(mark);
                    self.placed_floats.truncate(pmark);
                }
                if floats_at.is_none_or(|(pg, col, ..)| (pg, col) != (self.out.pages.len(), self.col)) {
                    let pushed = self.pushed.contains(&(path[0] as usize, self.out.pages.len()));
                    late = anchors.first().copied().filter(|_| pushed && !self.at_top).unwrap_or(usize::MAX);
                }
                floats.clear();
                page_ends.clear();
                let wrap_after = legacy_wrap_after(doc, &base, next, false, None);
                floats_at = Some((self.out.pages.len(), self.col, self.excl.len(), self.placed_floats.len()));
                pl = self.wrap_para(eng, para, &path, &base, label.clone(), wrap_before, wrap_after, late, &join, &mut floats);
            } else if start > 0 && (retry || floats_at.is_none_or(|(pg, col, ..)| (pg, col) != (self.out.pages.len(), self.col))) {
                // The rest of a paragraph on a new page or column.
                let here = (self.out.pages.len(), self.col);
                match floats_at {
                    Some((pg, col, mark, pmark)) if (pg, col) == here => {
                        self.excl.truncate(mark);
                        self.placed_floats.truncate(pmark);
                    }
                    _ => late = usize::MAX,
                }
                floats_at = Some((here.0, here.1, self.excl.len(), self.placed_floats.len()));
                floats.clear();
                let from = pl.lines[start].bytes.start as usize;
                if anchors.iter().any(|a| (from..late).contains(a)) {
                    let fr = self.frame();
                    floating_images(eng, doc, para, Story::Body, &path, from..late, (self.col_x, self.col_w), self.y, if start == lead { lead_up } else { 0.0 }, &fr, None, &mut floats, &mut self.excl, &mut self.placed_floats);
                }
                if !self.excl.is_empty() && page_ends.is_empty() {
                    let ends: Vec<usize> = pl.lines[..start].iter().map(|l| l.clusters.end as usize).collect();
                    let wrap_after = legacy_wrap_after(doc, &base, next, false, None);
                    let mut plain = crate::para::break_lines_from(pl.shaped.clone(), g.clone(), self.col_w, label.clone(), &ends);
                    let bare = plain.clone();
                    let down = plain.lines[start].top;
                    for _ in 0..64 {
                        let mut bands = self.bands(0.0, plain.height - down + wrap_after, down);
                        for b in &mut bands {
                            b.top = b.top.max(down);
                        }
                        if bands.is_empty() {
                            break;
                        }
                        let next = crate::para::break_lines_wrapped(pl.shaped.clone(), g.clone(), self.col_w, label.clone(), &bands, &[], &ends, [0.0, wrap_after]);
                        let grew = next.height > plain.height;
                        plain = next;
                        rewrapped = true;
                        if !grew {
                            break;
                        }
                    }
                    if rewrapped {
                        pl = Arc::new(if self.no_room(para, &plain, start) { bare } else { plain });
                    }
                } else if std::mem::take(&mut rewrapped) {
                    // It was wrapped around an object that goes in a later column.
                    let ends: Vec<usize> = pl.lines[..start].iter().map(|l| l.clusters.end as usize).collect();
                    pl = Arc::new(crate::para::break_lines_from(pl.shaped.clone(), g.clone(), self.col_w, label.clone(), &ends));
                }
            }
            retry = false;
            let n = pl.lines.len();
            // A paragraph continuing at the top of a new page drops the space its first line kept
            // to clear floats on the previous page.
            let skip_gap = if start > 0 && start < n && self.at_top && !rewrapped { pl.lines[start].gap } else { 0.0 };
            if start > 0 && start < n && self.at_top && g.keep_next && self.chain.is_none() {
                self.note_chain_used |= self.note_trial;
                self.chain = Some(self.keep_with_next(eng, para, &pl, start, block, next, self.y, counter));
            }
            // Where the page ends if this paragraph is kept with others.
            let chain_y = if start == 0 { chain_y } else { self.y };
            let planned = self.chain.as_ref().filter(|c| c.covers(block, chain_y)).and_then(|c| c.end_in(block)).filter(|&k| k > start);
            // Fit as many lines as the page holds.
            let mut end = start;
            let mut yy = self.y;
            let mut notes_h = 0.0;
            // The first lines that go together.
            let unit = match n {
                1 => 1,
                2 | 3 if g.widow_control => n,
                _ if g.widow_control => 2,
                _ => 1,
            };
            // Per placed line: its notes, their height and notes moved on whole to the next page.
            let mut line_notes: Vec<(Vec<u32>, f32, Vec<u32>, bool)> = Vec::new();
            while end < n {
                let lift = if end == start { skip_gap } else { 0.0 };
                let h = pl.lines[end].height - lift;
                // Before Word 2013 even a line that splits the paragraph must
                // leave room for its bottom border, drawn only at the end.
                let fit_h = self.fit_height(&pl.lines[end]) - lift
                    + if end + 1 == n || legacy(doc) { join.bottom_pad } else { 0.0 };
                let mut ids = Self::line_footnotes(&pl, para, end);
                ids.retain(|id| !self.footnotes.contains(id));
                // Reserve the reference paragraph's space after before deciding whether
                // its note fits whole or must split. From Word 2013 on, later paragraphs
                // above the notes need their space after as well (measured in Word).
                let above_notes = end + 1 == n && (!ids.is_empty() || doc.settings.compat_mode >= 15 && self.footnote_h + notes_h > 0.0);
                let fit_h = if above_notes { fit_h.max(h + g.after) } else { fit_h };
                // In columns from Word 2013, a note takes the room its area grows by, not
                // its whole height: the area is balanced across the columns.
                let area = self.note_columns().is_some();
                let mut extra = 0.0;
                if !area && !ids.is_empty() && self.footnotes.is_empty() && self.footnote_cont.is_empty() && line_notes.iter().all(|l| l.0.is_empty()) {
                    extra += self.footnote_sep_h(eng, false);
                }
                // Notes go beside their line whole, or split when at least their head fits (a
                // widow-controlled note paragraph doesn't split under 2+2 lines): only the head
                // is kept free and the notes fill what the text leaves. If a note already starts
                // on this page (even on an earlier line), a later note that can't start here
                // moves on whole without taking its reference with it (Word).
                let room = self.bottom - self.footnote_h - notes_h - yy - fit_h + EPS;
                let mut deferred = Vec::new();
                // Before Word 2013, lines that could only move with their whole paragraph stay even
                // if their note has to move on, when the last paragraph with a note on the page
                // couldn't split either. So does a line whose first note fits (measured in Word).
                let noted = !self.footnotes.is_empty() && !self.noted_splits || line_notes.iter().any(|l| !l.0.is_empty());
                let stays = legacy(doc) && start == 0 && !self.at_top && noted && end < unit;
                let room = if stays { room - pl.lines[end + 1..unit].iter().map(|l| l.height).sum::<f32>() } else { room };
                let split_before = self.note_split || line_notes.iter().any(|l| l.3);
                let mut split = false;
                let mut prev = line_notes.iter().rev().find_map(|l| l.0.last()).or(self.footnotes.last()).copied();
                if line_notes.iter().any(|l| !l.2.is_empty()) {
                    deferred = std::mem::take(&mut ids);
                }
                let before_ids: Vec<u32> = self.footnotes.iter().copied().chain(line_notes.iter().flat_map(|l| l.0.iter().copied())).collect();
                let reserved = self.footnote_h + notes_h;
                for k in 0..ids.len() {
                    let (h, head) = self.footnote_heights(eng, ids[k], prev.replace(ids[k]));
                    // What this line's notes so far add to the room kept for notes, whole
                    // and with the last of them split at its head.
                    let (whole, head_room) = if area {
                        let whole = (self.note_area_for(eng, &before_ids, &ids[..=k], None) - reserved).max(0.0);
                        // Settling decides the fit in columns, so the head area
                        // is only asked for when a note may be rejected.
                        let head_room = if self.note_reject {
                            (self.note_area_for(eng, &before_ids, &ids[..=k], Some(head)) - reserved).max(0.0)
                        } else {
                            0.0
                        };
                        (whole, head_room)
                    } else {
                        (extra + h, extra + head)
                    };
                    if area && !self.note_reject {
                        // In columns the note goes in the page's one area whole: whether
                        // it fits is whether the page's text fits above the area, which
                        // settling the page decides, not the room below this line in
                        // its column. A note too long for the area the text leaves
                        // runs on to the next page when drawn. While the page is
                        // settled with its last note splitting, the area is capped
                        // and the note splits to fill the cap instead of growing it.
                        let cap = self.note_cap.get(self.out.pages.len() - 1).copied().flatten();
                        if let Some(cap) = cap.filter(|cap| reserved + whole > cap + EPS) {
                            extra = (cap - reserved).max(0.0);
                            split = true;
                            deferred = ids.split_off(k + 1);
                            break;
                        }
                        extra = whole;
                    } else if self.note_reject && area && reserved + whole > self.note_reserve.get(self.out.pages.len() - 1).copied().unwrap_or(0.0) + EPS && self.bottom - (reserved + whole) < self.max_y - EPS {
                        // The area would rise into text already placed in an earlier
                        // column: the reference goes on to the next column or page
                        // with its note whole, as Word does when a page fills.
                        extra = f32::INFINITY;
                        break;
                    } else if split_before {
                        // Nothing more fits beside a note that already runs over.
                        extra = f32::INFINITY;
                        break;
                    } else if whole <= room {
                        extra = whole;
                    } else if doc.settings.compat_mode >= 15 && k + 1 < ids.len() && !(end == start && self.at_top) {
                        // From Word 2013 on only the last note of a line runs over, unless the line
                        // starts the page (measured in Word).
                        extra = f32::INFINITY;
                        break;
                    } else if head_room <= room {
                        extra = head_room;
                        split = true;
                        deferred = ids.split_off(k + 1);
                        break;
                    } else if stays || k > 0 && legacy(doc) {
                        deferred = ids.split_off(k);
                        break;
                    } else {
                        extra = whole;
                        break;
                    }
                }
                // A line that is only a break with more after it stays on a full page, before Word 2013
                // unless it starts below the bottom margin (after a line whose spacing hangs past
                // it): then it moves on, and starts another page there (measured in Word).
                // A section mark alone stays on a full page, including the empty final line
                // after a manual line break. The preceding break itself must still fit.
                let section_mark = para.section.is_some() && end + 1 == n && pl.lines[end].clusters.is_empty();
                let room = self.bottom - self.footnote_h - notes_h - extra;
                // (The space before a line that is only a break needs no room: measured in Word.)
                let line_top = if end == 0 && only_break(&pl, 0) { yy - before } else { yy };
                // One 1/4096 pt too many moves the line to the next page (measured in Word).
                let fits = break_stays(&pl, end) && (line_top <= room + EPS || !legacy(doc)) || section_mark || line_top + fit_h <= room + EPS && (self.footnote_defer.is_empty() || self.at_top);
                if !fits {
                    // A floating table can fill a page while the body cursor is still at
                    // the top. A line clearing it can move on, unlike an oversized first
                    // line on an empty page (which must be placed to make progress).
                    let clears_table = pl.lines[end].gap > lift && self.out.tables.last().is_some_and(|t| t.page == self.page_no());
                    // So can what's left of a note.
                    if end != start || !self.at_top || clears_table || !self.footnote_cont.is_empty() {
                        break;
                    }
                }
                if !extra.is_finite() {
                    extra = 0.0;
                }
                yy += h;
                notes_h += extra;
                let stop = (!deferred.is_empty() || line_notes.iter().any(|l| !l.2.is_empty())) && !(stays && end + 1 < unit);
                line_notes.push((ids, extra, deferred, split));
                end += 1;
                // A split note takes the rest of the page: the text stops as soon as widow control
                // lets it (measured in Word).
                let may_stop = !g.widow_control || end == n || (start > 0 || end >= 2) && n - end >= 2;
                if stop || may_stop && line_notes.iter().any(|l| l.3) {
                    break;
                }
                if self.pageless_w.is_none() && (pl.lines[end - 1].page_break_after || pl.lines[end - 1].column_break_after) {
                    break;
                }
            }
            let planned = planned.is_some_and(|k| k <= end) && {
                end = planned.unwrap_or(end);
                line_notes.truncate(end - start);
                true
            };
            // Widow and orphan control.
            let broke_on_char = end > start && (pl.lines[end - 1].page_break_after || pl.lines[end - 1].column_break_after);
            let blocked = end < n && end > start && self.blocked(yy - pl.lines[end - 1].height, yy + pl.lines[end].height);
            if end < n && g.widow_control && !broke_on_char && n >= 2 && !blocked && !planned {
                // A first line that sent a note on to the next page keeps the second line with it
                // when that one's text fits (and it has no notes of its own) rather than moving
                // the paragraph (Word).
                // The last note it keeps may split down to its head to make room.
                let deferred_first = start == 0 && end == 1 && line_notes.first().is_some_and(|l| !l.2.is_empty() && !l.3);
                let shrink = if deferred_first && let Some(&last) = line_notes[0].0.last() {
                    let before: Vec<u32> = self.footnotes.iter().copied().chain(line_notes[0].0[..line_notes[0].0.len() - 1].iter().copied()).collect();
                    self.note_split_shrink(eng, &before, last)
                } else {
                    0.0
                };
                let fit2 = if n > 1 { self.fit_height(&pl.lines[1]) } else { 0.0 };
                // A note that fits whole splits after all when the paragraph couldn't stay on the
                // page otherwise, or its line would go on with the paragraph's last one (measured in
                // Word).
                let least = if n == 3 { 3 } else { 2 };
                let widow = end + 1 == n && line_notes.last().is_some_and(|l| !l.0.is_empty());
                let least = if start == 0 && end < least { least } else if widow { n } else { 0 };
                let kept = end < least
                    && !self.at_top
                    && line_notes.iter().all(|l| l.2.is_empty() && !l.3)
                    && (end..least).all(|k| Self::line_footnotes(&pl, para, k).is_empty())
                    && line_notes.iter().rev().find_map(|l| l.0.last()).copied().is_some_and(|last| {
                        let mut before: Vec<u32> = self.footnotes.iter().copied().chain(line_notes.iter().flat_map(|l| l.0.iter().copied())).collect();
                        before.pop();
                        let shrink = self.note_split_shrink(eng, &before, last);
                        let more: f32 = pl.lines[end..least - 1].iter().map(|l| l.height).sum::<f32>() + self.fit_height(&pl.lines[least - 1]);
                        let fits = shrink > 0.0 && yy + more <= self.bottom - self.footnote_h - (notes_h - shrink) + EPS;
                        if fits && let Some(l) = line_notes.iter_mut().rev().find(|l| !l.0.is_empty()) {
                            l.1 -= shrink;
                            l.3 = true;
                        }
                        fits
                    });
                if kept {
                    line_notes.resize_with(least, Default::default);
                    end = least;
                } else if deferred_first
                    && !self.at_top
                    && Self::line_footnotes(&pl, para, 1).is_empty()
                    && yy + fit2 <= self.bottom - self.footnote_h - (notes_h - shrink) + EPS
                {
                    if yy + fit2 > self.bottom - self.footnote_h - notes_h + EPS {
                        line_notes[0].1 -= shrink;
                        line_notes[0].3 = true;
                    }
                    line_notes.push((Vec::new(), 0.0, Vec::new(), false));
                    end = 2;
                } else if start == 0 && end == 1 && !self.at_top {
                    end = 0;
                } else if (n - end == 1 || !legacy(doc) && pl.lines[end].column_break_after) && (end - start > 2 || end - start == 2 && !self.at_top) {
                    end -= 1;
                    // Moving a line on for the widow would leave the first line alone: a
                    // three-line paragraph can't split, so all of it moves (Word).
                    if start == 0 && end == 1 {
                        end = 0;
                    }
                }
            }
            // Word normally moves the whole hyphenated line. With the 2013 behaviour
            // explicitly disabled, rebreak just the word and refit for widows and notes.
            if end < n && !doc.settings.allow_hyphenation_at_track_bottom && (doc.settings.compat_mode == 0 || doc.settings.compat_mode >= 15) {
                if end > start + 1 && pl.lines[end - 1].hyphen {
                    let last = &pl.lines[end - 1];
                    if doc.settings.reflow_track_bottom_word
                        && (Arc::ptr_eq(&pl, &base) || !page_ends.is_empty())
                        && !page_ends.contains(&(end - 1))
                        && pl.shaped.clusters[last.clusters.end as usize].hyphen == crate::shape::HYPH_AUTO
                    {
                        page_ends.push(end - 1);
                        pl = Arc::new(crate::para::break_lines_at_page_ends(
                            pl.shaped.clone(), g.clone(), pl.width, label.clone(), &[], &page_ends,
                        ));
                        continue;
                    }
                    end -= 1;
                }
            }
            // The line of an object that waits goes with it.
            if late != usize::MAX
                && let Some(k) = pl.lines.iter().position(|l| l.bytes.end as usize > late)
                && k < end
                && (k > start || !self.at_top)
            {
                end = k.max(start);
            }
            // One placed here whose line isn't: again without it.
            if end > start && end < n && !float_anchor_only {
                let next = pl.lines[end].bytes.start as usize;
                if let Some(&a) = anchors.iter().find(|&&a| a >= next && a < late) {
                    if start == 0
                        && a == anchors[0]
                        && let Some(f) = self.raised(path[0]).cloned()
                    {
                        self.last_float = Some(Raised { page: f.page + 1, ..f });
                    } else if start == 0 {
                        self.last_float = None;
                    }
                    late = a;
                    retry = true;
                    continue;
                }
            }
            // Lines widow control moved on take their notes along.
            line_notes.truncate(end - start);
            let notes_h: f32 = line_notes.iter().map(|l| l.1).sum();
            if end > start {
                let oy = self.y - pl.lines[start].top - skip_gap;
                let bottom_y = oy + pl.lines[end - 1].top + pl.lines[end - 1].height;
                let mut decor = Vec::new();
                if start < lead || (start == 0 && bare) {
                    if let Some(color) = g.shading {
                        // The bare lines a paragraph opens with are shaded on the printer
                        // grid with the usual 12 dots of side room, like any other paragraph
                        // shading (Word 70.584/72.02 in tdf153964_numberingAfterBreak14,
                        // where a plain 1.5 pt room gave 70.5/72.0); their borders and the
                        // room for them still go with the text after the breaks.
                        let left = g.left + g.first.min(0.0);
                        let dot = |pt: f32| quire_place::dots(quire_place::from_points(pt));
                        let to_pt = crate::print::dots_to_points;
                        let (l, r) = (dot(self.col_x + left) - SIDE_ROOM_DOTS, dot(self.col_x + pl.width - g.right) + SIDE_ROOM_DOTS);
                        let (t, b) = (dot(self.y - bare_up), dot(bottom_y - bare_up));
                        if r > l && b > t {
                            decor.push(Item::grid_shading(to_pt(l), to_pt(t), to_pt(r - l), to_pt(b - t), color, g.shade_pattern));
                        }
                    }
                } else {
                    let decor_before = own_before + if lead == 0 { join.top_pad } else { 0.0 };
                    let decor_after = space_after(doc, &pl, next, false, None) + join.bottom_pad;
                    para_decor(&pl, start..end, self.col_x, self.y, bottom_y, start == lead, end == n, None, false, (0.0, 0.0), &join, [decor_before, decor_after], &mut decor);
                    if end == n {
                        run_in_border(eng, doc, para, &pl, self.col_x, bottom_y, &mut decor);
                    }
                }
                for d in decor {
                    self.push(d);
                }
                for it in std::mem::take(&mut floats) {
                    self.push(it);
                }
                let after = space_after(doc, &pl, next, false, None);
                // A top/bottom border's room rounds in the baseline rule like space
                // before/after, not as part of the line's top (measured in Word).
                let before = own_before + if start == lead && lead == 0 { join.top_pad } else { 0.0 };
                let after = after + if end == n { join.bottom_pad } else { 0.0 };
                let place = ParaPlace { story: Story::Body, path: path.clone(), layout: pl.clone(), lines: start as u32..end as u32, x: self.col_x, oy, before, after };
                self.push(Item::Para(place.clone()));
                if let Some(ln) = self.sect.line_numbers
                    && !pl.geom.suppress_line_numbers
                {
                    let count_by = ln.count_by.max(1) as u32;
                    let dist = ln.distance.map(units::twips_to_pt).unwrap_or_else(|| if self.cols.len() > 1 { 9.36 } else { 18.0 });
                    let mut ln_style = None;
                    for li in start..end {
                        if self.line_num == 0 {
                            self.line_num = ln.start.max(1);
                        }
                        let num = self.line_num;
                        self.line_num += 1;
                        if num % count_by == 0 {
                            let style = ln_style
                                .get_or_insert_with(|| {
                                    // As ordinary text, in the style of that name (measured in Word).
                                    let named = doc.styles.styles.iter().find(|s| s.name.eq_ignore_ascii_case("line number"));
                                    let cp = CharProps { style: named.map(|s| s.id.clone()), ..Default::default() };
                                    eng.shaper.draw_style(doc, doc.styles.para_style_id(&ParaProps::default()), &cp).0
                                })
                                .clone();
                            let text: Arc<str> = num.to_string().into();
                            // A line right of a wrapped float has its number beside the float, others at
                            // the margin, whatever their alignment and indents, as do all lines of
                            // right-to-left paragraphs (measured in Word, modes 11, 14 and 15).
                            let l = &pl.lines[li];
                            let (from, to) = (oy + l.top + l.gap, oy + l.top + l.height);
                            // (Also where an indent clears the float.)
                            let cleared = || {
                                let on_line = self.excl.iter().filter(|e| !e.poly && e.y0 < to - EPS && e.wrap_bottom() > from + EPS);
                                on_line.map(|e| e.x1 - self.col_x).filter(|&x| x <= l.left + EPS).fold(0.0, f32::max)
                            };
                            let edge = match l.beside.iter().find(|s| s.1 >= l.left) {
                                _ if pl.geom.bidi => 0.0,
                                Some(s) if s.0.is_finite() => s.0,
                                _ => cleared(),
                            };
                            let width = (edge == 0.0 && l.beside.is_empty() && l.pic_baseline.is_none())
                                .then(|| style.line_number_width(&text)).flatten();
                            let lx = if let Some(width) = width {
                                // Word rounds the column edge and distance separately.
                                crate::print::dots_to_points(place.edge() - quire_place::dots(quire_place::from_points(dist)) - width)
                            } else {
                                (self.col_x + edge - dist - eng.shaper.measure(&text, &style)).max(0.0)
                            };
                            let baseline = place.baseline(li);
                            self.push(Item::Label { x: lx, baseline, text, style });
                        }
                    }
                }
                let mut inl = Vec::new();
                eng.column = self.col_w;
                inline_drawings(eng, doc, &pl, para, Story::Body, &path, self.col_x, oy, start..end, &mut inl);
                for it in inl {
                    self.push(it);
                }
                if start == 0 && (g.outline_level.is_some()) {
                    let pg = self.page_no();
                    self.out.heading_pages.insert(path.clone(), pg);
                }
                self.y = bottom_y;
                self.pending_after = 0.0;
                self.footnote_h += notes_h;
                for (ids, _, deferred, split) in line_notes {
                    if !ids.is_empty() {
                        self.noted_splits = n > if g.widow_control { 3 } else { 1 };
                    }
                    self.footnotes.extend(ids);
                    self.footnote_defer.extend(deferred);
                    self.note_split |= split;
                    // The rest of the page belongs to a split note, unless the
                    // area is capped while the page is settled.
                    if split && self.note_cap.get(self.out.pages.len() - 1).copied().flatten().is_none() {
                        self.footnote_h = self.footnote_h.max(self.bottom - self.y);
                    }
                }
                self.at_top = false;
            }
            if end >= n {
                let n = pl.lines.len();
                // A page break ending the document's last paragraph starts no page of its own
                // (measured in Word, modes 14 and 15 and none).
                let last_block = path.len() == 1 && path[0] as usize + 1 == doc.body.len();
                // Before Word 2013 nor does one right before the end of a section that the next goes on
                // the page of.
                let runs_on = para.section.is_some() && self.next_continuous && legacy(doc) && !g.split_pg_break_and_para_mark;
                if pl.lines[n - 1].page_break_after && self.pageless_w.is_none() && !last_block && !runs_on && !float_anchor_only {
                    self.new_page(eng, true);
                    self.after_pg_brk = true;
                    // A page break (`w:br`) drops the next paragraph's space before, as a page the
                    // text flowed onto does (measured in Word, modes 14 and 15).
                    self.explicit_top = false;
                    self.above_after = g.after;
                    self.open_box = Some((ParaBox::of(&g), g.after));
                    // (That of a section's last paragraph still takes from the next one's space before.)
                    self.prev = para.section.is_some().then(|| Prev { style: g.style.clone(), contextual: g.contextual, after: g.after, boxed: Some(ParaBox::of(&g)), list: None, after_auto: false });
                    return;
                }
                if pl.lines[n - 1].column_break_after && self.pageless_w.is_none() {
                    self.advance(eng, true);
                    return;
                }
                break;
            }
            let page_break = self.pageless_w.is_none()
                && end > 0
                && pl.lines[end - 1].page_break_after
                && !float_anchor_only;
            let col_break = self.pageless_w.is_none() && end > 0 && pl.lines[end - 1].column_break_after;
            if float_anchor_only && end > 0 && pl.lines[end - 1].page_break_after {
                break;
            }
            if page_break {
                self.new_page(eng, true);
                self.after_pg_brk = true;
                self.explicit_top = false;
            } else {
                // Before Word 2013 a line that is only the break doesn't count for the column's height.
                if col_break && legacy(doc) && only_break(&pl, end - 1) {
                    self.y -= pl.lines[end - 1].height;
                }
                if end == 0 {
                    // Moving on whole, it leaves no space behind.
                    self.y = above_gap;
                    wrap_before = 0.0;
                }
                self.advance(eng, col_break);
                if end == 0 {
                    // The whole paragraph moved, including its top border.
                    self.y += join.top_pad;
                }
            }
            start = end;
            rewrapped = false;
            if lead > 0 && start == lead {
                if (legacy(doc) || self.region_top > self.top + EPS) && !(page_break && doc.settings.suppress_sp_bf_after_pg_brk) {
                    self.y += lead_before;
                    lead_up = lead_before;
                }
                join = border_join(doc, &pl, None, next, 0.0);
                self.y += join.top_pad;
            }
            if start < pl.lines.len() && pl.width == self.col_w {
                stop_at_page_top!();
            }
            // The rest of the paragraph is broken again in a wider or narrower column (Word).
            if end > 0 && end < pl.lines.len() && pl.width != self.col_w {
                let ends: Vec<usize> = pl.lines[..end].iter().map(|l| l.clusters.end as usize).collect();
                pl = Arc::new(crate::para::break_lines_from(pl.shaped.clone(), g.clone(), self.col_w, label.clone(), &ends));
                continue;
            }
            // What's left of a paragraph wrapped around the last page's floats is broken again without
            // them, from where it stopped (measured in Word).
            if page_ends.is_empty() && !Arc::ptr_eq(&pl, &base) && end > 0 && end < pl.lines.len() {
                let ends: Vec<usize> = pl.lines[..end].iter().map(|l| l.clusters.end as usize).collect();
                pl = Arc::new(crate::para::break_lines_from(pl.shaped.clone(), g.clone(), self.col_w, label.clone(), &ends));
            }
        }
        self.y += join.bottom_pad;
        self.prev = Some(Prev { style: g.style.clone(), contextual: g.contextual, after: g.after, boxed: Some(ParaBox::of(&g)), list: pl.label.as_ref().map(|l| l.0.list), after_auto: g.after_auto });
        self.pending_after = g.after;
        // Before Word 2013 the mark of a section's end after a line break takes no room, as an empty
        // paragraph's doesn't: the next section starts at the break's end (measured in Word).
        if para.section.is_some()
            && self.next_continuous
            && legacy(doc)
            && para.text.ends_with('\n')
            && let Some(l) = pl.lines.last().filter(|l| l.clusters.is_empty())
        {
            self.y -= l.height;
            self.pending_after = 0.0;
        }
    }

    fn place_table(&mut self, eng: &mut Engine, t: &Table, path: Path, counter: &mut Counter) {
        self.note_table_used |= self.note_trial;
        let long_chain = self.chain.take().is_some_and(|c| c.broken);
        let doc = self.doc;
        let whole = t;
        let shown = crate::table::shown_rows(t);
        let t = shown.as_ref().map_or(t, |s| &s.0);
        // "Page break before" on the first paragraph of the first cell starts the table on a new page.
        if t.props.float.is_none()
            && !self.at_top
            && self.pageless_w.is_none()
            && let Some(Block::Para(p)) = t.rows.first().and_then(|r| r.cells.first()).and_then(|c| c.blocks.first())
            && doc.styles.resolve_para(&p.props, &doc.numbering).page_break_before == Some(true)
        {
            self.new_page(eng, true);
            self.after_pg_brk = true;
        }
        let joined = |p: &Prev| p.contextual && p.style == first_style(doc, t.rows.first().and_then(|r| r.cells.first()).and_then(|c| c.blocks.first()));
        if !self.at_top && !self.prev.as_ref().is_some_and(joined) {
            self.y += self.pending_after;
        }
        self.pending_after = 0.0;
        self.open_box = None;
        self.prev = None;
        if t.rows.is_empty() {
            return;
        }
        let fr = self.frame();
        let style_before = (path[0] > 0).then(|| last_style(doc, doc.body.get(path[0] as usize - 1))).flatten();
        eng.column = self.col_w;
        eng.outside = legacy(doc).then(Vec::new);
        let mut tl = crate::table::layout_table(eng, doc, whole, Story::Body, &path, self.col_w, counter, None, Some(&fr), style_before);
        self.out.table_rows.insert(path.clone(), std::mem::take(&mut tl.row_sizes));
        eng.outside = None;
        let mut outside: Vec<Vec<Outside>> = tl.rows.iter_mut().map(|r| std::mem::take(&mut r.outside)).collect();
        let grid_scale = if t.grid.is_empty() { 1.0 } else { tl.scale * units::twips_to_pt(1) };
        // A floating table that doesn't fit the page splits across pages like one in the text, rows
        // and all (measured in Word), so it takes the flow's path, from its own place.
        let page_h = self.bottom - self.top;
        let tall_row = tl.rows.iter().zip(&t.rows).any(|(r, row)| r.height > page_h - EPS && tall_row_splits(doc, r, &row.props, page_h, path.len() + 1));
        if let Some(f) = &tl.float
            && !((tall_row || self.float_runs_over(f, &tl, t.props.no_overlap)) && !self.doc.settings.dont_break_wrapped_tables && self.pageless_w.is_none())
        {
            self.place_floating_table(eng, &tl, f, t.props.no_overlap, path, grid_scale, outside);
            return;
        }
        let floats = tl.float.clone();
        let width = tl.edges.last().copied().unwrap_or(0.0);
        let own_x = |s: &Self| match (&floats, s.out.pages.last()) {
            (Some(f), Some(p)) => float_table_x(f, s.frame().even, width, tl.float_shift, p.w, s.side_margins().0, s.side_margins().1, s.col_x, s.col_w) - s.col_x,
            _ => tl.x,
        };
        // The text after a floating table goes on where this is: at the top of its last page.
        let after = std::cell::Cell::new((self.y, self.at_top));
        let full_bottom = std::cell::Cell::new(None);
        if let Some(f) = &floats {
            let blocks: Vec<_> = tl.rows.iter().zip(&t.rows).map(|(r, row)| (row_blocks(true, doc, r, path.len() + 1), table_row_min_height(doc, r, &float_row(doc, &row.props), path.len() + 1))).collect();
            let mut at = self.tall_float_y(f, &tl, &blocks);
            if let Some(raised) = self.raised(path[0]) {
                at = Some((raised.at.1, at.map_or(self.bottom, |a| a.1)));
            } else if at.is_none() && !self.at_top {
                self.advance(eng, false);
                after.set((self.y, self.at_top));
                at = self.tall_float_y(f, &tl, &blocks);
            }
            if let Some((y, bottom)) = at {
                full_bottom.set(Some(self.bottom));
                (self.y, self.bottom) = (snap_points(y), snap_points(bottom));
            }
        }
        // Text wraps around the part of a floating table from `top` to here.
        let wrap = |s: &mut Self, top: f32| {
            let Some(f) = &floats else { return };
            let (x, y, d) = (s.col_x + own_x(s), s.y, f.dist.map(units::twips_to_pt));
            s.wrap_around(path[0], (x, top), Excl { x0: x - tl.around[0] - d[0], x1: x + width + tl.around[1] + d[1], y0: top - d[2], y1: y + d[3], full: false, side: WrapSide::BothSides, poly: false, out: 0.0, drawn: false, frame: false });
            s.placed_others.push(PlacedFloat { x0: x, y0: top, x1: x + width, y1: y, allow_overlap: true, wrapped: true });
        };
        let go_on = |s: &mut Self, eng: &mut Engine, top: f32| {
            wrap(s, top);
            if let Some(b) = full_bottom.take() {
                s.bottom = b;
            }
            s.advance(eng, false);
            after.set((s.y, s.at_top));
        };
        // Avoid scanning the remaining rows for objects on every row of an ordinary table.
        outside.truncate(outside.iter().rposition(|o| !o.is_empty()).map_or(0, |i| i + 1));
        // Where the table is now: beside a wrapped object, it's moved to its right.
        let tx = std::cell::Cell::new(own_x(self));
        let first_x = std::cell::Cell::new(tx.get());
        // Before Word 2013 each row goes beside the wrapped objects in its way, or below those that
        // leave it no room, and the ones after it stay under it; from then on, the table does as a
        // whole (measured in Word).
        let row_by_row = legacy(doc);
        let clear = |s: &mut Self, ri: usize| {
            let rows = if row_by_row { &tl.rows[ri..=ri] } else { &tl.rows[ri..] };
            let rest = rows.iter().map(|r| r.height).sum::<f32>().min(s.bottom - s.y);
            if let Some((x, y)) = s.beside(&tl, ri, tx.get(), s.y, rest) {
                tx.set(x);
                if ri == 0 {
                    first_x.set(x);
                }
                if y > s.y {
                    s.y = snap_points(y);
                    s.at_top = false;
                }
            }
        };
        if t.props.float.is_none() && !tl.rows.is_empty() && !row_by_row {
            clear(self, 0);
        }
        let mut header_count = tl.rows.iter().take_while(|r| r.header).count();
        let inline_header = t.props.float.is_none() && header_count > 0 && self.pageless_w.is_none();
        if !inline_header && header_count > 10 {
            header_count = 0;
        }
        let header_h: f32 = tl.rows[..header_count].iter().map(|r| r.height).sum();
        let first_body = tl.rows.get(header_count);
        let cell_depth = path.len() + 1;
        // At the start of an inline table Word keeps the headers with the first placeable
        // part of the body: from Word 2013 on the headers move to the next page whenever
        // that part (a whole cantSplit, exact or at-least row, however tall) does not fit
        // below them here, even if it cannot fit a fresh page either, leaving the headers
        // alone on that page. Before Word 2013 they part as other rows do (measured in
        // Word; research word-row-splits rule 10).
        let mut start_h = if inline_header && legacy(doc) { 0.0 } else { header_h };
        if inline_header && let Some(row) = first_body {
            // Allow for the closing border too, or the first body row can move
            // to the next page leaving only the headers behind.
            let first_h = table_row_min_height(doc, row, &t.rows[header_count].props, cell_depth);
            let first_h = (first_h + row.parted.as_ref().map_or(0.0, |p| p.close_w)).min(row.height + row.closing());
            // Rows kept together move on however tall they are, from Word 2013 on with the
            // headers over them (measured in Word).
            if path.len() == 1 && !long_chain && (tl.rows[0].kept || !legacy(doc) && row.kept) {
                start_h = self.rows_need(eng, t, &tl, 0, path[0] as usize);
            } else if !legacy(doc) {
                start_h += first_h;
            }
        }
        let start_bottom = if inline_header { self.bottom - self.footnote_h } else { self.bottom };
        if header_count > 0 && !self.at_top && self.pageless_w.is_none() && self.y + start_h > start_bottom + EPS {
            self.new_page(eng, false);
        }
        if !inline_header && header_h + first_body.map_or(0.0, |r| r.height) > self.bottom - self.top + EPS {
            header_count = 0;
        }
        // A table going on to another page closes with its bottom border and opens with its top one.
        let edge = |s: &mut Self, lines: &[Item]| {
            for it in lines {
                s.push(table_offset(doc, it, s.col_x + tx.get(), s.y));
            }
        };
        let repeat_header = |s: &mut Self, ri: usize, min_body_h: f32, notes_h: f32| {
            // Before Word 2013 a later row marked as a header starts a page without
            // repeating the leading headers above it, even after ordinary rows (measured in Word).
            if header_count == 0 || ri < header_count || legacy(doc) && tl.rows[ri].header {
                return false;
            }
            // A continuation can omit the header to fit a body row or line. Try again on
            // the next continuation; the required space can differ from one row to the next.
            // Before Word 2013 it stays over a row that can't split, which runs past the bottom (measured in Word).
            let runs_over = legacy(doc) && t.rows[ri].props.cant_split;
            if inline_header && !runs_over && s.y + header_h + min_body_h + notes_h > s.bottom - s.footnote_h + EPS {
                return true;
            }
            for r in &tl.rows[..header_count] {
                for it in &r.items {
                    s.push(table_offset(doc, it, s.col_x + tx.get(), s.y));
                }
                s.y += r.height;
            }
            false
        };
        let mut header_omitted = false;
        let mut held = Vec::new();
        let mut seg_top = self.y;
        let edges = |s: &Self| tl.edges.iter().map(|e| s.col_x + tx.get() + e).collect::<Vec<f32>>();
        // Where row `ri`'s own objects, from `from` on in `excl`, push it, if that's further down than
        // it would go without them, and where that is.
        type Own = (Vec<Excl>, Vec<Excl>);
        let take = |s: &mut Self, from: (usize, usize)| (s.excl.split_off(from.0), s.rooms.split_off(from.1));
        let put = |s: &mut Self, own: Own| {
            s.excl.extend(own.0);
            s.rooms.extend(own.1);
        };
        let pushed = |s: &mut Self, ri: usize, from: (usize, usize)| {
            let rest = tl.rows[ri].height.min(s.bottom - s.y);
            let y = s.beside(&tl, ri, tx.get(), s.y, rest)?.1;
            let own = take(s, from);
            let without = s.beside(&tl, ri, tx.get(), s.y, rest).map_or(s.y, |p| p.1);
            put(s, own);
            (y > without + EPS).then_some(y)
        };
        // The row before stays beside objects that leave it no room below them.
        let mut stayed = false;
        for (ri, row) in tl.rows.iter().enumerate() {
            let float_props;
            let mut props = &t.rows[ri].props;
            if floats.is_some() && props.cant_split {
                float_props = float_row(doc, props);
                props = &float_props;
            }
            let own = row_by_row && !stayed && t.props.float.is_none() && outside.get(ri).is_some_and(|o| !o.is_empty());
            let before = own.then(|| (outside.clone(), (self.excl.len(), self.rooms.len()), self.own_excl.len(), self.out.pages.last().map_or(0, |p| p.items.len())));
            let mut over = if stayed { Vec::new() } else { self.place_outside(&tl, &mut outside, ri) };
            let (opened, aside, longer);
            let mut row = row;
            // Before Word 2013 a row that its own objects leave no room for on the page goes on to the
            // next one with them if they're in the paragraph it opens with, and is put below them
            // there. With others it stays where it is, and what's after it goes on to the next page
            // (measured in Word).
            // `pageBreakBefore` on the first paragraph of the first cell moves
            // the whole row to the next page; on later paragraphs or in other
            // columns Word ignores it, and at a page top it does nothing
            // (measured in Word; research word-row-splits rule 6).
            let break_before = !self.at_top
                && self.pageless_w.is_none()
                && ri > 0
                && matches!(t.rows[ri].cells.first().and_then(|c| c.blocks.first()), Some(Block::Para(p)) if doc.styles.resolve_para(&p.props, &doc.numbering).page_break_before == Some(true));
            let mut moves_on = std::mem::take(&mut stayed) || break_before;
            let mut aside_own = Own::default();
            if let Some((objects, from, own_from, items)) = before
                && let Some(y) = pushed(self, ri, from)
            {
                let room = if objects[ri].iter().any(|o| o.crowds) { 0.0 } else { self.bottom - self.footnote_h - y + EPS };
                if objects[ri].iter().any(|o| !o.opens && !o.excl.is_empty()) {
                    if row.height > room {
                        stayed = self.y + row.height <= self.bottom - self.footnote_h + EPS;
                        aside_own = take(self, from);
                    }
                } else if !self.at_top && row.height.min(table_row_min_height(doc, row, props, cell_depth)) > room {
                    moves_on = true;
                    outside = objects;
                    take(self, from);
                    self.own_excl.truncate(own_from);
                    if let Some(p) = self.out.pages.last_mut() {
                        p.items.truncate(items);
                    }
                    over.clear();
                }
            }
            if row_by_row && t.props.float.is_none() {
                let was = (self.col_x + tx.get(), self.y);
                if !moves_on {
                    clear(self, ri);
                }
                put(self, aside_own);
                // Rows that part are closed and opened as at a page break (measured in Word).
                if ri > 0 && was != (self.col_x + tx.get(), self.y) && self.y > seg_top {
                    if let Some(p) = &tl.rows[ri - 1].parted {
                        p.close.iter().for_each(|it| self.push(table_offset(doc, it, was.0, was.1)));
                    }
                    if let Some(r) = row.opening(doc) {
                        aside = r;
                        row = &aside;
                    }
                }
            }
            let grown;
            let lacks = self.held_lacks(&held, ri, row.exact, row.height);
            if lacks > EPS {
                grown = row.taller(doc, lacks);
                row = &grown;
            }
            let (closing, close_w) = (row.closing(), row.parted.as_ref().map_or(0.0, |p| p.close_w));
            // The row's notes go on the page with it.
            let ids = self.row_footnotes(&row.items);
            let notes_h = |s: &mut Self, eng: &mut Engine| {
                if s.note_columns().is_some() {
                    return (s.note_area_for(eng, &s.footnotes.clone(), &ids, None) - s.footnote_h).max(0.0);
                }
                let mut h = if ids.is_empty() || !(s.footnotes.is_empty() && s.footnote_cont.is_empty()) { 0.0 } else { s.footnote_sep_h(eng, false) };
                let mut prev = s.footnotes.last().copied();
                for &id in &ids {
                    h += s.footnote_heights(eng, id, prev.replace(id)).0;
                }
                h
            };
            let mut extra = notes_h(self, eng);
            let overflows = |s: &Self, row: &crate::table::RowOut, extra: f32| s.y + row.height + closing > s.bottom - s.footnote_h - extra + EPS;
            // The first of the rows kept together moves them all, however many they are; from Word
            // 2013 on, so does one that would split. A floating table only moves what fits a page
            // (measured in Word).
            let moves = path.len() == 1 && self.pageless_w.is_none() && !self.at_top && ri >= header_count && row.kept && {
                let first = if ri == 0 { !long_chain } else { !tl.rows[ri - 1].kept };
                let need = if first { self.rows_need(eng, t, &tl, ri, path[0] as usize) } else { 0.0 };
                let inline = t.props.float.is_none();
                self.y + need > self.bottom - self.footnote_h - extra + EPS && (inline || need <= self.bottom - self.top + EPS) || inline && !legacy(doc) && overflows(self, row, extra)
            };
            if moves_on || moves || overflows(self, row, extra) {
                let min_h = if inline_header && (ri >= header_count || row.height > self.bottom - self.top + EPS) {
                    table_row_min_height(doc, row, props, cell_depth)
                } else {
                    row.height
                };
                // (A row of exact height stays whole.)
                let min_part = table_row_min_height(doc, row, props, cell_depth);
                // Only the notes of the part of the row on the page have to fit with it.
                let raised = row.raised(doc);
                let first: Vec<u32> = if ids.is_empty() { Vec::new() } else {
                    let row = raised.as_ref().unwrap_or(row);
                    self.row_notes(&row.items, &row_blocks(true, doc, row, cell_depth)).iter().filter(|n| n.0 < min_part - EPS).map(|n| n.2).collect()
                };
                let first_h = |s: &Self, eng: &mut Engine| if first.is_empty() { 0.0 } else { (s.notes_need(eng, &first) - s.footnote_h).max(0.0) };
                // A row of exact height never splits, however tall (measured in
                // Word; research word-row-splits rule 8).
                let can_split_row = |s: &Self, row: &crate::table::RowOut, extra: f32| {
                    let avail = s.bottom - s.y - close_w;
                    if matches!(props.specified_height(), Some((_, HeightRule::Exact))) {
                        return false;
                    }
                    if inline_header {
                        min_h < row.height - EPS && min_h <= avail - s.footnote_h - extra + EPS
                    } else {
                        !props.cant_split
                            && (row.height > s.bottom - s.top - EPS && (s.at_top || floats.is_some()) || (min_part < row.height - EPS && min_part <= avail - s.footnote_h - extra + EPS && (!s.at_top || floats.is_some())))
                            && row.items.iter().any(|it| matches!(it, Item::Para(_)))
                    }
                };
                let need = first_h(self, eng);
                let mut split = !moves_on && !moves && can_split_row(self, row, need);
                if !split && !self.at_top {
                    let e = edges(self);
                    let pg = self.page_no();
                    self.out.tables.push(crate::TableBox { page: pg, path: path.clone(), top: seg_top, bottom: self.y, edges: e, scale: grid_scale, rtl: tl.rtl });
                    let mut below = 0.0;
                    if ri > 0 && let Some(p) = &tl.rows[ri - 1].parted {
                        edge(self, &p.close);
                        below = p.close_w;
                    }
                    let held_bottom = if ri > 0 && matches!(t.rows[ri - 1].props.specified_height(), Some((_, HeightRule::AtLeast))) {
                        self.y.min(self.bottom)
                    } else {
                        self.y
                    };
                    self.fit_held(eng, &mut held, ri, ri.saturating_sub(1), held_bottom, below, (ri > 0).then(|| row_area_cap(doc, &t.rows[ri - 1].props, self.bottom - self.top)).flatten());
                    go_on(self, eng, seg_top);
                    // Its next pages have it where its first row is, beside an object too (measured in Word).
                    tx.set(if floats.is_some() { own_x(self) } else { first_x.get() });
                    let from = (self.excl.len(), self.rooms.len());
                    let late = row_by_row && outside.get(ri).is_some_and(|o| o.iter().any(|o| !o.opens && !o.excl.is_empty()));
                    over.append(&mut self.place_outside(&tl, &mut outside, ri));
                    if t.props.float.is_none() {
                        let stays = late && pushed(self, ri, from).is_some_and(|y| y + row.height > self.bottom - self.footnote_h + EPS);
                        stayed = stays && self.y + row.height <= self.bottom - self.footnote_h + EPS;
                        let own = if stays { take(self, from) } else { Own::default() };
                        clear(self, ri);
                        put(self, own);
                    }
                    seg_top = self.y;
                    extra = notes_h(self, eng);
                    // A row kept with the next needs room for the whole row under
                    // the repeated header, even if it will have to split without it.
                    // Before Word 2013 the header repeats above a row of exact or
                    // at-least height taller than the page, needing only room for
                    // its first lines there (measured in Word; research
                    // word-row-splits rule 10).
                    let under_header = if row.kept && !legacy(doc) {
                        row.height
                    } else if legacy(doc) && props.specified_height().is_some() {
                        let raised = row.raised(doc);
                        let row = raised.as_ref().unwrap_or(row);
                        table_row_first_lines_height(row, &row_blocks(true, doc, row, cell_depth), 0.0, cell_depth)
                            .map_or(min_h, |h| h + row.margins.1 + row.spacing)
                    } else {
                        min_h
                    };
                    header_omitted = repeat_header(self, ri, under_header, extra);
                    self.go_on_held(&mut held, self.col_x + tx.get(), self.y);
                    if ri > 0 && let Some(r) = if self.y == seg_top { row.opening(doc) } else { row.under_header(doc) } {
                        opened = r;
                        row = &opened;
                    }
                    let lacks = self.held_lacks(&held, ri, row.exact, row.height);
                    if lacks > EPS {
                        longer = row.taller(doc, lacks);
                        row = &longer;
                    }
                    let need = first_h(self, eng);
                    // One taller than a page has to split there.
                    let tall = row.height > self.bottom - self.top - EPS
                        && !(props.cant_split && legacy(doc))
                        && !matches!(props.specified_height(), Some((_, HeightRule::Exact)))
                        && row.items.iter().any(|it| matches!(it, Item::Para(_)));
                    split = overflows(self, row, extra) && (tall || (inline_header || row_by_row && !self.at_top) && can_split_row(self, row, need));
                }
                if split {
                    let mut cut_y = 0.0f32;
                    let mut kept_start = inline_header && row.kept && !legacy(doc);
                    let mut remaining_h = row.height;
                    let raised = row.raised(doc);
                    let mut row = raised.as_ref().unwrap_or(row);
                    let mut rest;
                    let mut blocks = row_blocks(true, doc, row, cell_depth);
                    let mut loose = row_blocks(false, doc, row, cell_depth);
                    let mut notes = if ids.is_empty() { Vec::new() } else { self.row_notes(&row.items, &blocks) };
                    // Where the row's side borders start, over a page's opening border.
                    let mut opened_h = 0.0f32;
                    // Each part has the row's top and bottom margins (measured in Word): the first
                    // has the top one in what's cut, the last the bottom one.
                    let (mut lead, margin_b) = (0.0f32, row.margins.1 + row.spacing);
                    while remaining_h > EPS {
                        let space = if inline_header || floats.is_some() {
                            let available = self.bottom - self.y - self.footnote_h;
                            if available > EPS { available } else { remaining_h }
                        } else {
                            (self.bottom - self.y - self.footnote_h).max(EPS)
                        };
                        let inner_lead = if cut_y > EPS { inner_around(row, cut_y, 0).1 } else { 0.0 };
                        let space = (space - lead - inner_lead).max(EPS);
                        let (notes_h, most, runs_over) = self.part_notes(eng, &notes, &blocks, cut_y, space - close_w - margin_b);
                        let space = (space - notes_h).max(EPS);
                        let goes_on = remaining_h + closing > space + EPS;
                        let space = if goes_on && space > close_w + margin_b + EPS { space - close_w - margin_b } else { space };
                        let mut slice_h = remaining_h.min(space).min(if most > EPS { most } else { f32::INFINITY });
                        // A line never splits across pages (Word), nor lines kept together: what
                        // the cut would cross moves to the next page, unless it starts this one.
                        let mut inner_tail = 0.0;
                        if slice_h < remaining_h - EPS {
                            if notes.is_empty() && let Some(aligned) = align_cell_breaks(row, &blocks, cell_depth, cut_y, cut_y + slice_h) {
                                remaining_h += aligned.height - row.height;
                                rest = aligned;
                                row = &rest;
                                blocks = row_blocks(true, doc, row, cell_depth);
                                loose = row_blocks(false, doc, row, cell_depth);
                            }
                            // What's kept together and is taller than a page fills it, though.
                            let up = |cut: f32| {
                                let crosses = |b: &&(u32, f32, f32)| b.1 < cut - EPS && b.2 > cut + EPS;
                                // Once Word has dropped the header to split a kept row,
                                // the opening cell may break at the paragraph boundary.
                                let over = blocks.iter().filter(crosses).flat_map(|b| {
                                    if kept_start && header_omitted && b.0 == 0 {
                                        return loose.iter().filter(crosses).find(|l| l.0 == b.0);
                                    }
                                    // A keepNext chain that cannot fit on one page
                                    // cannot be kept: Word breaks keepNext and fills
                                    // the page. One that can fit a page is kept, its
                                    // last line moving with the next paragraph even
                                    // when it cannot fit what is left of this page
                                    // (measured in Word; research word-row-splits
                                    // rule 5).
                                    let capacity = self.bottom - self.top - close_w - margin_b;
                                    let kept_para = {
                                        let paras: Vec<_> = row.items.iter().filter_map(|it| match it {
                                            Item::Para(p) if p.path.get(cell_depth) == Some(&b.0) => Some(p),
                                            _ => None,
                                        }).collect();
                                        paras.iter().position(|p| {
                                            p.layout.geom.keep_next && p.layout.lines[p.lines.start as usize..p.lines.end as usize].iter().any(|l| (p.oy + l.top - b.1).abs() <= EPS)
                                        }).map(|i| {
                                            let a = paras[i];
                                            let start = a.oy + a.layout.lines[a.lines.start as usize].top;
                                            // keepNext binds the paragraph to the next one's
                                            // first line, or to all of it if keepLines keeps
                                            // it together and it can fit a page (measured in
                                            // Word; research word-row-splits rule 5).
                                            let mut end = b.2;
                                            for p in &paras[i + 1..] {
                                                let first = &p.layout.lines[p.lines.start as usize];
                                                if p.layout.geom.keep_lines && p.bottom() - (p.oy + first.top) <= capacity + EPS {
                                                    end = p.bottom();
                                                    if !p.layout.geom.keep_next { break; }
                                                } else {
                                                    end = p.oy + first.top + first.height;
                                                    break;
                                                }
                                            }
                                            (start, end)
                                        })
                                    };
                                    if let Some((start, end)) = kept_para
                                        && end - start > capacity + EPS
                                        && let Some(part) = loose.iter().filter(crosses).find(|l| l.0 == b.0 && l.1 > b.1 + EPS)
                                    {
                                        return Some(part);
                                    }
                                    let first = !blocks.iter().any(|o| o.1 >= cut_y - EPS && o.1 < b.1 - EPS && (o.0 == b.0 || o.2 <= b.1 + EPS));
                                    let part = first.then(|| loose.iter().filter(crosses).find(|l| l.0 == b.0 && l.1 > cut_y + EPS)).flatten();
                                    part.or(Some(b))
                                });
                                // A cut at a paragraph boundary falls at the end of the
                                // paragraph above, with its space after it: the next
                                // paragraph keeps only the rest of its space before on
                                // the new page (measured in Word; research
                                // word-row-splits rule 4).
                                over.map(|b| {
                                    // Only where the next part starts a paragraph:
                                    // the cut then falls at the end of the paragraph
                                    // above, whatever the spacing between them.
                                    let paras: Vec<_> = row
                                        .items
                                        .iter()
                                        .filter_map(|it| match it {
                                            Item::Para(p) if p.path.get(cell_depth) == Some(&b.0) => Some(p),
                                            _ => None,
                                        })
                                        .collect();
                                    let at = paras.iter().position(|p| (p.oy + p.layout.lines[p.lines.start as usize].top - b.1).abs() <= EPS);
                                    match at {
                                        // The end of the paragraph above, with its
                                        // space after it; blocks may merge that
                                        // paragraph with this one, so measure the
                                        // paragraph itself, not the block above.
                                        Some(i) if i > 0 => {
                                            let prev = paras[i - 1];
                                            let last = &prev.layout.lines[prev.lines.end as usize - 1];
                                            let end = prev.oy + last.top + last.height + prev.layout.geom.after;
                                            // A wider gap is not spacing but padding
                                            // to another cell's break: the cut then
                                            // falls at the padded top, and the
                                            // paragraph starts the next page plain.
                                            let residual = (paras[i].layout.geom.before - prev.layout.geom.after).max(0.0);
                                            if (b.1 - end - residual).abs() <= EPS { end.min(b.1) } else { b.1 }
                                        }
                                        _ => b.1,
                                    }
                                })
                                .filter(|top| top - cut_y > EPS)
                                .reduce(f32::min)
                            };
                            slice_h = up(cut_y + slice_h).map_or(slice_h, |top| top - cut_y);
                            // Rows of tables in its cells close above the cut too.
                            loop {
                                inner_tail = inner_around(row, cut_y + slice_h, 0).0;
                                let over = slice_h + inner_tail - space;
                                if over <= EPS || slice_h - over <= EPS {
                                    break;
                                }
                                slice_h -= over;
                                slice_h = up(cut_y + slice_h).map_or(slice_h, |top| top - cut_y);
                            }
                        }
                        // Nor do lines of cells merged from rows above.
                        if slice_h < remaining_h - EPS && let Some(top) = self.held_past(&held, self.y + lead + inner_lead + slice_h) {
                            let up_to = top - self.y - lead - inner_lead;
                            slice_h = if up_to > EPS { slice_h.min(up_to) } else { slice_h };
                        }
                        // A page with no usable height (margins, a header or the row's own
                        // margins leave at most a twip) still takes the next line, as a
                        // paragraph does; otherwise each page would advance the cut by
                        // EPS and a damaged row would add pages without end.
                        if slice_h < remaining_h - EPS && (slice_h <= EPS || space <= units::twips_to_pt(1) + EPS) {
                            let next = row
                                .items
                                .iter()
                                .filter_map(|it| match it {
                                    Item::Para(p) => p.layout.lines[p.lines.start as usize..p.lines.end as usize].iter().map(|l| p.oy + l.top + l.height).filter(|b| *b > cut_y + EPS).reduce(f32::min),
                                    _ => None,
                                })
                                .reduce(f32::min)
                                .or_else(|| blocks.iter().map(|b| b.2).filter(|b| *b > cut_y + EPS).reduce(f32::min));
                            slice_h = next.map_or(remaining_h, |b| (b - cut_y).min(remaining_h));
                        }
                        // A line taller than the space left is forced whole onto
                        // the page, and the cut falls below it (measured in Word;
                        // research word-row-splits rule 2).
                        if slice_h < remaining_h - EPS {
                            let ends = row.items.iter().filter_map(|it| match it {
                                Item::Para(pp) => pp.layout.lines[pp.lines.start as usize..pp.lines.end as usize]
                                    .iter()
                                    .map(|l| pp.oy + l.top + l.height)
                                    .filter(|b| *b > cut_y + EPS)
                                    .reduce(f32::min),
                                _ => None,
                            }).reduce(f32::min);
                            if let Some(end) = ends
                                && end > cut_y + slice_h + EPS
                                && !row.items.iter().any(|it| match it {
                                    Item::Para(pp) => pp.layout.lines[pp.lines.start as usize..pp.lines.end as usize]
                                        .iter()
                                        .any(|l| pp.oy + l.top + l.height > cut_y + EPS && pp.oy + l.top + l.height <= cut_y + slice_h + EPS),
                                    _ => false,
                                })
                            {
                                slice_h = (end - cut_y).min(remaining_h);
                            }
                        }
                        // An at-least height is clamped to the page area on each part
                        // (measured in Word; research word-row-splits rule 8): once every
                        // line is on this page, the empty rest of the least height does
                        // not carry on to further pages.
                        // Merged text held from above does not stop the clamp when
                        // all of it is on this page, or when its span still has rows
                        // to come for what is left to go on with (measured in Word).
                        // At the span's last row the rest needs its own page.
                        let held_ok = held.iter().all(|h| h.end > ri + 1 || match &h.fit {
                            Fit::Fill => true,
                            Fit::Upright { dy, margins, .. } => {
                                let raised: Vec<Item> = self.page().items[h.items.clone()].iter().map(|it| offset(it, 0.0, -*dy)).collect();
                                lines_past(&raised, self.y + lead + inner_lead + slice_h - margins[1]).is_none()
                            }
                            Fit::Turned(_) => false,
                        });
                        let clamped_end = slice_h < remaining_h - EPS
                            && held_ok
                            && matches!(props.specified_height(), Some((_, HeightRule::AtLeast)))
                            && !row.items.iter().enumerate().any(|(i, it)| match it {
                                // Merged text is measured from the top of its cell,
                                // not from where alignment in the whole span put it;
                                // what of it is left goes on with the span's next row.
                                Item::Para(pp) => {
                                    let held = row.held.iter().find(|h| h.items.contains(&i));
                                    if held.is_some_and(|h| h.rows > 1) {
                                        return false;
                                    }
                                    let dy = held.and_then(|h| match &h.fit {
                                        Fit::Upright { dy, .. } => Some(*dy),
                                        _ => None,
                                    }).unwrap_or(0.0);
                                    pp.layout.lines[pp.lines.start as usize..pp.lines.end as usize]
                                        .iter()
                                        .any(|l| pp.oy - dy + l.top >= cut_y + slice_h - EPS)
                                }
                                _ => false,
                            });
                        if clamped_end {
                            remaining_h = slice_h;
                        }
                        let y_lo = cut_y;
                        let y_hi = cut_y + slice_h;
                        // What's left of a row still has the row's least height (measured in Word).
                        let least = props.specified_height().map_or(0.0, |(h, _)| snap_points(units::twips_to_pt(h))) + if closing > 0.0 { 0.0 } else { close_w };
                        let more = if cut_y > EPS && slice_h >= remaining_h - EPS { (least + if least > 0.0 { margin_b } else { 0.0 } - inner_lead - slice_h).max(0.0) } else { 0.0 };
                        let more = if slice_h >= remaining_h - EPS { more.max(self.held_lacks(&held, ri, row.exact, lead + inner_lead + slice_h)) } else { more };
                        // (With the room its lines have below them.)
                        let late = row.items.iter().filter_map(|it| match it {
                            Item::Para(p) => p.layout.lines[p.lines.start as usize..p.lines.end as usize].iter().rfind(|l| p.oy + l.top < y_hi - EPS).filter(|l| p.oy + l.top > y_lo - EPS),
                            _ => None,
                        }).map(|l| l.late).fold(0.0, f32::max);
                        let late = if slice_h < remaining_h - EPS { late } else { 0.0 };
                        let tail = if slice_h < remaining_h - EPS { margin_b + inner_tail + late } else { 0.0 };
                        // How far what goes on over the part's top and bottom reaches into its margins.
                        let reach = |x: f32, y: f32, h: f32| {
                            let (goes_up, goes_on) = (y < y_lo - EPS, y + h > y_hi + EPS);
                            if !goes_up && !goes_on || row.inner.is_empty() {
                                return (if goes_up { (lead - row.spacing).max(0.0) } else { 0.0 }, if goes_on { tail - row.spacing } else { 0.0 });
                            }
                            let holds = |r: &&InnerRow| x > r.x - 3.0 && x < r.x + r.w + 3.0 && y > r.y - EPS && y + h < r.y + r.h + EPS;
                            let depth = row.inner.iter().filter(holds).map(|r| r.depth).max();
                            let part = |all: f32, inner: f32| if depth.is_some() { inner } else { all };
                            let d = depth.unwrap_or(0);
                            (if goes_up { part(lead, 0.0) + inner_around(row, y_lo, d).1 } else { 0.0 }, if goes_on { part(tail, inner_around(row, y_hi, d).0) } else { 0.0 })
                        };
                        self.y += lead + inner_lead;
                        let goes_on = slice_h < remaining_h - EPS;
                        for r in &row.inner {
                            let (ends, starts) = (r.around(y_hi), r.around(y_lo));
                            let edge = |s: &mut Self, lines: &[Item], y: f32| lines.iter().for_each(|it| s.push(table_offset(doc, it, s.col_x + tx.get() + r.x, y)));
                            if goes_on && (r.parts_at(y_hi) || r.closes_at(y_hi)) {
                                edge(self, &r.parted.close, self.y + slice_h + ends.0 - r.parted.close_w);
                            }
                            if cut_y > EPS && (r.parts_at(y_lo) || r.opens_at(y_lo)) {
                                edge(self, &r.parted.open, self.y - starts.1);
                            }
                        }
                        let ends = |y: f32| if y >= row.height - close_w - EPS { more } else { 0.0 };
                        // Text that ends on the row's first page is aligned in the row's part there
                        // (measured in Word).
                        let cap = row_area_cap(doc, props, self.bottom - self.top);
                        let lowered = |i: usize| {
                            let l = row.lowered.iter().find(|l| cut_y < EPS && l.items.contains(&i) && l.bottom <= y_hi + EPS)?;
                            // A specified height taller than the page area is aligned
                            // in the page area from the row's top, not in the part
                            // left on the page (see `row_area_cap`).
                            if let Some(cap) = cap {
                                let excess = row.height - cap;
                                let dy = if l.v_align == VAlign::Center { l.dy - excess / 2.0 } else { l.dy - excess };
                                return Some(dy.max(0.0));
                            }
                            let free = y_hi + late - l.bottom;
                            Some(if l.v_align == VAlign::Center { snap_points(free / 2.0) } else { free })
                        };
                        let own = |i: usize| row.held.iter().find(|h| h.items.contains(&i) && (h.rows > 1 || matches!(h.fit, Fit::Turned(_))));
                        for (i, it) in row.items.iter().enumerate() {
                            if let Some(h) = own(i) {
                                if cut_y < EPS && h.items.start == i {
                                    let (x, y, at) = (self.col_x + tx.get(), self.y, self.page().items.len());
                                    row.items[h.items.clone()].iter().for_each(|it| self.push(table_offset(doc, it, x, y)));
                                    held.push(OnPage { items: at..at + h.items.len(), end: ri + h.rows, x, y, fit: h.fit.clone(), goes_on: false, rest: Vec::new() });
                                }
                                continue;
                            }
                            let moved = lowered(i).map(|dy| table_offset(doc, it, 0.0, dy));
                            let it = moved.as_ref().unwrap_or(it);
                            match it {
                                Item::Para(pp) => {
                                    // Text aligned in the capped height may end below
                                    // the part left on the page; its lines still show.
                                    let limit = match cap {
                                        Some(cap) if row.lowered.iter().any(|l| l.items.contains(&i)) => cap.max(y_hi),
                                        _ => y_hi,
                                    };
                                    let mut s_l = None;
                                    let mut e_l = 0usize;
                                    for li in pp.lines.start as usize..pp.lines.end as usize {
                                        let lt = pp.oy + pp.layout.lines[li].top;
                                        // Other cells may have a line that straddles the cut.
                                        // A line placed in this fragment must not reappear in the next.
                                        let starts_here = lt >= y_lo - EPS;
                                        if starts_here && lt < limit - EPS {
                                            s_l.get_or_insert(li);
                                            e_l = li + 1;
                                        }
                                    }
                                    if let Some(sl) = s_l {
                                        let mut piece = pp.clone();
                                        piece.lines = sl as u32..e_l as u32;
                                        piece.x += self.col_x + tx.get();
                                        piece.oy += self.y - y_lo;
                                        self.push(Item::Para(piece));
                                    }
                                }
                                Item::Rect { x, y, w, h, .. } | Item::Pattern { x, y, w, h, .. } => {
                                    let ry0 = y.max(y_lo);
                                    let ry1 = (y + h).min(y_hi);
                                    if ry1 > ry0 + EPS {
                                        let (up, down) = reach(*x, *y, *h);
                                        let mut piece = it.reshaped(self.col_x + tx.get() + x, self.y + (ry0 - y_lo) - up, *w, ry1 - ry0 + up + down + ends(y + h));
                                        if let Item::Rect { cell, .. } = &mut piece {
                                            *cell = None;
                                        }
                                        self.push(piece);
                                    }
                                }
                                Item::Line { x, y, w, h, color, style, grid } => {
                                    if *h > *w {
                                        let ly0 = y.max(y_lo);
                                        let ly1 = (y + h).min(y_hi);
                                        if ly1 > ly0 + EPS {
                                            let (lead, down) = reach(*x, *y, *h);
                                            let up = lead + if ly0 <= y_lo { opened_h } else { 0.0 };
                                            self.push(Item::Line { x: self.col_x + tx.get() + x, y: self.y + (ly0 - y_lo) - up, w: *w, h: ly1 - ly0 + up + down + ends(y + h), color: *color, style: *style, grid: *grid });
                                        }
                                    } else if *y >= y_lo - EPS && *y <= y_hi + EPS && !row.inner.iter().any(|r| goes_on && r.parts_from(y_hi, [*x, *y, *w]) || cut_y > EPS && r.parts_from(y_lo, [*x, *y, *w])) {
                                        self.push(Item::Line { x: self.col_x + tx.get() + x, y: self.y + (y - y_lo) + ends(*y), w: *w, h: *h, color: *color, style: *style, grid: *grid });
                                    }
                                }
                                Item::Clip(area) => {
                                    // (Each part of the cell cuts off what sticks out of it.)
                                    let (dx, y) = (self.col_x + tx.get(), self.y - y_lo);
                                    self.push(Item::Clip(area.map(|[x, y0, w, h]| [x + dx, y0 + y, w, h + more])));
                                }
                                other => {
                                    if cut_y < EPS {
                                        self.push(table_offset(doc, other, self.col_x + tx.get(), self.y));
                                    }
                                }
                            }
                        }
                        if clamped_end && let Some(p) = &tl.rows[ri].parted {
                            // The row ends at the clamped height, with its bottom border.
                            let y = self.y;
                            self.y += slice_h + tail;
                            edge(self, &p.close);
                            self.y = y;
                        }
                        self.y += slice_h + more + tail;
                        self.at_top = false;
                        let on = notes.partition_point(|n| n.0 < y_hi - EPS);
                        for (_, _, id) in notes.drain(..on) {
                            if self.note_columns().is_some() {
                                self.footnote_h = self.footnote_h.max(self.note_area_for(eng, &self.footnotes.clone(), &[id], None));
                            } else {
                                let sep = if self.footnotes.is_empty() && self.footnote_cont.is_empty() { self.footnote_sep_h(eng, false) } else { 0.0 };
                                let h = self.footnote_heights(eng, id, self.footnotes.last().copied()).0;
                                self.footnote_h += sep + h;
                            }
                            self.footnotes.push(id);
                        }
                        // The rest of the page belongs to a note that runs over.
                        if runs_over {
                            self.note_split = true;
                            self.footnote_h = self.bottom - self.y;
                        }
                        lead = row.margins.0 + row.spacing;
                        cut_y += slice_h;
                        remaining_h -= slice_h;
                        opened_h = 0.0;
                        let in_inner = row.inner.iter().any(|r| r.parts_at(cut_y));
                        if remaining_h > EPS && (late > EPS || in_inner) {
                            let mut less = if late > EPS { without_late_room(row, cell_depth, cut_y) } else { row.clone() };
                            if in_inner {
                                less = with_inner_rests(doc, &less, cell_depth, cut_y);
                            }
                            remaining_h -= row.height - less.height;
                            rest = less;
                            row = &rest;
                            blocks = row_blocks(true, doc, row, cell_depth);
                            loose = row_blocks(false, doc, row, cell_depth);
                            if in_inner && !notes.is_empty() {
                                notes = self.row_notes(&row.items, &blocks);
                                notes.retain(|n| n.0 > cut_y - EPS);
                            }
                        }
                        if remaining_h > EPS {
                            if let Some(p) = &tl.rows[ri].parted {
                                edge(self, &p.close);
                            }
                            // The part of a merged cell on this page ends at the page's
                            // bottom when an at-least height would carry it further
                            // (measured in Word; research word-row-splits rule 8).
                            let held_bottom = if matches!(props.specified_height(), Some((_, HeightRule::AtLeast))) {
                                self.y.min(self.bottom)
                            } else {
                                self.y
                            };
                            self.fit_held(eng, &mut held, ri, ri, held_bottom, close_w, row_area_cap(doc, props, self.bottom - self.top));
                            let e = edges(self);
                            let pg = self.page_no();
                            self.out.tables.push(crate::TableBox { page: pg, path: path.clone(), top: seg_top, bottom: self.y, edges: e, scale: grid_scale, rtl: tl.rtl });
                            go_on(self, eng, seg_top);
                            tx.set(if floats.is_some() { own_x(self) } else { tx.get() });
                            seg_top = self.y;
                            let mut next_h = 0.0;
                            if inline_header {
                                // Word retries the header on every page. A forced split
                                // leaves cantSplit in force; keepNext lasts only while
                                // the first cell still starts with a kept paragraph.
                                kept_start = !legacy(doc) && row.items.iter().find_map(|it| match it {
                                    Item::Para(p) if p.path.get(cell_depth) == Some(&0) && !p.lines.is_empty() && p.bottom() > cut_y + EPS => Some(p.layout.geom.keep_next),
                                    _ => None,
                                }).unwrap_or(false);
                                let need = if kept_start || props.cant_split && !legacy(doc) {
                                    remaining_h
                                } else {
                                    // Merged text still to come needs only room for
                                    // its first line under the header, even when the
                                    // row's own cells are done (measured in Word;
                                    // research word-row-splits rules 10 and 11).
                                    let held_line = held.iter().filter_map(|h| h.rest.iter().find_map(|it| match it {
                                        Item::Para(pp) => pp.layout.lines.get(pp.lines.start as usize).map(|l| l.height),
                                        _ => None,
                                    })).reduce(f32::max);
                                    table_row_first_lines_height(row, &blocks, cut_y, cell_depth)
                                        .map(|h| h + margin_b)
                                        .or_else(|| held_line.map(|h| h + margin_b))
                                        .unwrap_or(remaining_h)
                                };
                                next_h = need + lead + inner_around(row, cut_y, 0).1;
                            }
                            header_omitted = repeat_header(self, ri, next_h, extra);
                            self.go_on_held(&mut held, self.col_x + tx.get(), self.y);
                            if self.y == seg_top && let Some(p) = &tl.rows[ri].parted {
                                edge(self, &p.open);
                                opened_h = p.open_w;
                                self.y += opened_h;
                            } else if self.y > seg_top {
                                // Word draws the row's own border below repeated headers, but
                                // from Word 2013 reserves the opening border's width for it.
                                for it in row.items.iter().filter(|it| matches!(it, Item::Line { y, w, h, .. } if w > h && *y <= EPS)) {
                                    self.push(table_offset(doc, it, self.col_x + tx.get(), self.y));
                                }
                                if let Some(p) = &tl.rows[ri].parted {
                                    opened_h = if legacy(doc) { p.top_w } else { p.open_w };
                                    self.y += opened_h;
                                }
                            }
                        }
                    }
                    self.let_go(&mut held, ri, self.y, tl.rows[ri].exact);
                    over.into_iter().for_each(|it| self.push(it));
                    continue;
                }
            }
            // A specified height taller than the page area is aligned and cut in
            // the page area from the row's top: its box ends there, however far
            // the row itself runs on (see `row_area_cap`).
            let cap = row_area_cap(doc, props, self.bottom - self.top).filter(|c| row.height > *c + EPS);
            // (The text of a row that may not split runs on to the paper's edge.)
            let cut = cap.filter(|_| !props.cant_split);
            if let Some(cut) = cut {
                self.push(Item::cut_below(self.y + cut));
            }
            self.hold(&mut held, row, ri, self.col_x + tx.get(), self.y);
            for (i, it) in row.items.iter().enumerate() {
                let it = match cap {
                    Some(cap) => {
                        let excess = row.height - cap;
                        let shift = row.lowered.iter().find(|l| l.items.contains(&i)).map_or(0.0, |l| {
                            let dy = if l.v_align == VAlign::Center { l.dy - excess / 2.0 } else { l.dy - excess };
                            dy.max(0.0) - l.dy
                        });
                        let it = table_offset(doc, it, 0.0, shift);
                        match it {
                            Item::Rect { x, y, w, h, .. } | Item::Pattern { x, y, w, h, .. } if y + h > cap + EPS => it.reshaped(x, y, w, (cap - y).max(0.0)),
                            Item::Line { x, y, w, h, color, style, grid } if h > w && y + h > cap + EPS => Item::Line { x, y, w, h: (cap - y).max(0.0), color, style, grid },
                            Item::Line { x, y, w, h, color, style, grid } if w > h && y > cap + EPS => Item::Line { x, y: cap - h, w, h, color, style, grid },
                            Item::Clip(Some([x, y, w, h])) if y + h > cap + EPS => Item::Clip(Some([x, y, w, (cap - y).max(0.0)])),
                            it => it,
                        }
                    }
                    None => it.clone(),
                };
                let it = table_offset(doc, &it, self.col_x + tx.get(), self.y);
                self.push(it);
            }
            if cut.is_some() {
                self.push(Item::Clip(None));
            }
            over.into_iter().for_each(|it| self.push(it));
            self.excl.append(&mut self.own_excl);
            self.y += row.height;
            debug_assert!([self.y, self.footnote_h].into_iter().all(self::whole), "{} {}", self.y, self.footnote_h);
            self.let_go(&mut held, ri, self.y, tl.rows[ri].exact);
            self.at_top = false;
            self.footnote_h += extra;
            self.footnotes.extend(ids);
        }
        let e = edges(self);
        let pg = self.page_no();
        self.out.tables.push(crate::TableBox { page: pg, path: path.clone(), top: seg_top, bottom: self.y, edges: e, scale: grid_scale, rtl: tl.rtl });
        // Word can place more rows on a headerless continuation, but content following
        // the table starts in the next column/page if the final continuation omitted its header.
        if header_omitted || stayed {
            self.y = self.y.max(self.bottom - self.footnote_h);
        }
        if floats.is_some() {
            wrap(self, seg_top);
            (self.y, self.at_top) = after.get();
            if let Some(b) = full_bottom.take() {
                self.bottom = b;
            }
        }
    }

    /// Whether a floating table doesn't fit from its place, or from here in the text if it's placed
    /// by the page: before Word 2013 only the latter counts (measured in Word).
    fn float_runs_over(&self, f: &TableFloat, tl: &crate::table::TableOut, no_overlap: bool) -> bool {
        let Some(page) = self.out.pages.last() else { return false };
        // (One that has to move clear of others finds its place by whole rows.)
        if no_overlap && !(self.placed_floats.is_empty() && self.placed_others.is_empty()) {
            return false;
        }
        let height = tl.rows.iter().map(|r| r.height).sum::<f32>();
        let over = |y: f32| y + height > self.bottom + EPS;
        let y = units::placed_to_pt(f.y, f.v_anchor == AnchorRel::Paragraph);
        match f.v_anchor {
            AnchorRel::Paragraph => over(self.y + y),
            _ if over(self.y) => true,
            _ if legacy(self.doc) || f.y_align.is_some() => false,
            AnchorRel::Page => over(y),
            _ => over(page.margin_top + y),
        }
    }

    /// Where on this page a floating table with a row taller than the page starts, and the bottom
    /// of its part there; `None` sends it to the next page (measured in Word).
    fn tall_float_y(&self, f: &TableFloat, tl: &crate::table::TableOut, blocks: &[(Vec<(u32, f32, f32)>, f32)]) -> Option<(f32, f32)> {
        let pt = units::twips_to_pt;
        let page = self.out.pages.last()?;
        let by_text = f.v_anchor == AnchorRel::Paragraph;
        // Its first part is as high as if it started here in the text.
        let part = |from: f32| {
            let mut room = self.bottom - from;
            let mut part = 0.0;
            for (row, (blocks, least)) in tl.rows.iter().zip(blocks) {
                if row.height + row.closing() <= room + EPS {
                    part += row.height;
                    room -= row.height;
                    continue;
                }
                let more = row.margins.1 + row.parted.as_ref().map_or(0.0, |p| p.close_w);
                let cut = room - more;
                let cut = blocks.iter().filter(|b| b.1 < cut - EPS && b.2 > cut + EPS).map(|b| b.1).fold(cut, f32::min);
                if (*least < row.height - EPS && *least <= room + EPS || row.height > self.bottom - self.top) && blocks.iter().any(|b| b.2 <= cut + EPS) {
                    part += cut + more;
                }
                break;
            }
            part
        };
        if by_text {
            let y = snap_points(self.y + pt(f.y)).max(0.0);
            return (self.at_top || y >= self.y - EPS && part(y) > 0.0).then_some((y, self.bottom));
        }
        let h = part(self.y);
        let (v0, v1) = if f.v_anchor == AnchorRel::Page { (0.0, page.h) } else { (page.margin_top, page.h - page.margin_bottom) };
        let (align, inset) = float_table_y_align(f, self.frame().even);
        let y = match align {
            Some(PosAlign::Start) => v0 + inset,
            Some(PosAlign::Center) => (v0 + v1 - h) / 2.0,
            Some(_) => v1 - inset - h,
            None => v0 + units::placed_to_pt(f.y, f.v_anchor == AnchorRel::Paragraph),
        };
        let y = snap_points(y.min(page.h - h).max(0.0));
        // Before Word 2013 the text before it goes around it, and it may reach below the margin.
        if legacy(self.doc) {
            // Its first row stays even without room.
            if let Some(row) = tl.rows.first().filter(|r| h <= 0.0 && r.height < self.bottom - self.top) {
                return Some((y.min(page.h - row.height).max(0.0), y + row.height + row.closing()));
            }
            return (self.at_top || h > 0.0).then_some((y, y + self.bottom - self.y));
        }
        (self.at_top || y >= self.y - EPS && part(y) > 0.0).then_some((y, self.bottom.min(y + self.bottom - self.y)))
    }

    /// Notes what of row `ri`, whose items go on the page from here on, goes by the height of its
    /// cells on the page.
    fn hold(&mut self, held: &mut Vec<OnPage>, row: &RowOut, ri: usize, x: f32, y: f32) {
        let base = self.page().items.len();
        held.extend(row.held.iter().filter(|h| h.rows > 1).map(|h| OnPage { items: base + h.items.start..base + h.items.end, end: ri + h.rows, x, y, fit: h.fit.clone(), goes_on: false, rest: Vec::new() }));
    }

    /// Fits what's `held` in cells that go on on the next page, from row `ri`, to what the page
    /// has of them, down to `bottom`, `below` of it the border closing the page.
    fn fit_held(&mut self, eng: &mut Engine, held: &mut Vec<OnPage>, ri: usize, frag_ri: usize, bottom: f32, below: f32, cap: Option<f32>) {
        let doc = self.doc;
        held.retain(|h| h.end > ri);
        for i in 0..held.len() {
            let h = &mut held[i];
            // A specified height taller than the page area is aligned and cut in
            // the page area from the part's top (see `row_area_cap`).
            let bottom = cap.map_or(bottom, |c| h.y + c);
            let height = bottom - h.y;
            let turned = match &h.fit {
                Fit::Turned(text) => Some(offset(&text.item(eng, doc, Story::Body, None, height.max(1.0), below), h.x, h.y)),
                _ => None,
            };
            let on_page = &mut self.page().items[h.items.clone()];
            match &mut h.fit {
                Fit::Turned(_) => on_page.iter_mut().zip(turned).for_each(|(it, new)| *it = new),
                Fit::Upright { v_align, dy, need, margins } => {
                    let top = h.y + margins[0];
                    let raised: Vec<Item> = on_page.iter().map(|it| offset(it, 0.0, -*dy)).collect();
                    // From Word 2013 on, widow control, keepLines and keepNext hold
                    // inside a merged cell too while its span still has rows to come:
                    // a part too small for a legal break takes none of the paragraph,
                    // which is deferred towards the span's last row, where it then
                    // splits as it must (measured in Word; research word-row-splits
                    // rules 5 and 11). Before Word 2013 they are ignored in cells.
                    let legal = if legacy(doc) || frag_ri + 1 >= h.end {
                        None
                    } else {
                        let limit = bottom - margins[1];
                        let paras: Vec<&ParaPlace> = raised.iter().filter_map(|it| if let Item::Para(p) = it { Some(p) } else { None }).collect();
                        let mut cut = None;
                        for (i, p) in paras.iter().enumerate() {
                            let lines = &p.layout.lines[p.lines.start as usize..p.lines.end as usize];
                            let fit = lines.iter().take_while(|l| p.oy + l.top + l.fit_height() <= limit + EPS).count();
                            if fit == lines.len() {
                                // keepNext binds only the paragraph's last lines to
                                // the next paragraph (two under widow control, as
                                // in an ordinary cell): they move with it if its
                                // first line cannot stay here, and the rest of a
                                // long paragraph still fills this page (measured
                                // in Word; research word-row-splits rules 5, 11).
                                if p.layout.geom.keep_next
                                    && let Some(next) = paras.get(i + 1)
                                    && let Some(first) = next.layout.lines.get(next.lines.start as usize)
                                    && next.oy + first.top + first.fit_height() > limit + EPS
                                    && !lines.is_empty()
                                {
                                    let tail = if p.layout.geom.widow_control { 2 } else { 1 };
                                    let stay = if lines.len() > tail + 1 { lines.len() - tail } else { 0 };
                                    cut = Some(p.oy + lines[stay].top);
                                    break;
                                }
                                continue;
                            }
                            let mut stay = fit;
                            if p.layout.geom.keep_lines && p.lines.start == 0 {
                                stay = 0;
                            } else if p.layout.geom.widow_control {
                                if lines.len() - stay == 1 {
                                    stay = stay.saturating_sub(1);
                                }
                                if stay == 1 {
                                    stay = 0;
                                }
                            }
                            if stay < fit {
                                cut = Some(if stay == 0 { p.oy + lines[0].top } else { p.oy + lines[stay].top });
                                // A paragraph kept with this one gives up its last
                                // lines too, as in an ordinary cell.
                                if stay == 0
                                    && i > 0
                                    && paras[i - 1].layout.geom.keep_next
                                {
                                    let prev = paras[i - 1];
                                    let plines = &prev.layout.lines[prev.lines.start as usize..prev.lines.end as usize];
                                    if !plines.is_empty() {
                                        let tail = if prev.layout.geom.widow_control { 2 } else { 1 };
                                        let pstay = if plines.len() > tail + 1 { plines.len() - tail } else { 0 };
                                        cut = Some(prev.oy + plines[pstay].top);
                                    }
                                }
                            }
                            break;
                        }
                        cut
                    };
                    let past = lines_past(&raised, bottom - margins[1]);
                    let past = match (past, legal) {
                        (Some(cut), Some(legal)) => Some(cut.min(legal)),
                        (past, _) => past,
                    };
                    let (stays, rest, used) = match past {
                        Some(cut) => {
                            let (stays, rest) = part_items(&raised, cut);
                            (stays, rest.iter().map(|it| offset(it, 0.0, -cut)).collect(), cut - h.y + margins[1])
                        }
                        None => (raised, Vec::new(), *need),
                    };
                    let spare = (height - used).max(0.0);
                    let by = match v_align {
                        VAlign::Top => 0.0,
                        VAlign::Center => snap_points(spare / 2.0),
                        VAlign::Bottom => spare,
                    };
                    let (from, was, now) = (h.items.start, h.items.len(), stays.len());
                    self.page().items.splice(h.items.clone(), stays.iter().map(|it| offset(it, 0.0, by)));
                    if !rest.is_empty() {
                        *need -= used - margins[1] - (top - h.y);
                        (*v_align, *dy) = (VAlign::Top, 0.0);
                    }
                    h.rest = rest;
                    h.items.end = from + now;
                    for o in held.iter_mut().filter(|o| o.items.start >= from + was) {
                        o.items = o.items.start + now - was..o.items.end + now - was;
                    }
                }
                Fit::Fill => {
                    on_page.iter_mut().for_each(|it| if let Item::Rect { h, .. } | Item::Pattern { h, .. } = it { *h = height });
                    h.rest = on_page.to_vec();
                }
            }
        }
        held.retain(|h| !h.rest.is_empty());
    }

    /// Goes on with what's held from the page before, in cells from `y` on in a table at `table_x`.
    fn go_on_held(&mut self, held: &mut [OnPage], table_x: f32, y: f32) {
        for h in held {
            let at = self.page().items.len();
            let dx = table_x - h.x;
            for it in std::mem::take(&mut h.rest) {
                let it = match (&h.fit, &it) {
                    (Fit::Upright { margins, .. }, _) => offset(&it, dx, y + margins[0]),
                    (_, Item::Rect { x, w, .. } | Item::Pattern { x, w, .. }) => it.reshaped(x + dx, y, *w, 0.0),
                    _ => it,
                };
                self.push(it);
            }
            (h.items, h.x, h.y, h.goes_on) = (at..self.page().items.len(), table_x, y, true);
        }
    }

    /// The top of the first line held in merged cells that doesn't fit above `bottom`.
    fn held_past(&mut self, held: &[OnPage], bottom: f32) -> Option<f32> {
        let items = &self.page().items;
        held.iter().filter(|h| matches!(h.fit, Fit::Upright { v_align: VAlign::Top, .. })).filter_map(|h| lines_past(&items[h.items.clone()], bottom)).reduce(f32::min)
    }

    /// How much taller row `ri`, `height` high from here, has to be for the text going on from the
    /// page before in the merged cells that end with it (measured in Word).
    fn held_lacks(&self, held: &[OnPage], ri: usize, exact: bool, height: f32) -> f32 {
        if exact {
            return 0.0;
        }
        let lacks = |h: &OnPage| if let Fit::Upright { need, .. } = h.fit { h.y + need - self.y - height } else { 0.0 };
        held.iter().filter(|h| h.goes_on && h.end == ri + 1).map(lacks).fold(0.0, f32::max)
    }

    /// Lets go of what ends with row `ri`: shading from the page before now has its height, and text
    /// from there is cut off if the row is of `exact` height.
    fn let_go(&mut self, held: &mut Vec<OnPage>, ri: usize, bottom: f32, exact: bool) {
        for i in 0..held.len() {
            let o = held[i].clone();
            if o.end != ri + 1 || !o.goes_on {
                continue;
            }
            let items = &mut self.page().items;
            match (&mut items[o.items.start], &o.fit) {
                (Item::Rect { h, .. } | Item::Pattern { h, .. }, Fit::Fill) => *h = bottom - o.y,
                (_, Fit::Upright { need, margins, .. }) if exact && o.y + need - margins[1] > bottom + EPS => {
                    items.insert(o.items.end, Item::Clip(None));
                    items.insert(o.items.start, Item::cut_below(bottom));
                    for h in held.iter_mut().filter(|h| h.items.start >= o.items.end) {
                        h.items = h.items.start + 2..h.items.end + 2;
                    }
                }
                _ => {}
            }
        }
        held.retain(|o| o.end > ri + 1);
    }

    /// Places the objects on the page that are anchored in row `ri`, and those of the rows after it
    /// that reach up to it. Returns what goes over the row's text.
    fn place_outside(&mut self, tl: &crate::table::TableOut, outside: &mut [Vec<Outside>], ri: usize) -> Vec<Item> {
        let mut over = Vec::new();
        if ri >= outside.len() {
            return over;
        }
        let (mut top, y, below) = (self.y, self.y, self.y + tl.rows[ri].height);
        let page_h = self.out.pages.last().map_or(f32::MAX, |p| p.h);
        for (k, objects) in outside.iter_mut().enumerate().skip(ri) {
            // They go to the next page with their row.
            if top + tl.rows[k].height > self.bottom + EPS && !(k == ri && self.at_top) {
                break;
            }
            let by = |o: &Outside| match o.stays {
                Some([y0, y1]) => top.min(page_h - y1).max(-y0),
                None => if o.by_row { top } else { 0.0 },
            };
            // Tight and through objects push on only the rows whose top they start above. If the text
            // area of their row's last cell ends right of the column, they push on their own row
            // always, and the one above if they reach up to it, by their whole box and by their
            // outline where that's larger (measured in Word).
            let late = !self.sticks_out(tl, k, tl.x);
            let boxed = |o: &Outside| o.room.filter(|_| !late);
            // One that leaves its own row no room on the page doesn't push the rows above it either.
            let after = top + tl.rows[k].height - y;
            let bottom = self.bottom + EPS;
            let room = |o: &Outside| o.excl.iter().chain(&boxed(o)).all(|e| e.y1 + e.out + by(o) + after <= bottom);
            let reaches = |o: &Outside| o.excl.iter().chain(&boxed(o)).any(|e| e.y0 + by(o) < if !e.poly { below + 0.5 } else { EPS + if late { y } else { below } });
            for o in objects.extract_if(.., |o| {
                let up = k > ri && reaches(o);
                o.crowds |= up && !room(o);
                k == ri || up && room(o)
            }) {
                let dy = by(&o);
                let moved = o.items.iter().map(|it| offset(it, 0.0, dy));
                if o.behind {
                    moved.for_each(|it| self.push(it));
                } else {
                    over.extend(moved);
                }
                let above = o.excl.iter().any(|e| e.y0 + dy < top - EPS);
                self.rooms.extend(boxed(&o).map(|e| Excl { y0: e.y0 + dy - 2.0 * EPS, y1: e.y1 + dy, ..e }));
                // (One of a further row right at the top of this counts as above it.)
                let up = if late && k > ri { 2.0 * EPS } else { 0.0 };
                for e in o.excl {
                    // (A row that touches a square one goes beside or below it too.)
                    let e = Excl { y0: e.y0 + dy - if e.poly { up } else { EPS }, y1: e.y1 + dy, ..e };
                    if e.poly && k == ri && late && !above { self.own_excl.push(e) } else { self.excl.push(e) }
                }
            }
            top += tl.rows[k].height;
        }
        over
    }

    /// Whether the text area of the last cell in row `ri` of a table `x` from the column ends right
    /// of the column. A right-aligned table's never does (measured in Word).
    fn sticks_out(&self, tl: &crate::table::TableOut, ri: usize, x: f32) -> bool {
        tl.align != Some(Align::Right) && tl.text_ends.get(ri).is_some_and(|end| x + end > self.col_w + EPS)
    }

    /// Where an inline table's rows from `ri` on, `h` high in all, go instead of `x` (from the column) and `y`
    /// when wrapped objects are in their way: in the first gap beside those with room for the
    /// table, aligned in it, or else below them (measured in Word).
    fn beside(&self, tl: &crate::table::TableOut, ri: usize, x: f32, y: f32, h: f32) -> Option<(f32, f32)> {
        let width = tl.edges.last().copied().unwrap_or(0.0);
        let (col0, col1) = (self.col_x, self.col_x + self.col_w);
        // It goes only on the sides that text goes on (measured in Word).
        let side = |e: &Excl| match e.open_side(col0, legacy(self.doc)) {
            WrapSide::Largest if e.x0 - col0 >= col1 - e.x1 => WrapSide::Left,
            WrapSide::Largest => WrapSide::Right,
            side => side,
        };
        // Before Word 2013 a tight or through object that starts below a row's top doesn't move it,
        // unless the row sticks out of the column (measured in Word).
        let late = legacy(self.doc) && !self.sticks_out(tl, ri, x);
        let mut at = (x, y);
        loop {
            let (left, right) = (col0 + at.0 - tl.around[0] + tl.over[0], col0 + at.0 + width + tl.around[1] - tl.over[1]);
            let mut near: Vec<&Excl> = self.excl.iter().chain(&self.rooms).filter(|e| !(late && e.poly && e.y0 > at.1 - EPS) && e.x1 > col0 && e.x0 < col1 && e.y0 < at.1 + h - EPS && e.y1 + e.out > at.1 + EPS).collect();
            // (A centered one always is in the middle of its gap.)
            let moves = tl.align == Some(Align::Center) && !near.is_empty();
            if !moves && !near.iter().any(|e| e.full || e.x0 < right - EPS && e.x1 > left + EPS || side(e) == if e.x1 <= left + EPS { WrapSide::Left } else { WrapSide::Right }) {
                break;
            }
            near.sort_by(|a, b| a.x0.total_cmp(&b.x0));
            let mut from = col0;
            let mut gaps = Vec::new();
            let mut open = true;
            for e in &near {
                let side = side(e);
                gaps.push((from, if e.full || !open || side == WrapSide::Right { from } else { e.x0 }));
                from = from.max(if e.full { col1 } else { e.x1 });
                open = side != WrapSide::Left;
            }
            gaps.push((from, if open { col1 } else { from }));
            let indent = if matches!(tl.align, Some(Align::Center | Align::Right)) { 0.0 } else { (tl.x - tl.around[0]).max(0.0) };
            let need = indent + width + tl.around[0] + tl.around[1] - tl.over[0].max(tl.over[1]);
            // Before Word 2013 that's the first gap with room for text (half as much beside tight and
            // through objects), or none (measured in Word).
            if legacy(self.doc) {
                let least = if near.iter().all(|e| e.poly) { 9.0 } else { 18.0 };
                gaps.retain(|(a, b)| b - a >= least);
                gaps.truncate(1);
            }
            let fits = gaps.into_iter().find(|(a, b)| b - a > 0.0 && need <= b - a + EPS);
            at = match fits {
                Some((a, b)) => {
                    let place = match tl.align {
                        Some(Align::Center) => a + (b - a - width) / 2.0,
                        Some(Align::Right) => b - width + tl.over[1] - tl.around[1],
                        _ => a + tl.x,
                    };
                    (place - col0, at.1)
                }
                None => (tl.x, near.iter().map(|e| e.y1 + e.out).fold(f32::MAX, f32::min)),
            };
            if fits.is_some() {
                break;
            }
        }
        (at != (x, y)).then_some(at)
    }

    /// The room rows of the body's table `at` need from row `from` on: a row whose first paragraph
    /// is kept with the next stays with the next row, or what follows the table, whatever its
    /// other paragraphs say (measured in Word).
    fn rows_need(&self, eng: &mut Engine, t: &Table, tl: &crate::table::TableOut, from: usize, at: usize) -> f32 {
        let shown = crate::table::shown_rows(t);
        let t = shown.as_ref().map_or(t, |s| &s.0);
        let mut need = 0.0;
        for (ri, row) in tl.rows.iter().enumerate().skip(from) {
            if !row.header && !row.kept {
                return need + table_row_min_height(self.doc, row, &t.rows[ri].props, 2) + row.closing();
            }
            need += row.height;
        }
        if let Some(Block::Para(p)) = self.doc.body.get(at + 1)
            && tl.rows.last().is_some_and(|r| r.kept)
        {
            let pl = eng.para_layout_grid(self.doc, p, self.col_w, None, None, &[], self.grid);
            need += pl.geom.before + pl.lines.first().map_or(0.0, |l| self.fit_height(l));
        }
        need
    }

    /// Where a floating table that overlaps nothing (`w:tblOverlap="never"`) goes instead of `y`,
    /// and how many of its `rows` (heights) fit there, when the first `n0` would go at `y`: below
    /// a wrapped object in its way if those all fit above `lowest`, or else above it, from Word
    /// 2013 on, or else it stays. `None` sends it to the next page, as it would have to go above
    /// `highest` (measured in Word).
    fn clear_table(&self, [x0, x1]: [f32; 2], rows: &[[f32; 2]], n0: usize, y: f32, [highest, lowest]: [f32; 2]) -> Option<(f32, usize)> {
        let h0: f32 = rows[..n0].iter().map(|r| r[0]).sum();
        let (start, mut y, mut n, mut h) = (y, y, n0, h0);
        for _ in 0..16 {
            let hit = self.placed_floats.iter().chain(&self.placed_others).find(|o| {
                o.wrapped && x0 < o.x1 - EPS && x1 > o.x0 + EPS && y < o.y1 - EPS && y + h > o.y0 + EPS
            });
            let Some(o) = hit else { break };
            if o.y1 + h0 <= lowest + EPS {
                y = o.y1;
                (n, h) = (1, rows[0][0]);
                while n < n0 && y + h + rows[n][0] + rows[n][1] <= self.bottom + EPS {
                    h += rows[n][0];
                    n += 1;
                }
            } else if legacy(self.doc) || o.y0 < h0 {
                return Some((start, n0));
            } else if o.y0 - h0 >= highest {
                return Some((o.y0 - h0, n0));
            } else {
                return self.at_top.then_some((start, n0));
            }
        }
        Some((y, n))
    }

    /// A floating table: placed at its position (on this page) without taking part in the flow;
    /// the text after it wraps around it. Respects `w:dontBreakWrappedTables`: when false (modern
    /// Word default), multi-row floating tables overflowing the page split across pages; when true,
    /// the whole table moves to the next page instead of splitting.
    fn place_floating_table(&mut self, eng: &mut Engine, tl: &crate::table::TableOut, f: &TableFloat, no_overlap: bool, path: Path, grid_scale: f32, outside: Vec<Vec<Outside>>) {
        let pt = units::twips_to_pt;
        let width = tl.edges.last().copied().unwrap_or(0.0);
        let height: f32 = tl.rows.iter().map(|r| r.height).sum();
        let dont_break = self.doc.settings.dont_break_wrapped_tables;
        let legacy = (self.doc.settings.compat_mode != 0 && self.doc.settings.compat_mode < 15) || self.doc.settings.no_compat_mode;
        // Text-anchored tables (or non-page-anchored tables under `dontBreakWrappedTables`) move to
        // the next page when they don't fit on the current page.
        let first_h = tl.rows.first().map_or(height, |r| r.height);
        let need_h = if dont_break || tl.rows.len() <= 1 { height } else { first_h };
        if (f.v_anchor == AnchorRel::Paragraph || (dont_break && f.v_anchor != AnchorRel::Page)) && !self.at_top && self.y + units::placed_to_pt(f.y, f.v_anchor == AnchorRel::Paragraph) + need_h > self.bottom + EPS {
            self.advance(eng, false);
        }
        let place = |lo: f32, hi: f32, size: f32, al: Option<PosAlign>, off: f32| match al {
            Some(PosAlign::Start) => lo,
            Some(PosAlign::Center) => lo + (hi - lo - size) / 2.0,
            Some(_) => hi - size,
            None => lo + off,
        };
        let compute_y0 = |s: &Self, mt: f32, mb: f32, ph: f32| -> (f32, usize) {
            let (v0, v1) = match f.v_anchor {
                AnchorRel::Page => (0.0, ph),
                AnchorRel::Margin => (mt, ph - mb),
                _ => (s.y, s.y),
            };
            let (y_align, inset) = float_table_y_align(f, s.frame().even);
            let mut y0 = place(v0 + inset, v1 - inset, height, y_align, units::placed_to_pt(f.y, f.v_anchor == AnchorRel::Paragraph)).max(0.0);
            // First-page chunk: all rows when unbroken, or the prefix of rows (at least one)
            // fitting in the remaining body height `bottom - y` (or `bottom - y0` for text-anchored
            // tables). Word clamps `y0` up so this chunk doesn't run past the page's bottom edge
            // (measured in Word).
            let (chunk_rows, chunk_h) = if dont_break || tl.rows.len() <= 1 {
                (tl.rows.len(), height)
            } else {
                let avail = (s.bottom - if f.v_anchor == AnchorRel::Paragraph { y0 } else { s.y }).max(0.0);
                let mut n = 1usize;
                let mut h = first_h;
                for r in &tl.rows[1..] {
                    if h + r.height + r.closing() <= avail + EPS {
                        h += r.height;
                        n += 1;
                    } else {
                        break;
                    }
                }
                (n, h)
            };
            if s.pageless_w.is_none() && f.y_align.is_none() && y0 + chunk_h > ph + EPS {
                y0 = (ph - chunk_h).max(0.0);
            }
            (y0, chunk_rows)
        };
        let Some(page) = self.out.pages.last() else { return };
        let (mut pw, mut ph, mut mt, mut mb) = (page.w, page.h, page.margin_top, page.margin_bottom);
        let (mut ml, mut mr) = self.side_margins();
        let (mut y0, mut chunk_rows) = compute_y0(self, mt, mb, ph);
        let heights: Vec<[f32; 2]> = tl.rows.iter().map(|r| [r.height, r.closing()]).collect();
        let no_overlap = no_overlap && self.pageless_w.is_none();
        // Moving up, it stays below the text before it, and in the margins if it's placed by them.
        let highest = |s: &Self, mt: f32| match (f.v_anchor, s.at_top) {
            (AnchorRel::Margin, true) => mt,
            (_, true) => 0.0,
            _ => s.y,
        };
        let lowest = |s: &Self, ph: f32| if f.v_anchor == AnchorRel::Paragraph { s.bottom } else { ph };
        let mut x = float_table_x(f, self.frame().even, width, tl.float_shift, pw, ml, mr, self.col_x, self.col_w);
        let moves = no_overlap
            && self.clear_table([x, x + width], &heights, chunk_rows, y0, [highest(self, mt), lowest(self, ph)]).is_some_and(|c| c.0 != y0);
        // In Word 2013+ (compatMode >= 15), a page/margin-anchored floating table whose first row
        // still extends past the bottom margin moves to the next page when content already sits on
        // this page (measured in Word).
        if !legacy && !moves && self.pageless_w.is_none() && f.v_anchor != AnchorRel::Paragraph && !self.at_top && y0 + first_h > self.bottom + EPS {
            self.advance(eng, false);
            let Some(page) = self.out.pages.last() else { return };
            (pw, ph, mt, mb) = (page.w, page.h, page.margin_top, page.margin_bottom);
            (ml, mr) = self.side_margins();
            (y0, chunk_rows) = compute_y0(self, mt, mb, ph);
            x = float_table_x(f, self.frame().even, width, tl.float_shift, pw, ml, mr, self.col_x, self.col_w);
        }
        let d = f.dist.map(pt);
        // How many rows go on this page, once the table has moved clear of another object.
        let mut cut = None;
        if no_overlap {
            let mut clear = self.clear_table([x, x + width], &heights, chunk_rows, y0, [highest(self, mt), lowest(self, ph)]);
            if clear.is_none() {
                self.advance(eng, false);
                let Some(page) = self.out.pages.last() else { return };
                (ph, mt, mb) = (page.h, page.margin_top, page.margin_bottom);
                (y0, chunk_rows) = compute_y0(self, mt, mb, ph);
                clear = self.clear_table([x, x + width], &heights, chunk_rows, y0, [highest(self, mt), lowest(self, ph)]);
            }
            if let Some((y, n)) = clear.filter(|c| c.0 != y0) {
                (y0, cut) = (y, Some(n));
            }
        }
        let block = path[0];
        if let Some(raised) = self.raised(block) {
            y0 = raised.at.1;
        }
        // Before Word 2013 objects placed outside its cells go as far from the page's top as it is
        // from its anchor's, whichever row they're in, and from its left (measured in Word).
        let place_outside = |s: &mut Self, objects: &[Outside], top: f32, over: &mut Vec<Item>| {
            for o in objects {
                let (dx, dy) = (if o.by_column { x - tl.float_shift - s.col_x } else { 0.0 }, if o.by_row { (top - s.y).max(0.0) } else { 0.0 });
                let moved = o.items.iter().map(|it| offset(it, dx, dy));
                if o.behind {
                    moved.for_each(|it| s.push(it));
                } else {
                    over.extend(moved);
                }
                s.excl.extend(o.excl.iter().map(|e| Excl { x0: e.x0 + dx, x1: e.x1 + dx, y0: e.y0 + dy, y1: e.y1 + dy, ..*e }));
            }
        };
        let mut over = Vec::new();
        // Before Word 2013, a page/margin-anchored floating table keeps its `chunk_rows` first-page
        // rows together even when they extend into the bottom margin, splitting remaining rows onto
        // the next page; text-anchored tables and Word 2013+ split at `self.bottom`.
        let legacy_chunk = legacy && f.v_anchor != AnchorRel::Paragraph;
        let can_split = !dont_break
            && tl.rows.len() > 1
            && self.pageless_w.is_none()
            && match cut {
                Some(n) => n < tl.rows.len(),
                None if legacy_chunk => chunk_rows < tl.rows.len(),
                None => y0 + height > self.bottom + EPS,
            };
        if !can_split {
            let mut y = y0;
            for (row, objects) in tl.rows.iter().zip(&outside) {
                place_outside(self, objects, y0, &mut over);
                for it in &row.items {
                    let it = table_offset(self.doc, it, x, y);
                    self.push(it);
                }
                y += row.height;
            }
            over.into_iter().for_each(|it| self.push(it));
            self.wrap_around(block, (x, y0), Excl { x0: x - tl.around[0] - d[0], x1: x + width + tl.around[1] + d[1], y0: y0 - d[2], y1: y + d[3], full: false, side: WrapSide::BothSides, poly: false, out: 0.0, drawn: false, frame: false });
            self.placed_others.push(PlacedFloat { x0: x, y0, x1: x + width, y1: y, allow_overlap: true, wrapped: true });
            let pg = self.page_no();
            self.out.tables.push(crate::TableBox { page: pg, path, top: y0, bottom: y, edges: tl.edges.iter().map(|e| x + e).collect(), scale: grid_scale, rtl: tl.rtl });
            return;
        }
        // Split a tall floating table across pages row-by-row (repeating header rows).
        let header_rows: Vec<usize> = tl.rows.iter().take_while(|r| r.header).enumerate().map(|(i, _)| i).collect();
        let mut seg_top = y0;
        let mut y = y0;
        let mut placed_any = false;
        let mut held = Vec::new();
        let mut on_first_page = true;
        for (ri, row) in tl.rows.iter().enumerate() {
            let opened;
            let mut row = row;
            let split_here = if let Some(n) = cut {
                ri == n
            } else if on_first_page && legacy_chunk {
                ri == chunk_rows
            } else {
                placed_any && y + row.height + row.closing() > self.bottom + EPS
            };
            if split_here {
                std::mem::take(&mut over).into_iter().for_each(|it| self.push(it));
                self.wrap_around(block, (x, seg_top), Excl { x0: x - tl.around[0] - d[0], x1: x + width + tl.around[1] + d[1], y0: seg_top - d[2], y1: y + d[3], full: false, side: WrapSide::BothSides, poly: false, out: 0.0, drawn: false, frame: false });
                self.placed_others.push(PlacedFloat { x0: x, y0: seg_top, x1: x + width, y1: y, allow_overlap: true, wrapped: true });
                let pg = self.page_no();
                self.out.tables.push(crate::TableBox { page: pg, path: path.clone(), top: seg_top, bottom: y, edges: tl.edges.iter().map(|e| x + e).collect(), scale: grid_scale, rtl: tl.rtl });
                let mut below = 0.0;
                if let Some(p) = &tl.rows[ri - 1].parted {
                    for it in &p.close {
                        self.push(table_offset(self.doc, it, x, y));
                    }
                    below = p.close_w;
                }
                self.fit_held(eng, &mut held, ri, ri.saturating_sub(1), y, below, None);
                self.advance(eng, false);
                y = self.top;
                seg_top = y;
                on_first_page = false;
                cut = None;
                if no_overlap {
                    let mut rest = heights[ri..].to_vec();
                    rest[0][0] += header_rows.iter().map(|&hi| heights[hi][0]).sum::<f32>();
                    let mut left = self.bottom - y;
                    let fit = rest.iter().take_while(|&&[h, closing]| {
                        left -= h;
                        left >= closing - EPS
                    });
                    let bounds = [highest(self, self.top), self.bottom];
                    if let Some((clear, n)) = self.clear_table([x, x + width], &rest, fit.count().max(1), y, bounds).filter(|c| c.0 != y) {
                        (y, seg_top, cut) = (clear, clear, Some(ri + n));
                    }
                }
                for &hi in &header_rows {
                    let hr = &tl.rows[hi];
                    for it in &hr.items {
                        self.push(table_offset(self.doc, it, x, y));
                    }
                    y += hr.height;
                }
                self.go_on_held(&mut held, x, y);
                if header_rows.is_empty() && let Some(r) = row.opening(self.doc) {
                    opened = r;
                    row = &opened;
                }
            }
            place_outside(self, &outside[ri], seg_top, &mut over);
            self.hold(&mut held, row, ri, x, y);
            for it in &row.items {
                self.push(table_offset(self.doc, it, x, y));
            }
            y += row.height;
            self.let_go(&mut held, ri, y, tl.rows[ri].exact);
            placed_any = true;
        }
        over.into_iter().for_each(|it| self.push(it));
        self.wrap_around(block, (x, seg_top), Excl { x0: x - tl.around[0] - d[0], x1: x + width + tl.around[1] + d[1], y0: seg_top - d[2], y1: y + d[3], full: false, side: WrapSide::BothSides, poly: false, out: 0.0, drawn: false, frame: false });
        self.placed_others.push(PlacedFloat { x0: x, y0: seg_top, x1: x + width, y1: y, allow_overlap: true, wrapped: true });
        let pg = self.page_no();
        self.out.tables.push(crate::TableBox { page: pg, path, top: seg_top, bottom: y, edges: tl.edges.iter().map(|e| x + e).collect(), scale: grid_scale, rtl: tl.rtl });
    }

    /// Lays out headers and footers on every page with real page numbers.
    fn finish(mut self, eng: &mut Engine) -> DocLayout {
        if self.pageless_w.is_some()
            && let Some(p) = self.out.pages.first_mut()
        {
            let content_bottom = self.max_y.max(self.y);
            p.h = (content_bottom + self.footnote_h + 72.0).max(792.0);
            self.bottom = p.h - 36.0;
        }
        self.finish_column_seps();
        if self.footnotes_beneath_text && !self.notes_done && !(self.footnotes.is_empty() && self.footnote_cont.is_empty() && self.footnote_defer.is_empty()) {
            self.add_final_table_gap(eng);
        }
        self.finish_footnotes(eng);
        self.valign_page();
        self.drain_footnotes(eng);
        for (pi, page) in self.out.pages.iter().enumerate() {
            for (k, it) in page.items.iter().enumerate() {
                if let Item::Para(pp) = it {
                    self.out.index.entry((pp.story, pp.path.clone())).or_default().push((pi as u32, k as u32, false));
                    for n in 1..=pp.layout.shaped.joins.len() {
                        let mut path = pp.path.clone();
                        *path.last_mut().unwrap() += n as u32;
                        self.out.index.entry((pp.story, path)).or_default().push((pi as u32, k as u32, false));
                    }
                }
            }
        }
        let doc = self.doc;
        let sections = doc.sections();
        // A section's page-number format (`pgNumType`) applies to its pages.
        let page_fmt = |sect: u32| sections.get(sect as usize).map_or(NumberFormatKind::Decimal, |s| s.1.page_num_format);
        let chapters = crate::fields::page_chapters(doc, &self.out.pages);
        let page_text = |pi: usize, p: &Page| match (chapters[pi].as_str(), page_fmt(p.section)) {
            ("", fmt) => crate::fields::page_number_text(p.number, fmt),
            (chapter, NumberFormatKind::None) => chapter.to_owned(),
            (chapter, fmt) => format!("{chapter}{}", crate::fields::page_number_text(p.number, fmt)),
        };
        let labels: Vec<String> = if eng.field_state.has_pageref {
            self.out.pages.iter().enumerate().map(|(pi, p)| page_text(pi, p)).collect()
        } else {
            Vec::new()
        };
        eng.field_state.finish_pages(doc, &self.out.pages, &labels);
        let total_pages = self.out.pages.len() as u32;
        let total = total_pages.to_string();
        let mut sect_counts: rustc_hash::FxHashMap<u32, u32> = rustc_hash::FxHashMap::default();
        for (pi, p) in self.out.pages.iter().enumerate() {
            if self.blanks.binary_search(&pi).is_err() {
                *sect_counts.entry(p.section).or_insert(0) += 1;
            }
        }
        for pi in 0..self.out.pages.len() {
            if self.blanks.binary_search(&pi).is_ok() {
                continue;
            }
            let page = &self.out.pages[pi];
            let (page_num, page_sect, header, footer) = (page.number, page.section, page.header, page.footer);
            let number = page_text(pi, page);
            let pinfo = crate::fields::PageInfo {
                page: &number,
                chapter: &chapters[pi],
                num_pages: &total,
                page_num,
                total_pages,
                section: page_sect + 1,
                section_pages: sect_counts.get(&page_sect).copied().unwrap_or(1),
                page_idx: pi,
            };
            eng.printed = Some(([number.clone(), total.clone(), pinfo.chapter.to_string()], crate::fields::PageInfo { page: "", num_pages: "", chapter: "", ..pinfo }));
            let sect = sections.get(page_sect as usize).map(|s| s.1.clone()).unwrap_or_else(|| doc.final_section.clone());
            let pt = units::twips_to_pt;
            let x = page.margin_left;
            let w = (page.w - page.margin_left - page.margin_right).max(1.0);
            let mut hf_items = Vec::new();
            if !doc.settings.hide_background && let Some((media, w, h)) = &doc.settings.background_tile {
                let cols = (page.w / w).ceil() as usize;
                let rows = (page.h / h).ceil() as usize;
                // Bound display-list growth for tiny tiles on large pages.
                if cols.saturating_mul(rows) <= 16384 {
                    for row in 0..rows {
                        for col in 0..cols {
                            hf_items.push(Item::Image {
                                x: col as f32 * w, y: row as f32 * h, w: *w, h: *h, media: media.clone(),
                                crop: [0.0; 4], adjust: ImageAdjust::default(), src: None, front: false, height: 0,
                            });
                        }
                    }
                }
            }
            hf_items.append(&mut self.out.pages[pi].hf_items);
            if let Some(i) = header
                && doc.header_footers.get(i as usize).is_some()
            {
                let mut tmp = Vec::new();
                let page = &self.out.pages[pi];
                let fr = Frame { w: page.w, h: page.h, ml: page.margin_left, mr: page.margin_right, mt: page.margin_top, mb: page.margin_bottom, body: page.body, ox: x, oy: pt(sect.header_dist), grid: crate::DocGrid::default(), text_frame: None, frame_h_space: 0.0, column: None, even: page.number % 2 == 0, grid_x: x, grid_y: pt(sect.header_dist) };
                layout_hf(eng, doc, &sect, i, w, &pinfo, Some(&fr), &mut tmp, None);
                hf_items.extend(tmp.iter().map(|it| offset(it, x, pt(sect.header_dist))));
            }
            if let Some(i) = footer
                && doc.header_footers.get(i as usize).is_some()
            {
                let mut tmp = Vec::new();
                let page = &self.out.pages[pi];
                let mut fr = Frame { w: page.w, h: page.h, ml: page.margin_left, mr: page.margin_right, mt: page.margin_top, mb: page.margin_bottom, body: page.body, ox: x, oy: footer_probe(doc, page.h, page.body.1), grid: crate::DocGrid::default(), text_frame: None, frame_h_space: 0.0, column: None, even: page.number % 2 == 0, grid_x: x, grid_y: 0.0 };
                // The footer's top depends on its height: measure, then place.
                let h = layout_hf(eng, doc, &sect, i, w, &pinfo, Some(&fr), &mut tmp, None);
                let top = self.out.pages[pi].h - pt(sect.footer_dist) - h;
                fr.oy = top;
                fr.grid_y = top;
                tmp.clear();
                layout_hf(eng, doc, &sect, i, w, &pinfo, Some(&fr), &mut tmp, None);
                hf_items.extend(tmp.iter().map(|it| offset(it, x, top)));
            }
            for (k, it) in hf_items.iter().enumerate() {
                if let Item::Para(pp) = it {
                    for n in 0..=pp.layout.shaped.joins.len() {
                        let mut path = pp.path.clone();
                        *path.last_mut().unwrap() += n as u32;
                        self.out.index.entry((pp.story, path)).or_default().push((pi as u32, k as u32, true));
                    }
                }
            }
            self.out.pages[pi].hf_items = hf_items;
            eng.printed = None;
        }
        self.out.complete = !self.stopped_early;
        self.out
    }
}

pub(crate) fn layout_document(eng: &mut Engine, doc: &Document, pageless_w: Option<f32>, max_pages: Option<usize>) -> DocLayout {
    let mut p = Paginator {
        vertical: false,
        doc,
        out: DocLayout::default(),
        blanks: Vec::new(),
        sect: doc.final_section.clone(),
        grid: crate::DocGrid::default(),
        section_index: 0,
        headers: HfRefs::default(),
        footers: HfRefs::default(),
        next_number: 1,
        page_in_section: 0,
        section_from: (0, 0),
        col_x: 0.0,
        col_w: 0.0,
        top: 0.0,
        bottom: 0.0,
        y: 0.0,
        at_top: true,
        explicit_top: true,
        carry: None,
        above_after: 0.0,
        next_continuous: false,
        styles_have_frames: doc.styles.styles.iter().any(|s| s.para.extra.as_deref().is_some_and(|x| x.contains("<w:framePr"))),
        after_pg_brk: false,
        chain: None,
        open_box: None,
        prev: None,
        pending_after: 0.0,
        footnote_h: 0.0,
        footnotes: Vec::new(),
        footnote_cont: Vec::new(),
        footnote_defer: Vec::new(),
        notes_done: false,
        note_split: false,
        column_notes: false,
        noted_splits: false,
        footnotes_beneath_text: false,
        notice_h: 0.0,
        table_tail_done: false,
        cols: Vec::new(),
        col: 0,
        column_sep: false,
        region_top: 0.0,
        max_y: 0.0,
        overflowed: false,
        balance: None,
        balanced: None,
        balancing: false,
        page_start: None,
        filled: (0.0, 0.0),
        own_excl: Vec::new(),
        rooms: Vec::new(),
        excl: Vec::new(),
        frames_bottom: 0.0,
        placed_floats: Vec::new(),
        placed_others: Vec::new(),
        raised: Vec::new(),
        last_float: None,
        pass_floats: Vec::new(),
        line_frame: None,
        pushed: Vec::new(),
        line_num: 0,
        pageless_w,
        max_pages,
        stopped_early: false,
        note_reserve: Vec::new(),
        note_areas: Vec::new(),
        note_trial: false,
        note_reject: false,
        note_cap: Vec::new(),
        note_stop: None,
        note_cont: None,
        note_chain_used: false,
        note_table_used: false,
        note_area_cache: Default::default(),
    };
    eng.shaper.ink = doc.settings.background.filter(|_| !doc.settings.hide_background).map_or(Rgb::BLACK, crate::shape::ink_on);
    let mut counter = Counter::default();
    let sections = doc.sections();
    for (si, (range, sect)) in sections.iter().enumerate() {
        if p.stopped_early {
            break;
        }
        let direction = |names: &[&str]| sect.extra.as_deref().and_then(|x| x.split_once("<w:textDirection "))
            .and_then(|(_, tail)| tail.split_once('>'))
            .is_some_and(|(tag, _)| names.iter().any(|v| tag.contains(&format!("w:val=\"{v}\""))));
        // (Tables and pictures aren't turned with the page yet.)
        p.vertical = pageless_w.is_none()
            && direction(&["rl", "tbRl", "btLr"])
            && doc.body[range.clone()].iter().all(|block| matches!(block, Block::Para(para) if para.objects.is_empty()));
        p.begin_section(eng, si as u32, sect);
        eng.shaper.vertical = p.out.pages.last().is_some_and(|page| page.vertical);
        eng.shaper.upright = eng.shaper.vertical && !direction(&["btLr"]);
        let next_continuous = sections.get(si + 1).is_some_and(|(_, n)| runs_on(sect, n));
        p.next_continuous = next_continuous;
        // Endnotes gathered at the end of the document follow the last section the way a
        // continuous break does: Word balances its columns above them.
        let endnotes_follow = si + 1 == sections.len() && !doc.settings.endnotes_at_section_end && !doc.endnotes.is_empty();
        // From Word 2013, footnotes in columns have one area under all of them, so a
        // section with them is placed again with each page's area kept free.
        fn noted(blocks: &[Block]) -> bool {
            blocks.iter().any(|b| match b {
                Block::Para(p) => p.objects.iter().any(|o| matches!(o, Inline::FootnoteRef(_))),
                Block::Table(t) => t.rows.iter().flat_map(|r| &r.cells).flat_map(|c| &c.blocks).any(|b| noted(std::slice::from_ref(b))),
            })
        }
        if p.cols.len() > 1 && (next_continuous || endnotes_follow) {
            p.place_balanced(eng, range.clone(), &mut counter);
        } else if p.note_columns().is_some() && (noted(&doc.body[range.clone()]) || !p.footnote_cont.is_empty() || !p.footnote_defer.is_empty()) {
            p.place_note_columns(eng, range.clone(), &mut counter);
        } else {
            p.place_range(eng, range.clone(), &mut counter);
        }
        eng.shaper.vertical = false;
        eng.shaper.upright = false;
        if !p.stopped_early && doc.settings.endnotes_at_section_end && !doc.endnotes.is_empty() {
            let mut ids = Vec::new();
            for bi in range.clone() {
                if let Block::Para(para) = &doc.body[bi] {
                    for o in &para.objects {
                        if let Inline::EndnoteRef(id) = o
                            && !ids.contains(id)
                        {
                            ids.push(*id);
                        }
                    }
                }
            }
            if !ids.is_empty() {
                // In Word 2010 and older (compatibilityMode < 15), beneathText footnotes come
                // before endnotes; Word 2013+ places endnotes before beneathText footnotes.
                if doc.settings.compat_mode < 15 && p.footnotes_beneath_text && !(p.footnotes.is_empty() && p.footnote_cont.is_empty() && p.footnote_defer.is_empty()) {
                    p.finish_footnotes(eng);
                    p.drain_footnotes(eng);
                }
                p.place_endnotes_for(eng, Some(&ids));
            }
        }
    }
    if p.out.pages.is_empty() {
        let s = doc.final_section.clone();
        p.begin_section(eng, 0, &s);
    }
    if !p.stopped_early && !doc.settings.endnotes_at_section_end {
        if doc.settings.compat_mode < 15 && p.footnotes_beneath_text && !doc.endnotes.is_empty() && !(p.footnotes.is_empty() && p.footnote_cont.is_empty() && p.footnote_defer.is_empty()) {
            p.add_final_table_gap(eng);
            p.finish_footnotes(eng);
            p.drain_footnotes(eng);
        }
        p.place_endnotes_for(eng, None);
    }
    p.finish(eng)
}

/// Whether a paragraph has something before its first object.
fn starts_with_text(block: &Block) -> bool {
    matches!(block, Block::Para(p) if !p.text.starts_with(OBJ))
}

/// Horizontal position of a floating table. For `horzAnchor="page"` with `left`/`right`
/// alignment, Word places narrow tables in the corresponding page margin beside the text area
/// (`ml - leftFromText - w` or `pw - mr + rightFromText`), falling back to the page edge when
/// the table doesn't fit in the margin (measured in Word).
fn float_table_x(f: &TableFloat, even: bool, tw: f32, float_shift: f32, pw: f32, ml: f32, mr: f32, col_x: f32, col_w: f32) -> f32 {
    let pt = units::twips_to_pt;
    let (h0, h1) = match f.h_anchor {
        AnchorRel::Page => (0.0, pw),
        AnchorRel::Margin => (ml, pw - mr),
        _ => (col_x, col_x + col_w),
    };
    let x_align = f.x_align.map(|al| al.on_page(even));
    let base = match x_align {
        Some(PosAlign::Start) => h0,
        Some(PosAlign::Center) => h0 + (h1 - h0 - tw) / 2.0,
        Some(_) => h1 - tw,
        None => h0 + units::placed_to_pt(f.x, false),
    } + float_shift;
    if f.h_anchor == AnchorRel::Page {
        match x_align {
            Some(PosAlign::Start) => (ml - pt(f.dist[0]) - tw).max(base),
            Some(PosAlign::End) => (pw - mr + pt(f.dist[1])).min(base),
            _ => base,
        }
    } else {
        base
    }
}

/// A floating table's vertical alignment on an even- or odd-numbered page, and how far it stays from
/// the edges it's aligned to.
fn float_table_y_align(f: &TableFloat, even: bool) -> (Option<PosAlign>, f32) {
    let sided = matches!(f.y_align, Some(PosAlign::Inside | PosAlign::Outside));
    (f.y_align.map(|al| al.on_page(even)), if sided && f.v_anchor == AnchorRel::Page { INSIDE_PAGE } else { 0.0 })
}

#[cfg(test)]
mod tests {
    /// Word's places of centred VML shapes a half twip off, in twips (`wmpos_*`).
    #[test]
    fn centred_shapes_round_half_twips_as_word_does() {
        for (from, to, size, word) in [(0, 11_907, 6770, 2569), (0, 16_839, 492, 8173), (0, 16_839, 8040, 4399), (0, 16_839, 6144, 5348), (1417, 10_489, 3171, 4368), (1417, 10_489, 4713, 3596)] {
            let pt = |v: i32| v as f32 / 20.0;
            assert_eq!((super::centred(pt(from), pt(to), pt(size)) * 20.0).round() as i32, word);
        }
    }
}

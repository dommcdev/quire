//! Where a line's letters are printed: on the whole dots of a 600 dpi printer, by Word's rules
//! (`quire_place`, `docs/research/word-text.md`). Layout never depends on this.

use std::ops::Range;
use std::sync::OnceLock;

use quire_model::*;
use quire_place::{Align as Side, Glyph, Line, dots, from_points, hinted, marks, snap};
use rustc_hash::FxHashMap;

use crate::para::{Frag, ObjPlace, ParaLayout, TabLeaderPlace};
use crate::shape::{DrawStyle, Kind, ObjBox, Relief, scaled_advance};
use crate::{GlyphFont, GlyphRunOut, ParaPlace};

/// Whether `c` is a letter or sign of the scripts whose places have been measured.
fn measured(c: char) -> bool {
    // (Phonetic letters with their marks, the narrow no-break space and typed ligatures too: one
    // that isn't leaves its whole piece at exact advances.)
    matches!(c, ' '..='\u{2FF}' | '\u{370}'..='\u{52F}' | '\u{1E00}'..='\u{1FFF}' | '\u{2002}' | '\u{2010}'..='\u{2027}' | '\u{202F}' | '\u{2030}'..='\u{205E}' | '\u{20A0}'..='\u{20BF}' | '\u{2100}'..='\u{214F}' | '\u{FB00}'..='\u{FB06}')
        && c != '\u{AD}'
}

/// East Asian letters and punctuation: their rounding goes on like that of other letters, from a printed
/// em or what squeezed punctuation has left of it (measured in MS Mincho, MS PMincho, SimSun, PMingLiU,
/// Yu Mincho and Microsoft JhengHei UI, and in 50 real documents).
fn wide(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{30FF}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{FF01}'..='\u{FF60}')
}

/// Arrows, boxes, check marks and other symbols, often from another font than the text around them: a
/// letter of the line like any other, whose rounding goes on across it.
fn symbol(c: char) -> bool {
    matches!(c, '\u{2190}'..='\u{2BFF}')
}

/// Points in twips. Nearly always whole, but layout has them in 1/4096 pt: 18 twips are 7.5 dots, and a bit
/// less would round down.
fn twips(points: f32) -> f64 {
    let twips = f64::from(points) * 20.0;
    if (twips - twips.round()).abs() < 0.003 { twips.round() } else { twips }
}

impl DrawStyle {
    /// Whether its letters are printed by the measured rules: upright on the line, as wide as they are,
    /// without effects.
    pub fn printable(&self) -> bool {
        let key = self.font_name();
        self.plain() && !symbols::is_symbol_font(key)
    }

    fn prints_wide(&self) -> bool {
        let key = self.font_name();
        self.plain()
            && self.letter_spacing == 0.0
            && self.scale_x == 1.0
            && (crate::metric_override::is_east_asian_font(key) || key == "microsoft jhenghei ui")
    }

    fn plain(&self) -> bool {
        let fx = &self.fx;
        (self.scale_x == 1.0 && self.width_percent == 100 || self.printed_width().is_some())
            && !(self.upright || self.leans || self.hidden || self.fitted.is_some())
            && !(fx.hollow || fx.relief != Relief::None || fx.shadow.is_some() || fx.stroke.is_some() || fx.fill.as_ref().is_some_and(|f| f.gradient.is_some()))
    }

    /// The size it's printed at, in dots.
    pub fn em(&self) -> i32 {
        quire_place::em_dots(f64::from(self.size))
    }

    /// A letter whose advance in layout is `adv` points, kerning and spacing included: its exact
    /// and its starting width in dots. `own` is its width by itself in 2048ths of an em.
    fn glyph(&self, c: char, adv: f32, own: Option<i32>) -> Glyph {
        let size = f64::from(self.size);
        let spacing = self.letter_spacing * self.scale_x;
        let (more, step) = if spacing == 0.0 { (0.0, 0) } else { quire_place::letter_spacing(twips(spacing)) };
        // Nearly always a whole number, which points only come near.
        let design = (f64::from(adv) - f64::from(spacing)) / size * 2048.0;
        let design = if (design - design.round()).abs() < 0.015 { design.round() } else { design };
        let em = self.em();
        let own = own.unwrap_or((design / f64::from(self.scale_x)).round() as i32);
        let ligatures = self.ligatures && self.letter_spacing == 0.0;
        let native = if ligatures || self.kern && !self.uses_legacy_pairs() && !self.metrics.is_some_and(crate::font_kerns::is_old) {
            quire_place::shaped_advance(design, em)
        } else {
            let face = hinted::Face::find(self.font_name(), self.bold, self.italic);
            let normal = hinted::starting_advance(face, c, own, 2048, em);
            match self.printed_width() {
                // Its starting width is the normal one's share, rounded, in the dots of the average widths
                // (157,000 letters in 8 documents: 231 off, 2,617 by the percentage itself).
                Some([scaled, width]) => {
                    let across = f64::from(scaled) / f64::from(width);
                    let kern = if self.kern { quire_place::old_kern(design - (f64::from(own) * f64::from(self.scale_x)).round(), size) } else { 0 };
                    (f64::from(normal) * across).round() as i32 + kern
                }
                None => normal + if self.kern { quire_place::old_kern(design - f64::from(own), size) } else { 0 },
            }
        };
        Glyph { exact: quire_place::exact(design, size) + more, native: native + step, space: c == ' ' }
    }

    /// The advance in layout of a letter that's `own` 2048ths of an em wide.
    fn laid_out(&self, own: i32) -> f32 {
        scaled_advance(self, self.size, own as f32 / 2048.0 * self.size + self.letter_spacing) * self.scale_x
    }

    /// A note mark or reference run's printed advances in dots, letter by letter: the native
    /// widths at the effective script size, without the line's correction window and without
    /// kerning between its letters (measured in Word: Arial 14 pt's mark "11" takes 42 dots
    /// a digit, as "12" to "22" do, not the kerned 36).
    pub(crate) fn native_advances(&self, text: &str) -> Option<Vec<i32>> {
        if !self.prints(text) {
            return None;
        }
        let mut advances = Vec::new();
        for (i, ch) in text.char_indices() {
            let r = i..i + ch.len_utf8();
            let own = self.own_width(text, r.clone());
            let adv = self.laid_out(own.unwrap_or(1024));
            advances.push(self.glyph(ch, adv, own).native);
        }
        Some(advances)
    }

    /// Word right-aligns margin line numbers by their starting advances, before the
    /// correction to exact widths. Calibri 11 takes 47 dots per digit, even for "10".
    pub(crate) fn line_number_width(&self, text: &str) -> Option<i32> {
        if !self.printable() {
            return None;
        }
        let mut width = 0;
        for (i, c) in text.char_indices() {
            let own = self.own_width(text, i..i + c.len_utf8())?;
            width += self.glyph(c, self.laid_out(own), Some(own)).native;
        }
        Some(width)
    }

    /// Whether its underline is drawn at the measured place: a plain one of letters on the line.
    pub fn bar_lined(&self) -> bool {
        matches!(self.underline, Underline::Single | Underline::Double | Underline::Words) && self.shift == 0.0
    }

    /// The letters of `text`, shaped as `runs`, and the bytes they start at.
    pub(crate) fn letters_of(&self, text: &str, runs: &[GlyphRunOut]) -> Option<Vec<(usize, Glyph)>> {
        let [run] = runs else { return None };
        let plain = run.skew == 0.0 && run.squeeze == 1.0 && run.glyphs.iter().all(|g| g.2 == 0.0 && g.3 > 0.0);
        if !plain || run.glyphs.len() != text.chars().count() && !self.ligatures || !self.prints(text) {
            return None;
        }
        run.glyphs.iter().map(|g| Some((g.4.start, self.glyph(text[g.4.clone()].chars().next()?, g.3 * self.scale_x, self.own_width(text, g.4.clone()))))).collect()
    }

    /// The printed advances of `text` standing by itself, shaped as `runs`.
    pub fn alone(&self, text: &str, runs: &[GlyphRunOut], advances: Advances) -> Option<Vec<i32>> {
        let glyphs: Vec<Glyph> = self.letters_of(text, runs)?.into_iter().map(|g| g.1).collect();
        Some(match advances {
            Advances::Each(each) if each.len() == glyphs.len() => each.to_vec(),
            Advances::Step(step) => vec![step; glyphs.len()],
            _ => {
                let mut out = Vec::new();
                quire_place::place_after_tab(&glyphs, 0.0, Side::Left, &mut out);
                out
            }
        })
    }

    /// How far its text is raised, in whole dots. Half a dot rounds away from the line: a subscript
    /// lowered by 1.5 pt is 13 dots down (Word's 1,376 Trebuchet MS scripts).
    pub fn rise(&self) -> i32 {
        let up = dots(from_points(self.shift.abs()));
        if self.shift < 0.0 { -up } else { up }
    }

    /// Whether `text` standing by itself is printed by the measured rules.
    pub fn prints(&self, text: &str) -> bool {
        !text.is_empty() && (text.chars().all(|c| measured(c) || symbol(c)) && self.printable()
            || text.chars().all(|c| wide(c) || symbol(c)) && self.prints_wide()
            || text.chars().count() == 1 && self.in_symbol_font() && self.plain())
    }

    /// Its entry in a PDF font's widths for `c`, if Word's font has a known width for it.
    pub fn pdf_width(&self, c: char) -> Option<u16> {
        let own = self.own_width(c.encode_utf8(&mut [0; 4]), 0..c.len_utf8())?;
        u16::try_from(quire_place::pdf::width(self.font_name(), self.bold, self.italic, c, own, 2048)).ok()
    }

    /// The place above the baseline and thickness of its font's underline, and of the line that strikes
    /// text out, in 2048ths of an em, if they're known.
    fn rules(&self) -> Option<[f64; 4]> {
        crate::word_fonts::face(self.metrics?, self.bold, self.italic).map(|f| f.rules.map(f64::from))
    }

    /// Its strikethrough's bars from the baseline of the letters.
    pub fn strike_bars(&self) -> Option<Vec<marks::Bar>> {
        let [_, _, at, thick] = self.rules()?;
        Some(if self.dstrike { marks::double_strikethrough(at, thick, self.em()).to_vec() } else { vec![marks::strikethrough(at, thick, self.em())] })
    }

    /// Its part of an underline, `width` dots of it. `font` is the one drawn.
    pub fn underlined(&self, font: Option<&GlyphFont>, width: i32) -> Option<marks::Underlined> {
        let [at, thickness, ..] = self.rules()?;
        let em = self.em();
        let own = font.filter(|_| self.family.eq_ignore_ascii_case(self.font_name())).and_then(|f| {
            use skrifa::raw::{TableProvider, types::Tag};
            let file = skrifa::FontRef::from_index(f.data.data.data(), f.data.index).ok()?;
            let (upem, os2) = (f64::from(file.head().ok()?.units_per_em()), file.os2().ok()?);
            let table = file.table_data(Tag::new(b"VDMX"));
            Some(marks::windows_descent(table.as_ref().map(|t| t.as_bytes()), f64::from(os2.us_win_descent()) * 2048.0 / upem, em))
        });
        let descent = own.or_else(|| Some(marks::windows_descent(None, f64::from(crate::word_fonts::face(self.metrics?, self.bold, self.italic)?.descent), em)))?;
        Some(marks::Underlined { position: -at, thickness, em, descent, width })
    }

    /// GDI vertical metrics `(tmAscent, tmDescent)` in whole dots at the printed em, used by
    /// `w:textAlignment` (`top`, `center`, `bottom`).
    pub(crate) fn gdi_vertical(&self, font: Option<&GlyphFont>, fallback_ascent: f32, fallback_descent: f32) -> (i32, i32) {
        let em = self.em();
        if let Some(f) = font.filter(|_| self.family.eq_ignore_ascii_case(self.font_name()))
            && let Ok(file) = skrifa::FontRef::from_index(f.data.data.data(), f.data.index)
        {
            use skrifa::raw::{TableProvider, types::Tag};
            if let (Ok(head), Ok(os2)) = (file.head(), file.os2()) {
                let upem = f64::from(head.units_per_em());
                let use_typo = os2.fs_selection().bits() & (1 << 7) != 0;
                let (a, d) = if use_typo {
                    (f64::from(os2.s_typo_ascender()), f64::from(-os2.s_typo_descender()))
                } else {
                    (f64::from(os2.us_win_ascent()), f64::from(os2.us_win_descent()))
                };
                let table = file.table_data(Tag::new(b"VDMX"));
                return marks::windows_vertical_metrics(table.as_ref().map(|t| t.as_bytes()), use_typo, a * 2048.0 / upem, d * 2048.0 / upem, em);
            }
        }
        if let Some(face) = self.metrics.and_then(|m| crate::word_fonts::face(m, self.bold, self.italic)) {
            let bare_a = f64::from(face.ascent.saturating_sub(face.leading));
            let (a, d) = marks::windows_vertical_metrics(None, false, bare_a, f64::from(face.descent), em);
            let (up, down) = crate::script_hints::deltas(self.font_name(), self.bold, self.italic, (self.size * 2.0).round() as usize);
            return (a + up, d + down);
        }
        let scale = if self.size > 0.0 { 2048.0 / f64::from(self.size) } else { 0.0 };
        marks::windows_vertical_metrics(None, false, f64::from(fallback_ascent) * scale, f64::from(fallback_descent) * scale, em)
    }
}

/// A glyph on a line, `x` dots from the text's left edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrintedGlyph {
    /// The first of its clusters, or the number of clusters for the hyphen at a line's end.
    pub cluster: u32,
    pub id: u16,
    /// Index into `Shaped::fonts`.
    pub font: u8,
    pub x: i32,
    pub advance: i32,
}

/// A printed line.
#[derive(Clone, Debug, Default)]
pub struct PrintedLine {
    pub first: usize,
    /// Where each cluster starts and ends, in dots from the text's left edge, also of what isn't text
    /// or not printed by the measured rules.
    pub edges: Vec<[i32; 2]>,
    /// Whether each cluster is printed by them. The others are drawn as laid out.
    pub placed: Vec<bool>,
    pub glyphs: Vec<PrintedGlyph>,
    /// Its words of fields, and its note marks.
    pub fields: Vec<PrintedField>,
}

/// Text of a field, placed as letters of its line, or a note mark.
#[derive(Clone, Debug)]
pub struct PrintedField {
    pub object: u16,
    /// In dots from the text's left edge.
    pub x: i32,
    /// Its glyphs' advances. Note marks have none.
    pub advances: Vec<i32>,
}

/// How wide the letters of text by itself are printed.
#[derive(Clone, Copy)]
pub enum Advances<'a> {
    Own,
    /// All this many dots.
    Step(i32),
    /// Those its line gave them.
    Each(&'a [i32]),
}

impl PrintedLine {
    pub fn is_placed(&self, clusters: Range<usize>) -> bool {
        !clusters.is_empty() && self.placed.get(clusters.start - self.first..clusters.end - self.first).is_some_and(|p| p.iter().all(|&p| p))
    }
}

/// A paragraph's lines as printed, for those asked for.
pub(crate) type PrintedLines = OnceLock<Box<[OnceLock<PrintedLine>]>>;

/// A bar under, through or behind letters: its left, right, top and bottom on the page, in dots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub edges: [i32; 4],
    pub color: Rgb,
}

/// A collapsed cell's shading in Word. Keep the unrounded distances until the
/// row has been placed, just as for its borders.
#[derive(Clone, Debug)]
pub struct CellShade {
    pub(crate) offset: f32,
    pub(crate) borders: [f32; 4],
    pub(crate) margins: [f32; 4],
    pub(crate) row_top: f32,
    pub(crate) row_bottom: f32,
    pub(crate) next_top: f32,
    pub(crate) lines: Vec<(f32, f32)>,
    /// Before Word 2013 (compatibility modes 11 and 14).
    pub(crate) old: bool,
}

fn dot(pt: f32) -> i32 {
    dots(from_points(pt))
}

fn ink(pt: f32) -> i32 {
    if pt > 0.0 { ((twips(pt).round() as i32 * 5) / 12).max(1) } else { 0 }
}

fn grid(x: f32) -> i32 {
    (twips(x) * 5.0 / 12.0 + 0.5).floor() as i32
}

impl CellShade {
    pub fn bars(&self, x: f32, y: f32, w: f32, h: f32, color: Rgb, mut draw: impl FnMut(Bar)) {
        let [left, top, right, bottom] = self.borders;
        let [ml, mt, mr, mb] = self.margins;
        let layout = |width| quire_place::snap_points(units::twips_to_pt(twips(width) as i32));
        let half = |width| quire_place::snap_points(units::twips_to_pt(twips(width) as i32 / 2));
        let origin = dot(x - self.offset);
        // Before Word 2013 the box's left edge rounds in twips, a half dot up:
        // at a 1417-twip margin it falls on exactly 547.5 dots, which Word
        // prints at 548 (65.784 pt in tdf123757, 137.78 for tdf138093's second
        // cell), where rounding the f32 points gave 547. Mode 15 rounds that
        // half dot down (tdf109184).
        let l = if self.old { grid(x + half(left)) } else { dot(x + half(left)) };
        let r = dot(x + (w - half(right)));
        let content_top = dot(y + self.row_top);
        let content_bottom = dot(y + h - self.row_bottom - bottom);
        let mut bar = |l, r, t, b| {
            if l < r && t < b {
                draw(Bar { edges: [l, r, t, b], color });
            }
        };
        // Word paints the cell box, then paints behind each line again. The
        // second pass matters at antialiased edges (g-3 and p10302).
        bar(l, r, content_top - dot(mt), content_bottom + dot(mb));
        let (text_l, text_r) = (dot(x + ml), dot(x + (w - mr)));
        for &(t, b) in &self.lines {
            bar(text_l, text_r, dot(y + t), dot(y + b).min(content_bottom));
        }
        let gap_start = dot(y) + ink(layout(top));
        let top_end = if mt > 0.0 { content_top } else { dot(y) + dot(layout(top)) };
        bar(origin + grid(self.offset) + ink(layout(left)) / 2,
            origin + grid(self.offset + w) - (ink(layout(right)) + 1) / 2, gap_start, top_end);
        let band_end = dot(y + h) - (dot(self.row_bottom + bottom + self.next_top) - dot(self.row_bottom));
        bar(dot(x), dot(x + w), band_end - dot(self.row_bottom), band_end);
    }
}

/// A table rule keeps its neighbours' widths until the row is on the page.
/// Word rounds the grid positions, then joins the ink in whole printer dots.
#[derive(Clone, Copy, Debug)]
pub struct RuleGrid {
    pub offset: f32,
    pub float: Option<RuleFloat>,
    /// A floating table with no measured float rule (centred or right-aligned,
    /// for example): its column boundaries round where they fall on the page.
    /// Nested and column-anchored floating tables instead round from their
    /// anchor like ordinary tables (measured in Word, stepping the outer
    /// column and tblpX by one twip).
    pub absolute: bool,
    /// A table inside a cell: its anchor (the cell's content edge)
    /// rounds to the nearest dot, to the even dot from halfway
    /// (`lrnested15n11`, `1d566de30c17`).
    pub nested: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum RuleFloat {
    Page { inset: f32 },
    Margin { inset: f32, relative: f32 },
}

impl RuleGrid {
    fn column(self, x: f32, delta: f32) -> i32 {
        if self.absolute {
            return dot(x + delta);
        }
        let origin = x - self.offset;
        let (anchor, inset) = match self.float {
            // Explicit page positions round to the nearest dot, the lower one
            // from halfway (strip-grid).
            Some(RuleFloat::Page { inset }) => (((twips(origin) * 5.0 / 12.0) - 0.5).ceil() as i32, inset),
            // Margin and adjusted tblpX round to subpoints separately before
            // their sum goes to dots (strip-grid, margin-strips, margin-confirm).
            Some(RuleFloat::Margin { inset, relative }) => {
                let fine = |pt| snap(twips(pt) / quire_place::TWIPS);
                (dots(fine(origin - relative) + fine(relative)), inset)
            }
            None if self.nested => ((twips(origin) * 5.0 / 12.0).round_ties_even() as i32, 0.0),
            None => (dot(origin), 0.0),
        };
        anchor + grid(self.offset + delta + inset)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum CutJoin {
    None,
    Inside,
    Outside(Rgb),
}

impl CutJoin {
    fn colors(self, across: Rgb) -> impl Iterator<Item = Rgb> {
        match self {
            Self::None => [None, None],
            Self::Inside => [Some(across), None],
            Self::Outside(side) => [Some(side), Some(across)],
        }.into_iter().flatten()
    }
}

/// The junction square at a horizontal bar's left end, where it meets the
/// piece before it. Where a vertical stroke touches the strip from above
/// or below, the square stands where that stroke stands, centred on the
/// boundary, and the bars end and start at its edges; the stroke's own
/// join usually paints it. Where no vertical touches, Word paints the
/// square as its own piece starting at the boundary, and the bar after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Junction {
    None,
    AtBoundary,
    Centred,
    /// The centred square, and the piece's own square after it: a cell's
    /// own top border begins with a square of its own where a vertical
    /// meets it, after the junction square.
    CentredAndExtra,
    /// At the table's left edge: the corner square (the vertical's join
    /// paints it too), then the piece's own square, then the bar.
    LeftEdgeExtra,
    /// A vertical wider than the bar: the junction region is painted as
    /// a square of the bar's thickness and the rest, then the piece's
    /// own square, then the bar.
    Tiled,
}

#[derive(Clone, Copy, Debug)]
pub enum Rule {
    Plain(BorderStyle),
    Across { columns: RuleGrid, left: f32, right: f32, bottom: bool, open_left: bool, junction_left: Junction, top_corners: [bool; 2], cut_joins: [CutJoin; 2] },
    /// A vertical stroke's piece in the horizontal strip above its row.
    /// `h` is the strip's height (the thickest bar in it, or the stroke's
    /// own width where there is no bar); `junction` is the height of the
    /// bar meeting it, whose square is painted again where that bar ends
    /// or starts at the boundary (`duplicate`), or split from the rest of
    /// the strip at the table's top and where the stroke is wider than
    /// the bar (`split`). Elsewhere the stroke runs through the strip as
    /// one piece.
    Join { columns: RuleGrid, duplicate: bool, junction: f32, split: bool, tiled: bool },
    /// The end of a side stroke where it meets the bar closing a page: the
    /// bar's top is `dot(y + h) - ink(h)`, a dot below where the side stroke
    /// itself ends whenever the row's bottom falls in the third of a dot
    /// below a half, and Word runs the side stroke down to the bar (the
    /// closing junctions of `Cool16066`, `tdf58944`, `815fbb9a3680`,
    /// `4bd3aed0e4a7` and `8a928112d82e`, 16 side strokes, all single).
    Meet { columns: RuleGrid },
    Down { columns: RuleGrid, top: f32, bottom: f32, corner: bool, junction: f32 },
    Bands { offset: f32, stroke: i32, count: i32, horizontal: bool },
}

impl Rule {
    /// Word's `re` rectangles, including the extra pass at the four outside
    /// corners. Measured with single borders of sizes 2–96, on a 600 dpi grid.
    pub fn bars(self, x: f32, y: f32, w: f32, h: f32, color: Rgb, mut draw: impl FnMut(Bar)) {
        // Like text indents, grid offsets round separately from the column
        // margin (1417 + 5 twips prints at 590 + 2, not 593).
        let mut bar = |l, r, t, b, color| {
            if l < r && t < b {
                draw(Bar { edges: [l, r, t, b], color });
            }
        };
        match self {
            Self::Plain(_) => unreachable!(),
            Self::Across { columns, left, right, bottom, open_left, junction_left, top_corners, cut_joins } => {
                let t = if bottom { dot(y + h) - ink(h) } else { dot(y) };
                let b = t + ink(h);
                let (l, r) = (columns.column(x, 0.0), columns.column(x, w));
                let (left, right) = (ink(left), ink(right));
                // A bottom or closing bar can begin six dots before the boundary,
                // whatever its thickness (see `open_side` in `table.rs`).
                let inner_left = l + left / 2 - if open_left { 6 } else { 0 };
                let outer_left = inner_left - left;
                let inner_right = r - (right + 1) / 2;
                // At a page cut, equal single strokes use the same junction
                // as a table edge: horizontal across the inside seam, and
                // side then horizontal in each outside corner.
                for c in cut_joins[0].colors(color) {
                    bar(outer_left, inner_left, t, b, c);
                }
                // At an outside top corner of unequal single strokes, Word
                // uses the horizontal ink. When a layout dot remains unpainted,
                // it emits the left piece separately (ordinary-joins-024).
                let start = if junction_left == Junction::Tiled {
                    bar(outer_left, outer_left + ink(h), t, b, color);
                    bar(outer_left + ink(h), inner_left, t, b, color);
                    bar(inner_left, inner_left + ink(h), t, b, color);
                    inner_left + ink(h)
                } else if junction_left == Junction::LeftEdgeExtra {
                    // The vertical's join paints this square too.
                    bar(l - ink(h) / 2, l + (ink(h) + 1) / 2, t, b, color);
                    bar(l + (ink(h) + 1) / 2, l + (ink(h) + 1) / 2 + ink(h), t, b, color);
                    l + (ink(h) + 1) / 2 + ink(h)
                } else if junction_left == Junction::AtBoundary {
                    bar(inner_left, inner_left + ink(h), t, b, color);
                    inner_left + ink(h)
                } else if junction_left == Junction::Centred {
                    // The square the vertical stroke's join would paint,
                    // where that join is not painted (unequal strokes).
                    bar(inner_left - left, inner_left, t, b, color);
                    inner_left
                } else if junction_left == Junction::CentredAndExtra {
                    bar(inner_left - left, inner_left, t, b, color);
                    bar(inner_left, inner_left + ink(h), t, b, color);
                    inner_left + ink(h)
                } else if top_corners[0] && dot(h) == ink(h) {
                    outer_left
                } else {
                    if top_corners[0] {
                        bar(outer_left, inner_left, t, b, color);
                    }
                    inner_left
                };
                bar(start, inner_right, t, b, color);
                if top_corners[1] {
                    bar(inner_right, inner_right + right, t, b, color);
                }
                for c in cut_joins[1].colors(color) {
                    bar(inner_right, inner_right + right, t, b, c);
                }
            }
            Self::Join { columns, duplicate, junction, split, tiled } => {
                let l = columns.column(x + w / 2.0, 0.0) - (ink(w) + 1) / 2;
                let t = dot(y);
                let square = if junction > 0.0 { ink(junction) } else { ink(h) };
                if tiled {
                    // The bar piece paints the junction region itself.
                    bar(l, l + ink(w), t + square, t + dot(h), color);
                } else if duplicate {
                    bar(l, l + ink(w), t, t + dot(h), color);
                    bar(l, l + ink(w), t, t + square, color);
                } else if split {
                    bar(l, l + ink(w), t, t + square, color);
                    bar(l, l + ink(w), t + square, t + dot(h), color);
                } else {
                    bar(l, l + ink(w), t, t + dot(h), color);
                }
            }
            Self::Meet { columns } => {
                let l = columns.column(x + w / 2.0, 0.0) - (ink(w) + 1) / 2;
                bar(l, l + ink(w), dot(y), dot(y + h) - ink(h), color);
            }
            Self::Down { columns, top, bottom, corner, junction } => {
                let l = columns.column(x + w / 2.0, 0.0) - (ink(w) + 1) / 2;
                let r = l + ink(w);
                let (t, b) = (dot(y), dot(y + h));
                let start = t + dot(top);
                // `bottom` is the closing strip's height, `junction` the
                // bar meeting the stroke there: the stroke's last piece
                // fills the strip, with the bar's square painted again
                // where the bar ends at the boundary (`corner`).
                let square = if junction > 0.0 { ink(junction) } else { ink(bottom) };
                if bottom > 0.0 && junction > 0.0 && junction < bottom - 0.01 {
                    // A thinner bar than the closing strip stands at
                    // the strip's top, as tall as the thickest bar's
                    // ink: the stroke ends with the bar's square there
                    // and does not run below it (probe `tj-c3`).
                    let strip_top = b - ink(bottom);
                    bar(l, r, start, strip_top, color);
                    bar(l, r, strip_top, strip_top + square, color);
                    if corner {
                        bar(l, r, strip_top, strip_top + square, color);
                    }
                } else {
                    bar(l, r, start, b - square, color);
                    bar(l, r, b - square, b, color);
                    if corner {
                        bar(l, r, b - square, b, color);
                    }
                }
            }
            Self::Bands { offset, stroke, count, horizontal } => {
                // Isolated double and triple edges (Word `stripes`): one
                // stroke's width between stripes, then right-to-left for a
                // vertical edge. The vertical grid marks the whole band's centre.
                if horizontal {
                    let origin = dot(x - offset);
                    let (l, r) = (origin + grid(offset), origin + grid(offset + w));
                    for i in 0..count {
                        let t = dot(y) + 2 * stroke * i;
                        bar(l, r, t, t + stroke, color);
                    }
                } else {
                    let centre = dot(x + w / 2.0 - offset) + grid(offset);
                    let left = centre - ((2 * count - 1) * stroke + 1) / 2;
                    for i in (0..count).rev() {
                        let l = left + 2 * stroke * i;
                        bar(l, l + stroke, dot(y), dot(y + h), color);
                    }
                }
            }
        }
    }
}

/// The runs of clusters from `from` to `end` that have the same `look`, for those that have one.
fn alike<T: PartialEq>(from: usize, end: usize, look: impl Fn(usize) -> Option<T>) -> Vec<(Range<usize>, T)> {
    let mut out: Vec<(Range<usize>, T)> = Vec::new();
    for k in from..end {
        let Some(l) = look(k) else { continue };
        match out.last_mut() {
            Some((r, o)) if r.end == k && *o == l => r.end = k + 1,
            _ => out.push((k..k + 1, l)),
        }
    }
    out
}

/// The same `x` in points.
pub fn dots_to_points(x: i32) -> f32 {
    (f64::from(x) * quire_place::DOT) as f32
}

impl ParaLayout {
    /// The part of line `li` between objects where `x` is, if there are any.
    fn lane(&self, li: usize, x: f32) -> Option<(f32, f32)> {
        self.lines[li].beside.iter().copied().find(|s| x < s.1)
    }

    /// `x` points from the column's edge in dots. Where text starts at an object's edge, that is
    /// rounded on the page (measured in Word).
    fn dots_at(&self, li: usize, x: f32) -> i32 {
        self.lane(li, x).filter(|s| s.0.is_finite()).map_or_else(|| dots(from_points(x)), |_| self.dots_on_page(from_points(x)))
    }

    fn dots_on_page(&self, x: f64) -> i32 {
        let column = from_points(self.column);
        dots(column + x) - dots(column)
    }

    /// The two indents round to 1/4096 pt independently, then to dots together.
    fn indent(&self, li: usize) -> f64 {
        snap(from_points(if self.geom.bidi { self.geom.right } else { self.geom.left })) + if li == self.lead { snap(from_points(self.geom.first)) } else { 0.0 }
    }

    fn marker_start(&self, x: f32) -> f64 {
        self.indent(self.lead) + from_points(x - self.geom.left - self.geom.first)
    }

    /// Line `li` as printed. It's kept: the screen asks again and again.
    pub fn printed(&self, li: usize) -> &PrintedLine {
        let lines = self.printed.get_or_init(|| self.lines.iter().map(|_| OnceLock::new()).collect());
        lines[li].get_or_init(|| Printer::new(self).line(li))
    }

    /// The clusters of a fragment.
    pub fn clusters_of(&self, f: &Frag) -> Range<usize> {
        let at = |byte: u32| self.shaped.clusters.partition_point(|c| c.start < byte);
        at(f.bytes.start)..at(f.bytes.end.max(f.bytes.start + 1))
    }

    /// The cluster after the last on line `li` that isn't a space or break ending it.
    fn visible_end(&self, li: usize) -> usize {
        let r = &self.lines[li].clusters;
        r.clone().rev().find(|&k| matches!(self.shaped.clusters[k as usize].kind, Kind::Text | Kind::Tab | Kind::Object(_))).map_or(r.start, |k| k + 1) as usize
    }
}

impl TabLeaderPlace {
    /// A leader as Word prints it (measured in Word, `leaders1.docx`): from the printed
    /// cursor — where the text before the tab ends, in whole dots — a space filling to the
    /// first leader character on its grid from the page's left edge, the characters at their
    /// pitch, and a space filling from the last one's end to where the next text starts.
    /// Either space is left out when there's no room for it. Returns the cursor's place in
    /// dots from the page's left edge, the text, each character's advance in dots, and where
    /// Word's PDF operations start (the spaces by themselves, the leader 32 at a time).
    pub fn printed(&self, edge: i32, line: &PrintedLine) -> Option<(i32, String, Vec<i32>, Vec<usize>)> {
        let (_, _, pitch) = self.gap?;
        let i = (self.cluster as usize).checked_sub(line.first)?;
        let tab = *line.edges.get(i)?;
        let cursor = edge + if i > 0 && line.placed[i - 1] { line.edges[i - 1][1] } else { tab[0] };
        let next = edge + if line.placed.get(i + 1) == Some(&true) { line.edges[i + 1][0] } else { tab[1] };
        let first = cursor.div_euclid(pitch) + i32::from(cursor.rem_euclid(pitch) != 0);
        let count = (next.div_euclid(pitch) - first).clamp(0, 400);
        if count == 0 {
            return None;
        }
        let (first, last_end) = (first * pitch, (first + count) * pitch);
        let ch = self.text.chars().next()?;
        let mut text = String::new();
        let mut advances = Vec::new();
        let mut starts = vec![0];
        if first > cursor {
            text.push(' ');
            advances.push(first - cursor);
            starts.push(1);
        }
        let dots_at = text.chars().count();
        text.extend(std::iter::repeat_n(ch, count as usize));
        advances.extend(std::iter::repeat_n(pitch, count as usize));
        starts.extend((32..count as usize).step_by(32).map(|n| dots_at + n));
        if next > last_end && i + 1 < line.edges.len() {
            starts.push(text.chars().count());
            text.push(' ');
            advances.push(next - last_end);
        }
        Some((cursor, text, advances, starts))
    }
}

/// Lines and highlights of what's printed on whole dots.
impl ParaPlace {
    /// The label, like the text beside it, is printed relative to the rounded column edge.
    pub fn marker_x(&self, x: f32, turned: bool) -> f32 {
        if turned || self.layout.geom.bidi {
            return self.printed_x(x, turned);
        }
        let (pl, start) = (&self.layout, self.layout.marker_start(x));
        let beside = pl.lane(pl.lead, x).is_some_and(|s| s.0.is_finite());
        dots_to_points(self.edge() + if beside { pl.dots_on_page(start) } else { dots(start) })
    }

    /// Where text at `x` is printed that has no places of its own. Word rounds the column's edge and
    /// the way from there one by one: 1417 and 3 twips are 591 dots, 1420 would be 592.
    pub fn printed_x(&self, x: f32, turned: bool) -> f32 {
        let pl = &self.layout;
        match turned {
            true => self.x + x,
            _ if pl.geom.bidi => dots_to_points(self.edge() + dots(from_points(pl.width)) - dots(from_points(pl.width - x))),
            _ => dots_to_points(self.edge() + dots(from_points(x))),
        }
    }

    /// The text's left edge, in dots. Right-to-left paragraphs are counted from the right one. Word mirrors
    /// the page for them, and a dot with it: they all start one dot right of the edge (measured in 10 documents).
    pub fn edge(&self) -> i32 {
        let pl = &self.layout;
        if pl.geom.bidi { dots(from_points(self.x) + from_points(pl.width)) - dots(from_points(pl.width)) + 1 } else { dots(from_points(self.x)) }
    }

    /// The advances its line gave the letters of a field's words.
    pub fn field_advances(line: Option<&PrintedLine>, o: &ObjPlace) -> Vec<i32> {
        let Some(line) = line else { return Vec::new() };
        let first = line.fields.iter().position(|f| f.object == o.index).unwrap_or(line.fields.len());
        line.fields[first..].iter().take(o.field_words.as_ref().map_or(1, |w| w.parts)).flat_map(|f| f.advances.iter().copied()).collect()
    }

    /// A text object's printed origin, or its layout origin if it was not placed.
    pub fn text_object_x(&self, line: Option<&PrintedLine>, object: u16, x: f32) -> f32 {
        let Some(line) = line else { return self.x + x };
        line.fields.iter().find(|f| f.object == object).map_or_else(|| self.printed_x(x, false), |f| dots_to_points(self.edge() + f.x))
    }

    /// Where cluster `k` of line `li` starts and ends on the page, in points: where it's printed, or was
    /// laid out if that isn't known or it's `turned`. What's between letters reaches to them.
    pub fn span(&self, li: usize, k: usize, turned: bool) -> [f32; 2] {
        let pl = &self.layout;
        let own = [self.x + pl.xs[k], self.x + pl.xs[k] + pl.advs[k]];
        if turned {
            return own;
        }
        let line = pl.printed(li);
        let i = k - line.first;
        let edge = |x: i32| dots_to_points(self.edge() + x);
        if line.placed[i] {
            return line.edges[i].map(edge);
        }
        let meets = |a: usize| (pl.xs[a] + pl.advs[a] - pl.xs[a + 1]).abs() < 0.0002;
        let start = if i > 0 && line.placed[i - 1] && meets(k - 1) { edge(line.edges[i - 1][1]) } else { own[0] };
        let end = if line.placed.get(i + 1) == Some(&true) && meets(k) { edge(line.edges[i + 1][0]) } else { own[1] };
        [start, if pl.advs[k] == 0.0 { start } else { end }]
    }

    /// Which clusters of line `li` have their lines and highlights at the measured places: letters
    /// that do, and the tabs between those whose lines go on under them.
    pub fn marked(&self, li: usize, line: &PrintedLine) -> Vec<bool> {
        let (pl, sh) = (&self.layout, &self.layout.shaped);
        let mut marked = vec![false; line.placed.len()];
        for f in pl.frags.iter().filter(|f| f.line as usize == li && (f.rise == 0.0 || pl.geom.text_alignment.is_some())) {
            let st = &sh.styles[f.style as usize];
            if st.highlight.is_none() && st.underline == Underline::None && !st.strike && !st.dstrike {
                continue;
            }
            let own = pl.clusters_of(f);
            if (line.is_placed(own.clone()) || f.bytes.is_empty() && (st.bar_lined() || st.strike || st.dstrike || st.highlight.is_some()) && st.printable()) && st.strike_bars().is_some() {
                own.for_each(|k| marked[k - line.first] = true);
            }
        }
        marked
    }

    fn bar(&self, line: &PrintedLine, r: &Range<usize>, top: i32, bottom: i32, color: Rgb) -> Bar {
        let edge = self.edge();
        Bar { edges: [edge + line.edges[r.start - line.first][0], edge + line.edges[r.end - 1 - line.first][1], top, bottom], color }
    }

    /// Highlights of the `marked` letters, which go behind the text.
    pub fn highlights(&self, li: usize, line: &PrintedLine, marked: &[bool]) -> Vec<Bar> {
        let sh = &self.layout.shaped;
        let look = |k: usize| {
            let st = &sh.styles[sh.clusters[k].style as usize];
            st.highlight.filter(|_| marked[k - line.first] && !st.shaded)
        };
        let (top, bottom) = self.highlight(li);
        alike(line.first, self.layout.visible_end(li), look).into_iter().map(|(r, c)| self.bar(line, &r, top, bottom, c)).collect()
    }

    /// Solid character shading without a character border uses the printed text span.
    pub fn printed_shading(&self, line: &PrintedLine, frag: &Frag) -> Option<(Range<usize>, Rgb)> {
        let style = &self.layout.shaped.styles[frag.style as usize];
        let color = style.highlight?;
        if !style.shaded || style.shade_pattern.is_some() || style.border_room() != 0.0 {
            return None;
        }
        let clusters = self.layout.clusters_of(frag);
        // A tab's empty fragment: its shading is the tab advance, joining the text before it.
        (line.is_placed(clusters.clone()) || frag.bytes.is_empty()).then_some((clusters, color))
    }

    /// Word gives solid character shading the same span and line height as a highlight,
    /// also across run changes and raised letters (paired Word exports, modes 11 and 15).
    pub fn shadings(&self, li: usize, line: &PrintedLine) -> Vec<Bar> {
        if !self.layout.shaped.styles.iter().any(|style| style.shaded) {
            return Vec::new();
        }
        let mut bars: Vec<Bar> = Vec::new();
        let mut last_end = usize::MAX;
        let visible = self.layout.visible_end(li);
        let (top, bottom) = self.highlight(li);
        for frag in self.layout.frags.iter().filter(|f| f.line as usize == li) {
            let Some((mut clusters, color)) = self.printed_shading(line, frag) else { continue };
            clusters.end = clusters.end.min(visible);
            if clusters.is_empty() {
                continue;
            }
            let bar = self.bar(line, &clusters, top, bottom, color);
            // Contiguous clusters are one fill in Word, even across a tab, whose printed
            // edges need not meet the text's to the dot.
            if let Some(last) = bars.last_mut().filter(|last| last.color == color && (last.edges[1] == bar.edges[0] || clusters.start == last_end)) {
                last.edges[1] = bar.edges[1];
            } else {
                bars.push(bar);
            }
            last_end = clusters.end;
        }
        bars
    }

    /// Their underlines and strikethrough, which go over it.
    pub fn rules(&self, li: usize, line: &PrintedLine, marked: &[bool]) -> Vec<Bar> {
        let (pl, sh) = (&self.layout, &self.layout.shaped);
        let baseline = dots(from_points(self.baseline(li)));
        let rise_of = |k: usize| -> i32 {
            if pl.geom.text_alignment.is_none() {
                return 0;
            }
            let b = sh.clusters[k].start;
            pl.frags
                .iter()
                .find(|f| f.line as usize == li && f.bytes.start <= b && b < f.bytes.end)
                .map_or(0, |f| dots(from_points(f.rise)))
        };
        let style = |k: usize| &sh.styles[sh.clusters[k].style as usize];
        let (shown, all) = (pl.visible_end(li), pl.lines[li].clusters.end as usize);
        let mut out = Vec::new();
        let lined = |k: usize| {
            let st = style(k);
            let words = st.underline == Underline::Words && sh.clusters[k].kind == Kind::Space;
            ((k >= shown && line.placed[k - line.first] || marked[k - line.first]) && st.bar_lined() && !words)
                .then(|| (st.underline == Underline::Double, st.underline_color.unwrap_or(st.color), rise_of(k)))
        };
        for (r, (double, c, rise)) in alike(line.first, if pl.geom.ul_trail_space { all } else { shown }, lined) {
            // Trailing spaces count in the average.
            let mut end = r.end;
            while end < all && lined(end) == Some((double, c, rise)) {
                end += 1;
            }
            let runs: Vec<_> = alike(r.start, end, |k| Some(sh.clusters[k].style))
                .into_iter()
                .filter_map(|(r, style)| {
                    let width = line.edges[r.end - 1 - line.first][1] - line.edges[r.start - line.first][0];
                    let font = line.glyphs.iter().find(|g| r.contains(&(g.cluster as usize))).map(|g| &sh.fonts[g.font as usize]);
                    sh.styles[style as usize].underlined(font, width)
                })
                .collect();
            let bars = if double { marks::double_underline(&runs).to_vec() } else { vec![marks::underline(&runs)] };
            out.extend(bars.iter().map(|b| self.bar(line, &r, baseline - rise + b.top, baseline - rise + b.top + b.height, c)));
        }
        let struck = |k: usize| {
            let st = style(k);
            let bars = (marked[k - line.first] && (st.strike || st.dstrike)).then(|| st.strike_bars())??;
            Some((bars, st.rise() + rise_of(k), st.color))
        };
        for (r, (bars, shift, c)) in alike(line.first, shown, struck) {
            out.extend(bars.iter().map(|b| self.bar(line, &r, baseline - shift + b.top, baseline - shift + b.top + b.height, c)));
        }
        out
    }
}

/// Prints the lines of a paragraph.
pub struct Printer<'a> {
    layout: &'a ParaLayout,
    printable: Vec<bool>,
    /// Whether it's in a symbol font, whose signs are printed as letters are.
    symbols: Vec<bool>,
    /// The widths by themselves of letters met before, in each style.
    own: FxHashMap<(u16, char), Option<i32>>,
}

/// Letters that go one after another from one place.
#[derive(Default)]
struct Piece {
    /// Of each glyph. Those of a field's word have the same.
    clusters: Vec<usize>,
    glyphs: Vec<Glyph>,
    /// A note mark or reference, with its native printed width and letter advances in dots.
    note: Option<(u16, i32, Vec<i32>)>,
}

impl<'a> Printer<'a> {
    pub fn new(layout: &'a ParaLayout) -> Self {
        Printer { layout, printable: layout.shaped.styles.iter().map(DrawStyle::printable).collect(), symbols: layout.shaped.styles.iter().map(|st| st.in_symbol_font() && st.plain()).collect(), own: FxHashMap::default() }
    }

    /// The glyph for `c` in one of the paragraph's fonts.
    fn whole_glyph(&self, font: u8, c: char) -> Option<u16> {
        use skrifa::MetadataProvider;
        let font = &self.layout.shaped.fonts[font as usize].data;
        let id = skrifa::FontRef::from_index(font.data.data(), font.index).ok()?.charmap().map(c)?;
        u16::try_from(id.to_u32()).ok().filter(|&id| id != 0)
    }

    pub fn line(&mut self, li: usize) -> PrintedLine {
        let pl = self.layout;
        let (sh, geom, line) = (&pl.shaped, &pl.geom, &pl.lines[li]);
        let cl = &sh.clusters;
        let align = geom.align.mirrored(geom.bidi);
        let range = line.clusters.start as usize..line.clusters.end as usize;
        let at = |x: f32| pl.dots_at(li, x);
        let mut out = PrintedLine {
            first: range.start,
            edges: range.clone().map(|k| [at(pl.xs[k]), at(pl.xs[k] + pl.advs[k])]).collect(),
            placed: vec![false; range.len()],
            glyphs: Vec::new(),
            fields: Vec::new(),
        };
        // Right to left, the line starts at its right edge. Of its text only letters that read from left to
        // right have been measured, where nothing else is on the line.
        let shown = if geom.bidi { pl.visible_end(li) } else { range.end };
        let unmeasured = |c: &crate::shape::Cluster| match c.kind {
            Kind::Object(_) => geom.bidi && c.adv != 0.0,
            Kind::Tab if geom.bidi => false,
            _ => c.level % 2 != 0 || !geom.bidi && c.level != 0,
        };
        if geom.bidi && !line.beside.is_empty() || cl[range.start..shown].iter().any(unmeasured) {
            return out;
        }
        // Its letters, in pieces between tabs, objects and what isn't printed by the rules.
        let mut found = sh.glyphs.partition_point(|g| g.start < line.bytes.start);
        let mut pieces: Vec<Piece> = Vec::new();
        let mut open = false;
        // Nothing but letters on it, and those after spaces all go on where the ones before end.
        let mut whole = !(li == pl.lead && pl.label.is_some()) && line.beside.is_empty();
        let mut stretched = false;
        let mut end = 0.0;
        let mut pics: Vec<(usize, bool, bool)> = Vec::new();
        let mut pictures_ok = !(li == pl.lead && pl.label.is_some()) && line.beside.is_empty()
            && matches!(align, Align::Left | Align::Center | Align::Right | Align::Justify)
            && geom.fill == 1.0 && !line.hyphen;
        for k in range.start..shown {
            let c = &cl[k];
            let st = &sh.styles[c.style as usize];
            let from = found;
            while sh.glyphs.get(found).is_some_and(|g| g.start < c.end) {
                found += 1;
            }
            let ch = sh.text[c.start as usize..].chars().next().unwrap_or(' ');
            let is_picture = match c.kind {
                Kind::Object(idx) if !st.hidden => match sh.objects.get(idx as usize) {
                    Some(ObjBox::Image { floating, adjust, .. }) => {
                        pics.push((k, !*floating, adjust.vml));
                        true
                    }
                    _ => {
                        pictures_ok = false;
                        false
                    }
                },
                _ => false,
            };
            let nothing = st.hidden || ch == '\u{AD}' || matches!(c.kind, Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak);
            // The rounding goes on across the mark of a comment or an index entry too (measured in Word).
            let mark = matches!(c.kind, Kind::Object(_)) && !is_picture;
            if (nothing || mark) && c.adv == 0.0 && pl.advs[k] == 0.0 {
                if !is_picture {
                    pictures_ok = false;
                }
                continue;
            }
            if let Kind::Object(idx) = c.kind
                && sh.note_refs.contains(&idx)
                && let Some(ObjBox::Text { text, style, .. }) = sh.objects.get(idx as usize)
                && let Some(advances) = sh.styles[*style as usize].native_advances(text)
            {
                let width = advances.iter().sum();
                pieces.push(Piece { clusters: vec![k], glyphs: Vec::new(), note: Some((idx, width, advances)) });
                open = false;
                whole = false;
                pictures_ok = false;
                end = pl.xs[k] + pl.advs[k];
                continue;
            }
            // A field's letters are letters of the line: Word aligns and corrects them with the others,
            // and they equal those of the same text without a field (measured, `twins.py`).
            if let Kind::Object(idx) = c.kind
                && !st.hidden
                && let Some(letters) = sh.field_letters(idx)
            {
                if !open || (pl.xs[k] - end).abs() > 0.0002 {
                    whole &= pieces.is_empty();
                    pieces.push(Piece::default());
                }
                open = true;
                end = pl.xs[k] + pl.advs[k];
                stretched |= (pl.advs[k] - c.adv).abs() > 0.0002;
                if let Some(piece) = pieces.last_mut() {
                    piece.clusters.extend(std::iter::repeat_n(k, letters.len()));
                    piece.glyphs.extend_from_slice(letters);
                }
                pictures_ok = false;
                continue;
            }
            let glyphs = &sh.glyphs[from..found];
            let is_wide = (wide(ch) || symbol(ch)) && st.prints_wide() && geom.char_space == 0.0;
            let own = matches!(c.kind, Kind::Text | Kind::Space)
                && (self.printable[c.style as usize] && (measured(ch) || symbol(ch)) || self.symbols[c.style as usize] || is_wide)
                && c.adv > 0.0
                && match glyphs {
                    [g, rest @ ..] => rest.is_empty() && !g.moved || sh.text[c.start as usize..c.end as usize].chars().count() == 1 && self.whole_glyph(g.font, ch).is_some(),
                    // (The rest of a ligature.)
                    [] => st.ligatures && open && out.glyphs.last().is_some_and(|g| cl[g.cluster as usize].style == c.style),
                };
            if !own {
                if !is_picture {
                    pictures_ok = false;
                }
                open = false;
                whole = false;
                continue;
            }
            // The room between East Asian and other letters goes on the one before it.
            let gap = pl.xs[k] - end;
            if open && gap > 0.0002 && (gap - geom.script_gap(c)).abs() < 0.0002 && let Some(last) = pieces.last_mut().and_then(|p| p.glyphs.last_mut()) {
                let room = from_points(gap);
                last.exact += room;
                last.native += quire_place::stretch(room);
            } else if !open || gap.abs() > 0.0002 {
                whole &= pieces.is_empty();
                pieces.push(Piece::default());
            }
            open = true;
            end = pl.xs[k] + pl.advs[k];
            let Some(piece) = pieces.last_mut() else { continue };
            let Some(&g) = glyphs.first() else {
                // A ligature is one glyph as wide as its letters.
                if let Some(first) = piece.clusters.last().copied() {
                    let from = out.glyphs.last().map_or(first, |g| g.cluster as usize);
                    let width: f32 = cl[from..=k].iter().map(|c| c.adv).sum();
                    if let Some(g) = piece.glyphs.last_mut() {
                        *g = st.glyph(ch, width, None);
                    }
                    out.placed[k - range.start] = true;
                }
                continue;
            };
            let own = if is_wide { ((c.adv - st.size).abs() < 0.0002).then_some(2048) } else {
                *self.own.entry((c.style, ch)).or_insert_with(|| st.own_width(&sh.text, c.start as usize..c.end as usize))
            };
            let mut glyph = st.glyph(ch, c.adv, own);
            glyph.space = c.kind == Kind::Space;
            let more = pl.advs[k] - c.adv;
            if more.abs() > 0.0002 {
                stretched = true;
                whole &= glyph.space;
            }
            piece.clusters.push(k);
            piece.glyphs.push(glyph);
            out.placed[k - range.start] = true;
            // (Word draws a letter with an accent as its one glyph.)
            let id = if glyphs.len() == 1 { g.id } else { self.whole_glyph(g.font, ch).unwrap_or(g.id) };
            out.glyphs.push(PrintedGlyph { cluster: k as u32, id, font: g.font, x: 0, advance: 0 });
        }

        // A hyphen inside a word ends the line as a letter of it.
        let mut hyphen = None;
        if line.hyphen
            && open
            && let Some(last) = out.glyphs.last().copied()
        {
            let k = last.cluster as usize;
            let c = &cl[k];
            let st = &sh.styles[c.style as usize];
            if let (Some(id), Some(own), Some(piece)) = (self.whole_glyph(last.font, '-'), st.own_width("-", 0..1), pieces.last_mut()) {
                let pair = if geom.legacy { 0.0 } else { sh.hyphen_kern(k, range.end) };
                if pair != 0.0 && let Some(glyph) = piece.glyphs.last_mut() {
                    let r = c.start as usize..c.end as usize;
                    let ch = sh.text[r.clone()].chars().next().unwrap_or(' ');
                    *glyph = st.glyph(ch, c.adv + pair, st.own_width(&sh.text, r));
                }
                piece.glyphs.push(st.glyph('-', st.laid_out(own), Some(own)));
                piece.clusters.push(cl.len());
                hyphen = Some(piece.glyphs.len());
                out.glyphs.push(PrintedGlyph { cluster: cl.len() as u32, id, font: last.font, x: 0, advance: 0 });
            }
        }

        // The rule for whole lines stretches all of their spaces, but Word none that start one.
        whole &= !(stretched && (align != Align::Justify || pieces.first().is_some_and(|p| p.glyphs.first().is_some_and(|g| g.space))));
        // (Without word wrapping, spaces ending a line count where it's centred or on the right.)
        whole &= geom.word_wrap || !matches!(align, Align::Center | Align::Right);
        let (indent, far) = (pl.indent(li), from_points(if geom.bidi { geom.left } else { geom.right }));
        let left = if indent < 0.0 { -dots(-indent) } else { dots(indent) };
        let right = dots(snap(from_points(pl.width)) - snap(far));
        let width = from_points(pl.width) - far - indent;
        // Lines with inline pictures place their letters in correction windows that run across
        // the pictures, whose own printed advance is whole dots (measured in Word).
        if pictures_ok && !pics.is_empty()
            && pieces.iter().all(|p| p.clusters.len() == p.glyphs.len())
            && pieces.iter().map(|p| p.glyphs.len()).sum::<usize>() + pics.len() == range.len()
        {
            let mut seq: Vec<(usize, Glyph, bool, bool)> = Vec::new();
            for piece in &pieces {
                for (&k, &g) in piece.clusters.iter().zip(&piece.glyphs) {
                    seq.push((k, g, false, false));
                }
            }
            for &(k, sync, old) in &pics {
                let twips = (f64::from(pl.advs[k]) * 20.0).round() as i64;
                let (mut exact, mut native) = (twips as f64 / 2.4, (twips * 5).div_euclid(12) as i32);
                if old {
                    // (A VML or DOC picture is as wide as it's drawn.)
                    exact = from_points(pl.advs[k]);
                    native = dots(exact);
                }
                // A floating anchor takes no room in the text line; Word's correction window
                // runs straight across it.
                let g = if sync { Glyph { exact, native, space: false } } else { Glyph { exact: 0.0, native: 0, space: true } };
                seq.push((k, g, true, sync));
            }
            seq.sort_by_key(|e| e.0);
            if seq.len() == range.len() && seq.iter().map(|e| e.0).collect::<std::collections::BTreeSet<_>>().len() == range.len() {
                let side = match align {
                    Align::Center => Side::Center,
                    Align::Right => Side::Right,
                    Align::Justify if stretched => Side::Justify,
                    _ => Side::Left,
                };
                let line = Line { width, end: right - left, align: side, last: !stretched, mode15: !geom.legacy };
                let glyphs: Vec<Glyph> = seq.iter().map(|e| e.1).collect();
                let picture: Vec<bool> = seq.iter().map(|e| e.2).collect();
                let sync_at: Vec<bool> = seq.iter().map(|e| e.3).collect();
                let mut printed = Vec::new();
                let shift = quire_place::place_with_pictures(&glyphs, &picture, &sync_at, &line, &mut printed);
                let mut x = left + shift;
                let mut ti = 0;
                for (i, &(k, _, is_picture, sync)) in seq.iter().enumerate() {
                    let adv = printed[i];
                    if sync {
                        out.edges[k - range.start] = [x, x + adv];
                    } else if !is_picture {
                        let g = &mut out.glyphs[ti];
                        (g.x, g.advance) = (x, adv);
                        let rel = k - range.start;
                        out.edges[rel] = [x, x + adv];
                        ti += 1;
                    }
                    x += adv;
                }
                return out;
            }
        }
        let mut printed = Vec::new();
        let mut done = 0;
        let count = pieces.len();
        // Text alone beside objects is placed as a whole line is, but from their edges: the one it
        // starts at is rounded on the page, the one it ends at from the column (measured in Word).
        let lane_line = |piece: &Piece| -> Option<(i32, Line)> {
            let (&first, &last) = (piece.clusters.first()?, piece.clusters.last()?);
            let lane = pl.lane(li, pl.xs[first])?;
            if geom.fill != 1.0 || li == pl.lead && pl.label.is_some() || line.hyphen || piece.clusters.len() != piece.glyphs.len()
                || !matches!(align, Align::Center | Align::Right | Align::Justify)
            {
                return None;
            }
            let inside = |k: &usize| pl.xs[*k] < lane.1 && (!lane.0.is_finite() || pl.xs[*k] > lane.0 - 0.01);
            let others = range.clone().filter(inside).filter(|&k| pl.advs[k] != 0.0).any(|k| k < first || k > last);
            let more = |k: usize| (pl.advs[k] - cl[k].adv).abs() > 0.0002;
            let stretched = piece.clusters.iter().any(|&k| more(k));
            if others || piece.clusters.iter().zip(&piece.glyphs).any(|(&k, g)| more(k) && !g.space)
                || stretched && (align != Align::Justify || piece.glyphs[0].space)
            {
                return None;
            }
            let own = if li == pl.lead && pl.lane(li, pl.xs[range.start]) == Some(lane) { from_points(geom.first).max(0.0) } else { 0.0 };
            let start = if lane.0.is_finite() { (from_points(lane.0) + own).max(indent) } else { indent };
            if align == Align::Justify && (from_points(pl.xs[first]) - start).abs() > 0.1 {
                return None;
            }
            let edge = from_points(pl.width) - from_points(geom.right);
            let end = if lane.1.is_finite() { from_points(lane.1).min(edge) } else { edge };
            let left_dot = if lane.0.is_finite() && start > indent { pl.dots_on_page(start) } else { left };
            // Before Word 2013 the room right of an object is its own width in dots, not from edge to edge.
            let end_dot = if geom.legacy && lane.0.is_finite() { left_dot + dots(end - start) } else if end < edge { dots(end) } else { right };
            let side = match align {
                Align::Center => Side::Center,
                Align::Right => Side::Right,
                _ => Side::Justify,
            };
            Some((left_dot, Line { width: end - start, end: end_dot - left_dot, align: side, last: !stretched, mode15: !geom.legacy }))
        };
        // The spaces after the last tab share the line's room as those of a whole line do, across notes.
        let more = |k: usize| if k < cl.len() { from_points(pl.advs[k] - cl[k].adv) } else { 0.0 };
        let wider = |k: usize| more(k).abs() > 0.001;
        let shared = (stretched && !whole && align == Align::Justify && line.beside.is_empty()).then(|| {
            let mut glyphs: Vec<Vec<Glyph>> = pieces.iter().map(|p| p.glyphs.clone()).collect();
            let spaces: Vec<_> = glyphs.iter_mut().zip(&pieces).flat_map(|(g, p)| g.iter_mut().zip(&p.clusters)).filter(|(g, k)| g.space && wider(**k)).collect();
            let of_spaces: std::collections::BTreeSet<usize> = spaces.iter().map(|(_, k)| **k).collect();
            // (Not where letters are moved apart too.)
            if of_spaces.len() != spaces.len() || range.clone().any(|k| wider(k) && cl[k].kind != Kind::Tab && !of_spaces.contains(&k)) {
                return None;
            }
            let free = of_spaces.iter().map(|&k| more(k)).sum();
            quire_place::widen(spaces.into_iter().map(|(g, _)| g).collect(), free, !geom.legacy);
            Some(glyphs)
        }).flatten();
        let is_wide = |k: usize| k < cl.len() && wide(sh.text[cl[k].start as usize..].chars().next().unwrap_or(' '));
        // Squeezed or hanging punctuation ends a line of East Asian text off the margin.
        let wide_end = |piece: &Piece| {
            let last = piece.glyphs.iter().rposition(|g| !g.space).map(|n| piece.clusters[n]).filter(|&k| k < cl.len())?;
            (!geom.bidi && piece.clusters.iter().any(|&k| is_wide(k))).then(|| at(pl.xs[last] + pl.advs[last]))
        };
        let mut note_delta = 0i32;
        let mut note_pending: Option<(i32, usize)> = None;
        let mut last_end: Option<i32> = None;
        for (i, piece) in pieces.iter().enumerate() {
            let start = piece.clusters[0];
            if let Some((obj, width, advances)) = &piece.note {
                let (obj, width) = (*obj, *width);
                let layout_x = dots(from_points(pl.xs[start]));
                let trailing = (start + 1..range.end).all(|k| {
                    cl[k].kind == Kind::Space || sh.text[cl[k].start as usize..].chars().next().is_some_and(|c| c == ' ')
                });
                let x = if matches!(align, Align::Left) && trailing { last_end.unwrap_or(layout_x) } else { layout_x };
                out.fields.push(PrintedField { object: obj, x, advances: advances.clone() });
                out.edges[start - range.start] = [x, x + width];
                note_pending = Some((x + width, start));
                last_end = Some(x + width);
                continue;
            }
            if let Some((printed_end, after)) = note_pending
                && after + 1 == start
            {
                if piece.glyphs.iter().any(|g| !g.space) {
                    note_delta = printed_end - dots(from_points(pl.xs[start]));
                }
                note_pending = None;
            }
            let x = if whole && geom.fill == 1.0 && matches!(align, Align::Left | Align::Center | Align::Right | Align::Justify) {
                let side = match align {
                    Align::Center => Side::Center,
                    Align::Right => Side::Right,
                    Align::Justify if stretched => Side::Justify,
                    _ => Side::Left,
                };
                let right = right.max(wide_end(piece).unwrap_or(right));
                let line = Line { width, end: right - left, align: side, last: !stretched, mode15: !geom.legacy };
                left + quire_place::place(&piece.glyphs, &line, &mut printed)
            } else if let Some((left, line)) = lane_line(piece) {
                left + quire_place::place(&piece.glyphs, &line, &mut printed)
            } else {
                // Spaces are as wide as they were made for the line.
                let glyphs: Vec<Glyph> = if let Some(shared) = &shared { shared[i].clone() } else {
                    piece.glyphs.iter().zip(&piece.clusters).map(|(g, &k)| {
                        let more = if g.space || is_wide(k) { more(k) } else { 0.0 };
                        Glyph { exact: g.exact + more, native: g.native + quire_place::stretch(more), space: g.space }
                    }).collect()
                };
                let tab = start.checked_sub(1).and_then(|k| pl.tabs.iter().find(|t| t.cluster as usize == k)).filter(|_| matches!(align, Align::Left | Align::Justify));
                let (stop, side) = tab.map_or((pl.xs[start], Side::Left), |t| (t.stop, t.side));
                // (A tab stop counts from the column, not from the object's edge.)
                let off = if tab.is_none() { f64::from(pl.dots_at(li, stop) - dots(from_points(stop))) } else { 0.0 };
                let stop = if note_delta != 0 { ((from_points(stop) + f64::from(note_delta)) * quire_place::DOT) as f32 } else { stop };
                let (stop, side) = if geom.bidi { (pl.width - piece.clusters.iter().filter(|&&k| k < cl.len()).map(|&k| pl.xs[k] + pl.advs[k]).fold(stop, f32::max), Side::Left) } else { (stop, side) };
                let mut x = quire_place::place_after_tab(&glyphs, from_points(stop) + off, side, &mut printed);
                if !geom.bidi && li == pl.lead && start == range.start && let Some((label, lx)) = &pl.label {
                    let marker = pl.marker_start(*lx);
                    if label.suffix == numbering::Suffix::Tab {
                        // Word admits a stop exactly at the end of a label, but the printed
                        // text cannot start inside its rounded width (blind probe 9801).
                        x = x.max(dots(marker) + from_points(label.width).round() as i32);
                    } else {
                        x = dots(pl.marker_start(stop));
                    }
                }
                if stretched && i + 1 == count && align == Align::Justify && line.beside.is_empty() {
                    let shown = glyphs.iter().rposition(|g| !g.space).map_or(0, |i| i + 1);
                    quire_place::fit_end(&mut printed, shown, wide_end(piece).unwrap_or(right) - x, true);
                }
                x
            };
            let mut x = if geom.bidi { dots(from_points(pl.width)) - x - printed.iter().sum::<i32>() } else { x };
            for (n, &advance) in printed.iter().enumerate() {
                let k = piece.clusters[n];
                if let Some(Kind::Object(object)) = cl.get(k).map(|c| c.kind) {
                    if n > 0 && piece.clusters[n - 1] == k && let Some(field) = out.fields.last_mut() {
                        field.advances.push(advance);
                        out.edges[k - range.start][1] = x + advance;
                    } else {
                        out.fields.push(PrintedField { object, x, advances: vec![advance] });
                        out.edges[k - range.start] = [x, x + advance];
                    }
                    x += advance;
                    continue;
                }
                let g = &mut out.glyphs[done];
                (g.x, g.advance) = (x, advance);
                done += 1;
                if hyphen != Some(n + 1) || i + 1 != count {
                    out.edges[piece.clusters[n] - range.start] = [x, x + advance];
                    // (Those a ligature stands for end with it.)
                    for k in piece.clusters[n] + 1..range.end {
                        if !out.placed[k - range.start] || piece.clusters.get(n + 1).is_some_and(|&next| k >= next) || cl[k].kind != Kind::Text || cl[k].style != cl[piece.clusters[n]].style {
                            break;
                        }
                        out.edges[k - range.start] = [x + advance; 2];
                    }
                }
                x += advance;
            }
            if matches!(align, Align::Left) {
                last_end = Some(x);
            }
        }
        // A centred or right-aligned line that tabs or an empty label split into pieces is still
        // aligned by its printed width, as a whole line is (rule 6). One that ends with a tab or
        // an object isn't moved (159 of 162 lines with tabs printed in modes 12, 14 and 15).
        if !whole && matches!(align, Align::Center | Align::Right) && line.beside.is_empty() && geom.fill == 1.0 && !geom.bidi
            && pl.label.as_ref().is_none_or(|(label, _)| label.text.is_empty())
            && (range.start..shown).all(|k| out.placed[k - range.start] || matches!(cl[k].kind, Kind::Tab | Kind::Object(_)))
            && let Some(first) = out.glyphs.first()
            && (range.start..first.cluster as usize).all(|k| cl[k].kind == Kind::Tab)
            && let Some(shift) = {
                let start = first.x - dots(from_points(pl.xs[first.cluster as usize] - pl.xs[range.start]));
                let ends = [out.glyphs.iter().rev().find(|g| cl[g.cluster as usize].kind != Kind::Space), out.glyphs.last()];
                // Only the rounding differs: where it's more, the layout counted spaces at the end or
                // squeezed marks there.
                ends.into_iter().flatten().filter(|last| (last.cluster as usize + 1..shown).all(|k| cl[k].kind == Kind::Space)).map(|last| {
                    let total = last.x + last.advance - start;
                    (if align == Align::Center { left + (right - left - total).div_euclid(2) } else { right - total }) - start
                }).find(|shift| shift.abs() <= 2)
            }
        {
            for g in &mut out.glyphs {
                g.x += shift;
            }
            for f in &mut out.fields {
                f.x += shift;
            }
            for (i, e) in out.edges.iter_mut().enumerate() {
                if out.placed[i] || matches!(cl[range.start + i].kind, Kind::Tab | Kind::Object(_)) {
                    e[0] += shift;
                    e[1] += shift;
                }
            }
        }
        out
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Engine, Item};

    fn print(text: &str) -> PrintedLine {
        let doc = Document { body: vec![Block::para(Paragraph::new(text, std::sync::Arc::default()))], ..Default::default() };
        let layout = Engine::new().layout(&doc);
        let place = layout.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p) } else { None }).unwrap();
        place.layout.printed(0).clone()
    }

    #[test]
    fn letters_follow_one_another_on_whole_dots() {
        let line = print("Word prints");
        assert!(line.is_placed(0..11));
        assert_eq!(line.glyphs.len(), 11);
        for (a, b) in line.glyphs.iter().zip(&line.glyphs[1..]) {
            assert_eq!(a.x + a.advance, b.x);
        }
        assert_eq!(line.edges[10], [line.glyphs[10].x, line.glyphs[10].x + line.glyphs[10].advance]);
    }

    #[test]
    fn the_caret_and_clicks_are_at_printed_letters() {
        let html = "<p style=\"text-align:justify\">Every space of a line that is justified has a width of its own, <b>bold words</b> and small <span style=\"font-size:7pt\">ones as well</span>, so a caret that adds up other widths goes astray.</p>";
        let doc = Document { body: vec![Block::para(Paragraph::new(html, std::sync::Arc::default()))], ..Default::default() };
        let layout = Engine::new().layout(&doc);
        let Item::Para(pp) = &layout.pages[0].items[0] else { panic!() };
        for li in 0..pp.layout.lines.len() {
            let line = pp.layout.printed(li);
            for g in &line.glyphs {
                let off = pp.layout.shaped.clusters[g.cluster as usize].start as usize;
                let (_, x, y, h) = layout.caret(&Pos { offset: off as u32, ..pp.source_pos(0) }, None).unwrap();
                assert_eq!(x, dots_to_points(pp.edge() + g.x));
                let [start, end] = pp.span(li, g.cluster as usize, false);
                let near = start + (end - start) * 0.25;
                if pp.layout.shaped.clusters[g.cluster as usize].kind == Kind::Text {
                    assert_eq!(layout.hit(0, near, y + h / 2.0, false).unwrap().off(), off);
                }
            }
        }
    }

    #[test]
    fn margin_line_number_positions_match_word() {
        for (font, size, margin, distance, expected) in [
            ("Calibri", 22, 1440, None, [403, 356]),
            ("Calibri", 22, 1442, Some(290), [433, 386]),
            ("Times New Roman", 24, 1134, Some(288), [302, 252]),
            ("Arial", 20, 1440, Some(1438), [-45, -91]),
        ] {
            let styles = StyleSheet::new(
                CharProps { fonts: Fonts::all(font), size: Some(size), ..Default::default() },
                ParaProps::default(),
                Vec::new(),
            );
            let section = Section {
                margin_left: margin,
                line_numbers: Some(LineNumbers { distance, ..Default::default() }),
                ..Default::default()
            };
            let doc = Document {
                body: vec![Block::para(Paragraph::new("Text", std::sync::Arc::default())); 10],
                styles: styles.into(),
                final_section: section.into(),
                ..Default::default()
            };
            let layout = Engine::new().layout(&doc);
            let starts: Vec<_> = layout.pages[0].items.iter().filter_map(|item| match item {
                Item::Label { x, text, .. } if matches!(text.as_ref(), "1" | "10") => Some(dot(*x)),
                _ => None,
            }).collect();
            assert_eq!(starts, expected, "{font}, margin {margin}, distance {distance:?}");
        }
    }

    /// Word's first letters in the corpus documents `rtl-gutter` and `fdo72560` to `fdo72560c`.
    /// (Their PDF pages are a little wider than their dots.)
    #[test]
    fn right_to_left_lines_are_counted_from_the_right_edge_and_a_dot() {
        for (text, font, [page, left, right], align, expected) in [
            ("hello", "Calibri", [8391, 360, 1440], Align::Left, 2713),
            ("RTL LEFT", "Times New Roman", [8391, 1134, 1134], Align::Right, 474),
        ] {
            let props = ParaProps { bidi: Some(true), align: Some(align), ..Default::default() };
            let styles = StyleSheet::new(CharProps { fonts: Fonts::all(font), size: Some(22), ..Default::default() }, props, Vec::new());
            let section = Section { page_w: page, margin_left: left, margin_right: right, ..Default::default() };
            let doc = Document { body: vec![Block::para(Paragraph::new(text, std::sync::Arc::default()))], styles: styles.into(), final_section: section.into(), ..Default::default() };
            let layout = Engine::new().layout(&doc);
            let Item::Para(pp) = &layout.pages[0].items[0] else { panic!() };
            assert_eq!(pp.edge() + pp.layout.printed(0).glyphs[0].x, expected, "{text}");
        }
    }

    #[test]
    fn scripts_that_were_not_measured_keep_their_places() {
        let line = print("a \u{5D0}");
        assert!(!line.placed[2]);
        assert!(print("\u{4E00}").glyphs.is_empty());
    }

    #[test]
    fn letter_spacing_is_whole_twips_again() {
        assert_eq!([0.9, -0.6, 3.9].map(|pt| twips(quire_place::snap_points(pt))), [18.0, -12.0, 78.0]);
    }
}

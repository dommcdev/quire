//! Where a line's letters are printed: on the whole dots of a 600 dpi printer, by Word's rules
//! (`quire_place`, `docs/research/word-text.md`). Layout never depends on this.

use std::ops::Range;

use quire_model::*;
use quire_place::{Align as Side, Glyph, Line, dots, from_points, hinted, marks};
use rustc_hash::FxHashMap;

use crate::para::ParaLayout;
use crate::shape::{DrawStyle, Kind, Relief};
use crate::{GlyphFont, ParaPlace};

/// Whether `c` is a letter or sign of the scripts whose places have been measured.
fn measured(c: char) -> bool {
    matches!(c, ' '..='\u{24F}' | '\u{370}'..='\u{52F}' | '\u{1E00}'..='\u{1FFF}' | '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{205E}' | '\u{20A0}'..='\u{20BF}' | '\u{2100}'..='\u{214F}')
        && c != '\u{AD}'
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
        let east_asian = |key| crate::metric_override::is_east_asian_font(key) || crate::metric_override::is_proportional(key) || symbols::is_symbol_font(key);
        let fx = &self.fx;
        self.scale_x == 1.0
            && self.width_percent == 100
            && !(self.upright || self.leans || self.hidden || self.fitted.is_some())
            && !(fx.hollow || fx.relief != Relief::None || fx.shadow.is_some() || fx.stroke.is_some() || fx.fill.as_ref().is_some_and(|f| f.gradient.is_some()))
            && !east_asian(self.font_name())
    }

    /// The size it's printed at, in dots.
    pub fn em(&self) -> i32 {
        quire_place::em_dots(f64::from(self.size))
    }

    /// A letter whose advance in layout is `adv` points, kerning and spacing included: its exact
    /// and its starting width in dots. `own` is its width by itself in 2048ths of an em.
    fn glyph(&self, c: char, adv: f32, own: Option<i32>) -> Glyph {
        let size = f64::from(self.size);
        let (more, step) = if self.letter_spacing == 0.0 { (0.0, 0) } else { quire_place::letter_spacing(twips(self.letter_spacing)) };
        // Nearly always a whole number, which points only come near.
        let design = (f64::from(adv) - f64::from(self.letter_spacing)) / size * 2048.0;
        let design = if (design - design.round()).abs() < 0.015 { design.round() } else { design };
        let em = self.em();
        let own = own.unwrap_or(design.round() as i32);
        let ligatures = self.ligatures && self.letter_spacing == 0.0;
        let old = self.metrics.is_some_and(crate::font_kerns::is_old);
        let native = if ligatures || self.kern && !old {
            quire_place::shaped_advance(design, em)
        } else {
            let face = hinted::Face::find(self.font_name(), self.bold, self.italic);
            let kern = if self.kern { quire_place::old_kern(design - f64::from(own), size) } else { 0 };
            hinted::starting_advance(face, c, own, 2048, em) + kern
        };
        Glyph { exact: quire_place::exact(design, size) + more, native: native + step, space: c == ' ' }
    }

    /// The printed advances of `text` standing by itself, whose letters have these widths in layout.
    pub fn printed_advances(&self, text: &str, letters: &[(Range<usize>, f32)]) -> Option<Vec<i32>> {
        if !self.prints(text) {
            return None;
        }
        let glyphs: Vec<Glyph> = letters.iter().map(|(r, adv)| Some(self.glyph(text[r.clone()].chars().next()?, *adv, self.own_width(text, r.clone())))).collect::<Option<_>>()?;
        let mut out = Vec::new();
        quire_place::place_after_tab(&glyphs, 0.0, Side::Left, &mut out);
        Some(out)
    }

    /// Whether `text` standing by itself is printed by the measured rules.
    pub fn prints(&self, text: &str) -> bool {
        !text.is_empty() && text.chars().all(measured) && self.printable()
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
}

/// A glyph on a line, `x` dots from the page's left edge.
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
    /// Where each cluster starts and ends, in dots from the page's left edge, also of what isn't text
    /// or not printed by the measured rules.
    pub edges: Vec<[i32; 2]>,
    /// Whether each cluster is printed by them. The others are drawn as laid out.
    pub placed: Vec<bool>,
    pub glyphs: Vec<PrintedGlyph>,
}

impl PrintedLine {
    pub fn is_placed(&self, clusters: Range<usize>) -> bool {
        !clusters.is_empty() && self.placed.get(clusters.start - self.first..clusters.end - self.first).is_some_and(|p| p.iter().all(|&p| p))
    }
}

/// Prints the lines of a paragraph.
pub struct Printer<'a> {
    place: &'a ParaPlace,
    printable: Vec<bool>,
    /// The widths by themselves of letters met before, in each style.
    own: FxHashMap<(u16, char), Option<i32>>,
}

/// Letters that go one after another from one place.
#[derive(Default)]
struct Piece {
    clusters: Vec<usize>,
    glyphs: Vec<Glyph>,
}

impl<'a> Printer<'a> {
    pub fn new(place: &'a ParaPlace) -> Self {
        Printer { place, printable: place.layout.shaped.styles.iter().map(DrawStyle::printable).collect(), own: FxHashMap::default() }
    }

    /// The glyph for `c` in one of the paragraph's fonts.
    fn whole_glyph(&self, font: u8, c: char) -> Option<u16> {
        use skrifa::MetadataProvider;
        let font = &self.place.layout.shaped.fonts[font as usize].data;
        let id = skrifa::FontRef::from_index(font.data.data(), font.index).ok()?.charmap().map(c)?;
        u16::try_from(id.to_u32()).ok().filter(|&id| id != 0)
    }

    pub fn line(&mut self, li: usize) -> PrintedLine {
        let pl: &ParaLayout = &self.place.layout;
        let (sh, geom, line) = (&pl.shaped, &pl.geom, &pl.lines[li]);
        let cl = &sh.clusters;
        let range = line.clusters.start as usize..line.clusters.end as usize;
        let edge = dots(from_points(self.place.x));
        let at = |x: f32| edge + dots(from_points(x));
        let mut out = PrintedLine {
            first: range.start,
            edges: range.clone().map(|k| [at(pl.xs[k]), at(pl.xs[k] + pl.advs[k])]).collect(),
            placed: vec![false; range.len()],
            glyphs: Vec::new(),
        };
        if geom.bidi || cl[range.clone()].iter().any(|c| c.level != 0) {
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
        for k in range.clone() {
            let c = &cl[k];
            let st = &sh.styles[c.style as usize];
            let from = found;
            while sh.glyphs.get(found).is_some_and(|g| g.start < c.end) {
                found += 1;
            }
            let ch = sh.text[c.start as usize..].chars().next().unwrap_or(' ');
            let nothing = st.hidden || ch == '\u{AD}' || matches!(c.kind, Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak);
            if nothing && c.adv == 0.0 {
                continue;
            }
            let glyphs = &sh.glyphs[from..found];
            let own = matches!(c.kind, Kind::Text | Kind::Space)
                && self.printable[c.style as usize]
                && measured(ch)
                && c.adv > 0.0
                && match glyphs {
                    [g, rest @ ..] if sh.fonts[g.font as usize].skew == 0.0 => rest.is_empty() && !g.moved || sh.text[c.start as usize..c.end as usize].chars().count() == 1 && self.whole_glyph(g.font, ch).is_some(),
                    // (The rest of a ligature.)
                    [] => st.ligatures && open && out.glyphs.last().is_some_and(|g| cl[g.cluster as usize].style == c.style),
                    _ => false,
                };
            if !own {
                open = false;
                whole = false;
                continue;
            }
            if !open || (pl.xs[k] - end).abs() > 0.01 {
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
            let own = *self.own.entry((c.style, ch)).or_insert_with(|| st.own_width(&sh.text, c.start as usize..c.end as usize));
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
            let c = &cl[last.cluster as usize];
            let st = &sh.styles[c.style as usize];
            if let (Some(id), Some(own), Some(piece)) = (self.whole_glyph(last.font, '-'), st.own_width("-", 0..1), pieces.last_mut()) {
                piece.glyphs.push(st.glyph('-', own as f32 / 2048.0 * st.size + st.letter_spacing, Some(own)));
                piece.clusters.push(cl.len());
                hyphen = Some(piece.glyphs.len());
                out.glyphs.push(PrintedGlyph { cluster: cl.len() as u32, id, font: last.font, x: 0, advance: 0 });
            }
        }

        // The rule for whole lines stretches all of their spaces, but Word none that start one.
        whole &= !(stretched && (geom.align != Align::Justify || pieces.first().is_some_and(|p| p.glyphs.first().is_some_and(|g| g.space))));
        let indent = geom.left + if li == pl.lead { geom.first } else { 0.0 };
        let (text_width, indents) = (from_points(pl.width), from_points(indent + geom.right));
        let mut printed = Vec::new();
        let mut done = 0;
        let count = pieces.len();
        for (i, piece) in pieces.iter().enumerate() {
            let start = piece.clusters[0];
            let x = if whole && geom.fill == 1.0 && matches!(geom.align, Align::Left | Align::Center | Align::Right | Align::Justify) {
                let align = match geom.align {
                    Align::Center => Side::Center,
                    Align::Right => Side::Right,
                    Align::Justify if stretched => Side::Justify,
                    _ => Side::Left,
                };
                let line = Line { width: text_width - indents, end: dots(text_width) - dots(indents), align, last: !stretched, mode15: !geom.legacy };
                edge + dots(from_points(indent)) + quire_place::place(&piece.glyphs, &line, &mut printed)
            } else {
                // Spaces are as wide as they were made for the line.
                let glyphs: Vec<Glyph> = piece.glyphs.iter().zip(&piece.clusters).map(|(g, &k)| {
                    let more = if g.space && k < cl.len() { from_points(pl.advs[k] - cl[k].adv) } else { 0.0 };
                    Glyph { exact: g.exact + more, native: g.native + quire_place::stretch(more), space: g.space }
                }).collect();
                let tab = start.checked_sub(1).and_then(|k| pl.tabs.iter().find(|t| t.cluster as usize == k)).filter(|_| matches!(geom.align, Align::Left | Align::Justify));
                let (stop, side) = tab.map_or((pl.xs[start], Side::Left), |t| (t.stop, t.side));
                let x = edge + quire_place::place_after_tab(&glyphs, from_points(stop), side, &mut printed);
                if stretched && i + 1 == count && geom.align == Align::Justify && line.beside.is_empty() {
                    let shown = glyphs.iter().rposition(|g| !g.space).map_or(0, |i| i + 1);
                    quire_place::fit_end(&mut printed, shown, edge + dots(text_width) - dots(from_points(geom.right)) - x, true);
                }
                x
            };
            let mut x = x;
            for (n, &advance) in printed.iter().enumerate() {
                let g = &mut out.glyphs[done + n];
                (g.x, g.advance) = (x, advance);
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
            done += printed.len();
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
        Printer::new(place).line(0)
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

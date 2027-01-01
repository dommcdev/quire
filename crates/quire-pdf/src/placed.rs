//! Text on Word's printer grid: glyphs from `quire_place` drawn with the numbers Word writes.
//!
//! `examples/placed_pages.rs` draws pages with it alone, without Quire's layout.

use std::ops::Range;

use krilla::geom::{Point, Transform};
use krilla::surface::{Location, Surface};
use krilla::paint::{Fill, Stroke};
use krilla::text::{Font, Glyph, GlyphId, Placed};
use quire_place::pdf::{self, Page};

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedGlyph {
    pub id: u32,
    /// The bytes it stands for.
    pub text: Range<usize>,
    /// Its printed advance in dots.
    pub advance: i32,
    /// Its entry in `/Widths` (`quire_place::pdf::width`), the same as in the font's list.
    pub width: i32,
}

/// Glyphs Word writes in one go: one font and size, from one point.
pub struct Run<'a> {
    /// Made by `Font::new_with_widths`.
    pub font: &'a Font,
    pub em: i32,
    /// How wide it's drawn of that: `DrawStyle::printed_scale`.
    pub scale: f32,
    /// Start and baseline in dots from the page's top left corner.
    pub at: (i32, i32),
    pub text: &'a str,
    pub glyphs: &'a [PlacedGlyph],
    /// Synthetic italic shear in degrees.
    pub skew: f32,
    /// Word draws it itself when the font has no bold face: fill and stroke.
    pub embolden: bool,
    /// It has Word 2010 text effects or is in a group's text box: `Page::effect_size` has its size.
    pub effects: bool,
    pub paint: Fill,
}

struct Out {
    id: GlyphId,
    text: Range<usize>,
    advance: f32,
    numbers: Placed,
}

impl Glyph for Out {
    fn glyph_id(&self) -> GlyphId {
        self.id
    }
    fn text_range(&self) -> Range<usize> {
        self.text.clone()
    }
    fn x_advance(&self, size: f32) -> f32 {
        self.advance * size
    }
    fn x_offset(&self, _: f32) -> f32 {
        0.0
    }
    fn y_offset(&self, _: f32) -> f32 {
        0.0
    }
    fn y_advance(&self, _: f32) -> f32 {
        0.0
    }
    fn location(&self) -> Option<Location> {
        None
    }
    fn placed(&self) -> Option<Placed> {
        Some(self.numbers)
    }
}

/// Draws `run` with the surface's current fill. `height` is the page's in points.
pub fn draw(s: &mut Surface, page: &Page, height: f32, run: &Run) {
    let number = |v: String| v.parse::<f32>().unwrap_or_default();
    let (widths, advances): (Vec<_>, Vec<_>) = run.glyphs.iter().map(|g| (g.width, g.advance)).unzip();
    let size = if run.effects { page.effect_size(run.em, run.at.1) } else { page.text_size(run.em) };
    let mut adjust = Vec::new();
    let spacing = number(pdf::number(pdf::text_op_by(&widths, |k| pdf::points_f32(advances[k]) / run.scale, size, &mut adjust).into(), 3));
    let glyphs: Vec<Out> = run
        .glyphs
        .iter()
        .zip(adjust)
        .map(|(g, adjustment)| Out {
            id: GlyphId::new(g.id),
            text: g.text.clone(),
            advance: g.advance as f32 / run.em as f32 / run.scale,
            numbers: Placed { adjustment, spacing },
        })
        .collect();
    let at = Point::from_xy(number(page.x(run.at.0)), number(page.y(run.at.1)));
    // PDF's own coordinates, so that nothing is left to calculate for whoever draws the page.
    s.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, height));
    if run.skew != 0.0 {
        let k = run.skew.to_radians().tan();
        s.push_transform(&Transform::from_translate(at.x, at.y));
        s.push_transform(&Transform::from_row(1.0, 0.0, k, 1.0, 0.0, 0.0));
        s.push_transform(&Transform::from_translate(-at.x, -at.y));
    }
    let size = number(pdf::number(size.into(), 5));
    if run.embolden {
        // Word's synthetic bold: outline the glyph in its own colour, 1/35 em wide.
        s.set_stroke(Some(Stroke { paint: run.paint.paint.clone(), opacity: run.paint.opacity, width: size / 35.0, ..Default::default() }));
    }
    if run.scale == 1.0 {
        s.draw_glyphs(at, &glyphs, run.font.clone(), run.text, size, false);
    } else {
        s.push_transform(&Transform::from_row(number(pdf::number(run.scale.into(), 5)), 0.0, 0.0, 1.0, at.x, at.y));
        s.draw_glyphs(Point::from_xy(0.0, 0.0), &glyphs, run.font.clone(), run.text, size, false);
        s.pop();
    }
    if run.embolden {
        s.set_stroke(None);
    }
    if run.skew != 0.0 {
        s.pop();
        s.pop();
        s.pop();
    }
    s.pop();
}

/// Draws `run` in text operations that start at the characters `starts`, each with fresh rounding.
pub(crate) fn draw_cut(s: &mut Surface, page: &Page, height: f32, run: Run<'_>, starts: &[usize]) {
    let offsets: Vec<usize> = run.text.char_indices().map(|c| c.0).collect();
    let ends = starts.iter().skip(1).map(|&i| run.glyphs.partition_point(|g| g.text.start < offsets[i])).chain([run.glyphs.len()]);
    let (mut start, mut x) = (0, run.at.0);
    for end in ends {
        if end > start {
            let glyphs = &run.glyphs[start..end];
            draw(s, page, height, &Run { glyphs, at: (x, run.at.1), paint: run.paint.clone(), ..run });
            x += glyphs.iter().map(|g| g.advance).sum::<i32>();
            start = end;
        }
    }
}

/// Draws `run` in the space it's laid out in (turned text, before its turn is applied): its letters
/// take whole dots from `at`, in points, as Word's turned letters do (their advances in its PDFs
/// are whole dots from the line's start, in cells, frames and shapes alike).
pub(crate) fn draw_local(s: &mut Surface, run: &Run, at: [f32; 2]) {
    let number = |v: String| v.parse::<f32>().unwrap_or_default();
    let (widths, advances): (Vec<_>, Vec<_>) = run.glyphs.iter().map(|g| (g.width, g.advance)).unzip();
    let size = run.em as f32 * 0.12;
    let mut adjust = Vec::new();
    let spacing = number(pdf::number(pdf::text_op_by(&widths, |k| pdf::points_f32(advances[k]) / run.scale, size, &mut adjust).into(), 3));
    let glyphs: Vec<Out> = run
        .glyphs
        .iter()
        .zip(adjust)
        .map(|(g, adjustment)| Out {
            id: GlyphId::new(g.id),
            text: g.text.clone(),
            advance: g.advance as f32 / run.em as f32 / run.scale,
            numbers: Placed { adjustment, spacing },
        })
        .collect();
    if run.embolden {
        s.set_stroke(Some(Stroke { paint: run.paint.paint.clone(), opacity: run.paint.opacity, width: size / 35.0, ..Default::default() }));
    }
    // Placed glyphs are written in PDF's own directions: flip about the baseline, as `draw` does
    // about the page's bottom, so they stand upright in the space they're laid out in.
    s.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, 2.0 * at[1]));
    if run.scale == 1.0 && run.skew == 0.0 {
        s.draw_glyphs(Point::from_xy(at[0], at[1]), &glyphs, run.font.clone(), run.text, size, false);
    } else {
        s.push_transform(&Transform::from_translate(at[0], at[1]));
        let k = run.skew.to_radians().tan();
        s.push_transform(&Transform::from_row(run.scale, 0.0, k, 1.0, 0.0, 0.0));
        s.draw_glyphs(Point::from_xy(0.0, 0.0), &glyphs, run.font.clone(), run.text, size, false);
        s.pop();
        s.pop();
    }
    s.pop();
    if run.embolden {
        s.set_stroke(None);
    }
}

/// Draws text of one font and size at `at` of a space that has PDF's directions, in its points: each glyph
/// with its id, text, width as in [`PlacedGlyph`] and advance.
pub(crate) fn draw_free(s: &mut Surface, font: &Font, size: f32, at: [f32; 2], text: &str, glyphs: &[(u32, Range<usize>, i32, f32)]) {
    let widths: Vec<i32> = glyphs.iter().map(|g| g.2).collect();
    let mut adjust = Vec::new();
    let spacing = crate::pdf_num(pdf::text_op_by(&widths, |k| glyphs[k].3, size, &mut adjust).into());
    let glyphs: Vec<Out> = glyphs
        .iter()
        .zip(adjust)
        .map(|(g, adjustment)| Out { id: GlyphId::new(g.0), text: g.1.clone(), advance: g.3 / size, numbers: Placed { adjustment, spacing } })
        .collect();
    s.draw_glyphs(Point::from_xy(at[0], at[1]), &glyphs, font.clone(), text, size, false);
}

//! Text on Word's printer grid: glyphs from `quire_place` drawn with the numbers Word writes.
//!
//! Layout doesn't use this yet. `examples/placed_pages.rs` does, to compare with Word.

use std::ops::Range;

use krilla::geom::{Point, Transform};
use krilla::surface::{Location, Surface};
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
#[derive(Clone, Copy)]
pub struct Run<'a> {
    /// Made by `Font::new_with_widths`.
    pub font: &'a Font,
    pub em: i32,
    /// Start and baseline in dots from the page's top left corner.
    pub at: (i32, i32),
    pub text: &'a str,
    pub glyphs: &'a [PlacedGlyph],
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
    let mut adjust = Vec::new();
    let spacing = number(pdf::number(pdf::text_op(&widths, &advances, run.em, &mut adjust).into(), 3));
    let glyphs: Vec<Out> = run
        .glyphs
        .iter()
        .zip(adjust)
        .map(|(g, adjustment)| Out {
            id: GlyphId::new(g.id),
            text: g.text.clone(),
            advance: g.advance as f32 / run.em as f32,
            numbers: Placed { adjustment, spacing },
        })
        .collect();
    let at = Point::from_xy(number(page.x(run.at.0)), number(page.y(run.at.1)));
    // PDF's own coordinates, so that nothing is left to calculate for whoever draws the page.
    s.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, height));
    s.draw_glyphs(at, &glyphs, run.font.clone(), run.text, pdf::font_size(run.em), false);
    s.pop();
}

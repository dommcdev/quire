//! Quire's layout engine: shapes paragraphs with Parley, breaks lines with Word's rules,
//! paginates sections into pages, and produces a display list per page plus the index the editor
//! uses for carets and hit testing. Paragraph layouts are cached by revision, so an edit
//! reshapes only the paragraph it touched.

mod east_asian_fonts;
mod divs;
mod eq;
pub mod fields;
mod arabic_widths;
mod art_border;
mod font_kerns;
pub mod fonts;
mod bidi;
mod flow;
mod kashida;
mod ligatures;
mod linked;
pub mod geom;
mod greek_cyrillic;
pub mod halo;
mod hyphens;
mod soft;
pub use soft::{SoftEffects, gradient_box, soft_copies};
pub mod math;
mod arabic_fonts;
mod arabic_forms;
mod metric_override;
mod math_accents;
mod math_fences;
mod math_heights;
mod math_metrics;
mod text_math;
mod math_scripts;
mod metric_tables;
mod office_fonts;
pub mod para;
pub mod picture;
mod presets;
mod ruby;
mod script_hints;
pub mod print;
pub mod shape;
mod table;
mod warp;
mod warp_presets;
mod windows_tables;
mod word_fonts;

use std::ops::Range;
use std::sync::Arc;

use quire_model::*;
use quire_place::from_points;
use rustc_hash::{FxHashMap, FxHasher};
use std::hash::{Hash, Hasher};

pub use fonts::{BUNDLED, FontSystem, intern};
pub use para::{Band, Frag, Label, LineBox, ObjPlace, ParaGeom, ParaLayout, TabLeaderPlace, TabPlace};
pub use shape::{Cluster, DrawStyle, GlyphFont, GlyphRunOut, ShapedGlyph, Kind, ObjBox, OutlineStroke, Relief, Shaped, Shaper, ShadowCopy, TextEffects, author_color};

/// A paragraph placed on a page: lines `lines` of `layout`, line `i` drawn with its top at
/// `y + layout.lines[i].top - layout.lines[lines.start].top`... expressed simply as `oy`:
/// line `i`'s top is `oy + layout.lines[i].top`.
#[derive(Clone, Debug)]
pub struct ParaPlace {
    pub story: Story,
    pub path: Path,
    pub layout: Arc<ParaLayout>,
    pub lines: Range<u32>,
    /// Column left edge on the page.
    pub x: f32,
    /// Page y of the paragraph's line origin (line `i` top = `oy + lines[i].top`).
    pub oy: f32,
    /// Its space before, less the space after of the paragraph above, also when a page's top drops it:
    /// it takes part in the rounding of the first line's baseline. And its space after.
    pub before: f32,
    pub after: f32,
}

impl ParaPlace {
    fn layout_offset(&self, pos: &Pos) -> usize {
        let joins = &self.layout.shaped.joins;
        if joins.is_empty() || pos.path == self.path {
            return pos.off();
        }
        pos.off() + joins[(pos.path[pos.path.len() - 1] - self.path[self.path.len() - 1] - 1) as usize]
    }

    /// The position of byte `off` of the text, in the paragraph it comes from.
    fn source_pos(&self, off: usize) -> Pos {
        let joins = &self.layout.shaped.joins;
        let n = joins.partition_point(|&start| start <= off);
        let mut path = self.path.clone();
        *path.last_mut().unwrap() += n as u32;
        Pos { story: self.story, path, offset: (off - n.checked_sub(1).map_or(0, |n| joins[n])) as u32 }
    }

    pub fn line_top(&self, i: usize) -> f32 {
        self.oy + self.layout.lines[i].top
    }

    /// Where line `i`'s baseline is printed: on a whole dot of a 600 dpi printer.
    pub fn baseline(&self, i: usize) -> f32 {
        let (parts, top, after) = self.printed_box(i);
        (f64::from(parts.baseline(top, after)) * quire_place::DOT) as f32
    }

    /// The top and bottom, in dots, of a highlight on line `i`.
    pub fn highlight(&self, i: usize) -> (i32, i32) {
        let (parts, top, after) = self.printed_box(i);
        parts.highlight(top, parts.baseline(top, after), after)
    }

    /// Where the in-line picture `o` is drawn (x, y, width, height), and the box that cuts it off
    /// (left, top, right, bottom): its line's printed box, and in a text box also the sides of the
    /// room for the text, in whole dots (right for all 11 pictures in Word's PDFs that reach them).
    ///
    /// Measured in Word on real documents: the cut is on whole dots, and right for 470 of 488
    /// pictures. A VML or DOC picture isn't cut. It stands on the printed baseline and starts where
    /// the printer is, a whole number of dots wide and high, written in twips (right for 411 to 414
    /// of 425 edges on each side).
    pub fn inline_picture(&self, o: &para::ObjPlace) -> Option<([f32; 4], Option<[f32; 4]>)> {
        let &shape::ObjBox::Image { h, dx, dy, dw, dh, ref adjust, floating: false, .. } = self.layout.shaped.objects.get(o.index as usize)? else { return None };
        let li = o.line as usize;
        let l = &self.layout.lines[li];
        let dots = |v: f32| (f64::from(v) / quire_place::DOT).round();
        if adjust.vml && adjust.rot == 0.0 {
            let twips = |d: f64| ((d * 2.4).round() / 20.0) as f32;
            let line = self.layout.printed(li);
            let at = l.clusters.clone().position(|k| self.layout.shaped.clusters[k as usize].kind == shape::Kind::Object(o.index));
            let x = at.and_then(|i| line.edges.get(i)).map_or(from_points(self.x + o.x), |e| f64::from(self.edge() + e[0]));
            let (left, bottom) = ((x + from_points(dx)).round(), dots(self.baseline(li) - o.rise - (h - dy - dh)));
            let (x, y) = (twips(left), twips(bottom - dots(dh)));
            return Some(([x, y, twips(left + dots(dw)) - x, twips(bottom) - y], None));
        }
        let y = self.line_top(li) + l.pic_baseline.unwrap_or(l.baseline) - o.rise - h + dy;
        let (top, bottom) = self.highlight(li);
        let bottom = f64::from(bottom).max(dots(self.line_top(li) + l.height));
        let [top, bottom] = [f64::from(top), bottom].map(|d| (d * quire_place::DOT) as f32);
        let x = self.x + o.x + dx;
        let (mut left, mut right) = (x, x + dw);
        if self.story == Story::Comment(u32::MAX) && self.path.len() == 1 {
            let side = |v: f32| (dots(v) * quire_place::DOT) as f32;
            (left, right) = (left.max(side(self.x)), right.min(side(self.x + self.layout.width)));
        }
        Some(([x, y, dw, dh], Some([left, top, right, bottom])))
    }

    /// Line `i`'s parts and top with its share of the space before, and that of the space after.
    fn printed_box(&self, i: usize) -> (quire_place::LineBox, f64, f64) {
        let pl = &self.layout;
        let before = if i == pl.lead { self.before } else { 0.0 };
        let after = if i + 1 == pl.lines.len() { self.after } else { 0.0 };
        let line = &pl.lines[i];
        // A line that starts below an object has its top there, in whole dots: what pushes it down
        // is no space before (measured in Word).
        let parts = quire_place::LineBox { before: from_points(before), ..line.parts };
        (parts, from_points(self.line_top(i) + line.gap - before), from_points(after))
    }

    /// Where the caret is for byte `off` on line `li`, from the page's left edge.
    fn caret_x(&self, li: usize, off: usize, turned: bool) -> f32 {
        self.layout.caret_among(li, off, |k| self.span(li, k, turned))
    }

    /// The byte nearest `x` on line `li`.
    pub fn hit(&self, li: usize, x: f32, turned: bool) -> usize {
        self.layout.hit_among(li, x, |k| self.span(li, k, turned))
    }

    pub fn top(&self) -> f32 {
        self.line_top(self.lines.start as usize)
    }

    pub fn bottom(&self) -> f32 {
        let l = &self.layout.lines[self.lines.end as usize - 1];
        self.oy + l.top + l.height
    }
}

#[derive(Clone, Debug)]
pub enum Item {
    Para(ParaPlace),
    /// A filled rectangle (shading, highlight backgrounds, table cell fills).
    Rect { x: f32, y: f32, w: f32, h: f32, color: Rgb, cell: Option<Arc<print::CellShade>>, grid: bool },
    /// A rectangle filled with a pattern (striped shading).
    Pattern { x: f32, y: f32, w: f32, h: f32, pattern: ShadePattern, grid: bool },
    /// A border segment.
    Line { x: f32, y: f32, w: f32, h: f32, color: Rgb, style: print::Rule, grid: bool },
    /// A floating image positioned on the page, in front of the text or not, at its height among
    /// the objects there.
    Image { x: f32, y: f32, w: f32, h: f32, media: Arc<str>, crop: [f32; 4], adjust: ImageAdjust, src: Option<Pos>, front: bool, height: u32 },
    /// A drawing (shapes, text boxes): its box, and its text laid out on the page.
    Shape { x: f32, y: f32, w: f32, h: f32, drawing: Arc<Drawing>, text: Vec<ShapeText>, src: Option<Pos>, front: bool, height: u32 },
    /// Standalone margin text (e.g. line numbers), positioned by left edge and baseline.
    Label { x: f32, baseline: f32, text: Arc<str>, style: DrawStyle },
    /// Only what's in this area (left, top, width, height) of the items from here on shows, up to
    /// the next `Clip(None)`.
    Clip(Option<[f32; 4]>),
}

/// Word omits cell contents when both vertical clip edges round to the
/// same 600 dpi dot. Test the final page coordinates, not just the height.
pub fn empty_clip([_, y, _, h]: [f32; 4]) -> bool {
    // Preserve Word's 1/4096 pt layout precision at half-dot boundaries.
    let dot = |pt: f32| ((f64::from(pt) * 4096.0).round() / 4096.0 * 600.0 / 72.0).round();
    h < 0.12 && dot(y) >= dot(y + h)
}

impl Item {
    /// Shading of a box.
    pub(crate) fn shading(x: f32, y: f32, w: f32, h: f32, color: Rgb, pattern: Option<ShadePattern>) -> Item {
        Self::shaded(x, y, w, h, color, pattern, false)
    }

    /// Shading of a paragraph box, on Word's printer dot grid.
    pub(crate) fn grid_shading(x: f32, y: f32, w: f32, h: f32, color: Rgb, pattern: Option<ShadePattern>) -> Item {
        Self::shaded(x, y, w, h, color, pattern, true)
    }

    fn shaded(x: f32, y: f32, w: f32, h: f32, color: Rgb, pattern: Option<ShadePattern>, grid: bool) -> Item {
        match ShadePattern::over(pattern, Some(color)) {
            Some(pattern) => Item::Pattern { x, y, w, h, pattern, grid },
            None => Item::Rect { x, y, w, h, color, cell: None, grid },
        }
    }

    /// The same shading of another box.
    /// Cuts off what's below `y`.
    pub(crate) fn cut_below(y: f32) -> Item {
        const FAR: f32 = 5000.0;
        Item::Clip(Some([-FAR, y - FAR, 2.0 * FAR, FAR]))
    }

    pub(crate) fn reshaped(&self, x: f32, y: f32, w: f32, h: f32) -> Item {
        match self {
            Item::Rect { w: old_w, h: old_h, color, cell, grid, .. } => Item::Rect {
                x, y, w, h, color: *color,
                cell: if w == *old_w && h == *old_h { cell.clone() } else { None },
                grid: *grid,
            },
            Item::Pattern { pattern, grid, .. } => Item::Pattern { x, y, w, h, pattern: *pattern, grid: *grid },
            it => it.clone(),
        }
    }
}

/// Puts the floating objects among `items` in the order of their heights, each in the place of
/// another; those of the same height stay as they are (measured in Word).
fn stack_objects(items: &mut Vec<Item>) {
    let key = |it: &Item| match it {
        Item::Image { front, height, .. } | Item::Shape { front, height, .. } => Some((*front, *height)),
        _ => None,
    };
    if !items.iter().filter_map(key).is_sorted() {
        sort_objects(items, key);
    }
    // Those behind the text go under all of its shading and lines, of cells too. (Turned cells'
    // text isn't one.)
    let behind = |it: &Item| key(it).is_some_and(|(front, height)| !front && height != u32::MAX);
    if !items.iter().skip_while(|it| behind(it)).any(behind) {
        return;
    }
    let (mut under, rest): (Vec<Item>, Vec<Item>) = std::mem::take(items).into_iter().partition(behind);
    under.extend(rest);
    *items = under;
}

fn sort_objects(items: &mut [Item], key: impl Fn(&Item) -> Option<(bool, u32)>) {
    let at: Vec<usize> = (0..items.len()).filter(|&i| key(&items[i]).is_some()).collect();
    let mut objects: Vec<Item> = at.iter().map(|&i| items[i].clone()).collect();
    objects.sort_by_key(key);
    for (i, it) in at.into_iter().zip(objects) {
        items[i] = it;
    }
}

/// Where an image is drawn: page and box (page points), and whether it floats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageBox {
    pub page: u32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub floating: bool,
}

impl ImageBox {
    /// Rotate a page point around the picture centre. Use the negative angle
    /// to hit-test the unturned picture and its resize handles.
    pub fn turn_point(&self, x: f32, y: f32, degrees: f32) -> (f32, f32) {
        if degrees == 0.0 { return (x, y); }
        let (cx, cy) = (self.x + self.w * 0.5, self.y + self.h * 0.5);
        let (sin, cos) = degrees.to_radians().sin_cos();
        (cx + (x - cx) * cos - (y - cy) * sin, cy + (x - cx) * sin + (y - cy) * cos)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub w: f32,
    pub h: f32,
    /// The number printed on the page.
    pub number: u32,
    pub section: u32,
    /// The section's `w:orient="landscape"` flag, for Word's printer form choice.
    pub landscape: bool,
    pub margin_left: f32,
    pub margin_right: f32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    /// The body's top and bottom, which a tall header or footer pushes in from the margins.
    pub body: (f32, f32),
    /// Body coordinates run down the page, then left: (x,y) paints at (w-y,x).
    pub vertical: bool,
    /// Body items (paragraphs, tables, footnotes) in paint order.
    pub items: Vec<Item>,
    /// Header and footer items in paint order.
    pub hf_items: Vec<Item>,
    /// Front page-border items (`w:pgBorders` with default `zOrder="front"`), drawn after body.
    pub border_items: Vec<Item>,
    /// Header/footer stories shown on this page.
    pub header: Option<u32>,
    pub footer: Option<u32>,
    pub header_bottom: f32,
    pub footer_top: f32,
}

/// A body table's grid on a page, for resizing columns: page, table path, top and bottom of the
/// rows on this page, column edges (page x, left to right), points per twip of the model's grid,
/// and whether the columns run from right to left.
#[derive(Clone, Debug)]
pub struct TableBox {
    pub page: u32,
    pub path: Path,
    pub top: f32,
    pub bottom: f32,
    pub edges: Vec<f32>,
    pub scale: f32,
    pub rtl: bool,
}

impl TableBox {
    /// The columns' widths as laid out (twips), the first column's first.
    pub fn widths(&self) -> Vec<i32> {
        let mut w: Vec<i32> = self.edges.windows(2).map(|w| ((w[1] - w[0]) / self.scale.max(1e-6)).round() as i32).collect();
        if self.rtl {
            w.reverse();
        }
        w
    }
}

/// One shape part's text, laid out on the page upright and unscaled: drawn stretched by
/// `scale` and turned `rot` degrees clockwise about the part's centre `(cx, cy)`.
#[derive(Clone, Debug)]
pub struct ShapeText {
    pub items: Vec<Item>,
    pub cx: f32,
    pub cy: f32,
    pub rot: f32,
    pub scale: [f32; 2],
    /// Cut off at the shape's box (a turned table cell's text).
    pub clip: bool,
    /// Where on the page it's cut off at the bottom: the text box's inset (measured in Word).
    pub bottom: Option<f32>,
    /// The left, top, right and bottom of the empty picture Word's PDF has behind it.
    pub backdrop: Option<[f32; 4]>,
    /// Where turned text, oversized inline pictures or wide tables are cut off at the sides.
    pub sides: Option<[f32; 2]>,
}

impl ShapeText {
    /// The part of the page it shows in, in a shape's box (left, top, width, height).
    pub fn window(&self, [x, y, w, h]: [f32; 4]) -> Option<[f32; 4]> {
        // Ordinary text may stick out of the sides.
        let above = |b: f32| [x - 2000.0, b - 4000.0, w + 4000.0, 4000.0];
        if self.clip {
            return Some([x, y, w, h]);
        }
        if let Some([l, r]) = self.sides {
            return Some([l, y - 2000.0, r - l, self.bottom.unwrap_or(y + h + 2000.0) - y + 2000.0]);
        }
        self.bottom.map(above)
    }

    /// Whether it's drawn as laid out.
    pub fn upright(&self) -> bool {
        self.rot.rem_euclid(360.0).abs() < 0.01 && self.scale == [1.0, 1.0]
    }
}

/// The pieces a border segment is drawn as: one for solid lines, dots or dashes along its long
/// side for dotted and dashed ones.
pub fn dashes(x: f32, y: f32, w: f32, h: f32, style: BorderStyle) -> Vec<(f32, f32, f32, f32)> {
    let (len, t) = if w >= h { (w, h) } else { (h, w) };
    let (on, off) = match style.drawn() {
        BorderStyle::Dotted => (t, t),
        BorderStyle::Dashed => (t * 3.0, t),
        _ => return vec![(x, y, w, h)],
    };
    let (on, off) = (on.max(0.5), off.max(0.5));
    let mut out = Vec::new();
    let mut p = 0.0;
    while p < len - 0.01 && out.len() < 4000 {
        let l = on.min(len - p);
        out.push(if w >= h { (x + p, y, l, h) } else { (x, y + p, w, l) });
        p += on + off;
    }
    out
}

/// Character border boxes (`w:bdr`) on line `li`: runs of adjacent fragments with the same
/// border merge into one box, which leaves out spaces ending the line. Each is `(x, w, top, bottom,
/// border)`, the area the lines go around, with `x` column-relative and `top`/`bottom` relative to
/// the baseline (negative = above).
pub fn char_border_boxes(pl: &ParaLayout, li: usize) -> Vec<(f32, f32, f32, f32, Border)> {
    border_boxes(pl, li).into_iter().map(|(b, _)| b).collect()
}

fn border_boxes(pl: &ParaLayout, li: usize) -> Vec<((f32, f32, f32, f32, Border), bool)> {
    let sh = &pl.shaped;
    let cl = &sh.clusters;
    let mut out: Vec<((f32, f32, f32, f32, Border), bool)> = Vec::new();
    let mut last: Option<&Frag> = None;
    // A list label's box takes in the room up to the text, and the text's if it has the same border.
    let label = pl.label.as_ref().filter(|_| li == pl.lead).map(|(l, _)| l);
    let mut joined = None;
    if let Some(l) = label
        && let Some(b) = l.style.border
        && let Some((x, w)) = label_span(pl)
    {
        let pad = shape::border_space(b);
        let line = l.room - pad;
        out.push(((x + line, w - 2.0 * line, -l.bounds.0 - pad, l.bounds.1 + pad, b), l.style.border_shadow));
        joined = Some(&l.style);
    }
    for f in pl.frags.iter().filter(|f| f.line as usize == li) {
        let st = &sh.styles[f.style as usize];
        let Some(b) = st.border else {
            (last, joined) = (None, None);
            continue;
        };
        let Some(w) = inked_width(pl, f) else { continue };
        let pad = shape::border_space(b);
        let of = &cl[cl.partition_point(|c| c.end <= f.bytes.start)..cl.partition_point(|c| c.start < f.bytes.end)];
        let top = -of.iter().map(|c| c.ascent).fold(f32::MIN, f32::max) - pad;
        let bottom = of.iter().map(|c| c.descent).fold(f32::MIN, f32::max) + pad;
        match out.last_mut() {
            Some((o, _)) if last.is_some_and(|l| l.bytes.end >= f.bytes.start && sh.styles[l.style as usize].same_box(st)) || last.is_none() && joined.is_some_and(|l| l.same_box(st)) => {
                let end = (o.0 + o.1).max(f.x + w + pad);
                o.0 = o.0.min(f.x - pad);
                o.1 = end - o.0;
                o.2 = o.2.min(top);
                o.3 = o.3.max(bottom);
            }
            _ => {
                // The box of text opening with a space stays inside the text's height (measured in Word).
                let inside = if of.first().is_some_and(|c| c.kind == Kind::Space) { st.border_room() } else { 0.0 };
                out.push(((f.x - pad, w + 2.0 * pad, top + inside, bottom - inside, b), st.border_shadow))
            }
        }
        last = Some(f);
    }
    out
}

/// The strokes of each character border box on line `li` as `(x, y, w, h, colour, style)`
/// rectangles, `x` column-relative and `y` relative to the baseline, for renderers to dash/fill.
pub fn char_border_edges(pl: &ParaLayout, li: usize) -> Vec<(f32, f32, f32, f32, Rgb, BorderStyle)> {
    let mut out = Vec::new();
    for ((x, w, top, bottom, b), shadow) in border_boxes(pl, li) {
        let b = b.off_page();
        let c = b.color.rgb().unwrap_or(Rgb::BLACK);
        // The left and top sides' strokes run from the outside in, the right and bottom ones in the
        // same order from the inside out (measured in Word): one box, or two inside each other.
        let ([a, gap, z], style) = match table::compound(b) {
            Some(parts) => (parts, BorderStyle::Single),
            None => ([b.width_pt(), 0.0, 0.0], b.style),
        };
        let total = a + gap + z;
        // How far each box reaches past the area, and its strokes left and top, right and bottom.
        let boxes = match table::relief(b) {
            Some([c0, c1, c2]) => vec![(total, total, a, z, c0, c2), (gap + z, a + gap, gap, gap, c1, c1), (z, a, z, a, c2, c0)],
            None if z > 0.0 => vec![(total, total, a, z, c, c), (z, a, z, a, c, c)],
            None => vec![(a, a, a, a, c, c)],
        };
        for (lt, rb, t0, t1, c0, c1) in boxes {
            let (x0, y0, x1, y1) = (x - lt, top - lt, x + w + rb, bottom + rb);
            out.push((x0, y0, x1 - x0, t0, c0, style));
            out.push((x0, y1 - t1, x1 - x0, t1, c1, style));
            out.push((x0, y0, t0, y1 - y0, c0, style));
            out.push((x1 - t1, y0, t1, y1 - y0, c1, style));
        }
        if shadow {
            // Black, right of the box from its top line down and below it from its left line on.
            let t = b.width_pt();
            let (x1, y1) = (x + w + total, bottom + total);
            out.push((x1, top, t, y1 + t - top, Rgb::BLACK, BorderStyle::Single));
            out.push((x, y1, x1 - x, t, Rgb::BLACK, BorderStyle::Single));
        }
    }
    out
}

/// The width of `f` without spaces ending its line; `None` when it has only those.
fn inked_width(pl: &ParaLayout, f: &Frag) -> Option<f32> {
    let line = pl.lines.get(f.line as usize)?;
    let cl = &pl.shaped.clusters;
    let last = line.clusters.clone().rev().find(|&k| matches!(cl[k as usize].kind, Kind::Text | Kind::Tab | Kind::Object(_)))? as usize;
    if f.bytes.start >= cl[last].end {
        return None;
    }
    Some(if f.bytes.end > cl[last].end { pl.xs[last] + pl.advs[last] - f.x } else { f.w })
}

/// The box `(x, y, w, h)` a highlighted or shaded fragment fills, x relative to the column and y to
/// the baseline: as tall as the line's text whatever its own size, without the extra of
/// proportional or at-least line spacing, and not under spaces ending the line (measured in Word).
pub fn highlight_box(pl: &ParaLayout, f: &Frag) -> Option<(f32, f32, f32, f32)> {
    let w = inked_width(pl, f)?;
    let (y, h) = shaded_height(pl, f.line as usize, &pl.shaped.styles[f.style as usize])?;
    Some((f.x, y, w, h))
}

/// The box a list label's highlight or shading fills, from the label to the text after it.
pub fn label_box(pl: &ParaLayout) -> Option<(f32, f32, f32, f32)> {
    let (label, _) = pl.label.as_ref()?;
    let (x, w) = label_span(pl)?;
    let (y, h) = shaded_height(pl, pl.lead, &label.style)?;
    Some((x, y, w, h))
}

/// Where a list label is struck through `(x, w)`: up to the text when that is too (measured in Word).
pub fn label_strike(pl: &ParaLayout) -> Option<(f32, f32)> {
    let (label, x) = pl.label.as_ref()?;
    let st = &label.style;
    let same = |f: &&Frag| {
        let t = &pl.shaped.styles[f.style as usize];
        (t.strike, t.dstrike) == (st.strike, st.dstrike)
    };
    pl.frags.iter().find(|f| f.line as usize == pl.lead).filter(same).and_then(|_| label_span(pl)).or(Some((*x, label.width)))
}

/// Where a list label and the tab or space after it are, relative to the column.
fn label_span(pl: &ParaLayout) -> Option<(f32, f32)> {
    let (label, x) = pl.label.as_ref().filter(|(l, _)| l.span > 0.0)?;
    Some((if pl.geom.bidi { x + label.width + label.room - label.span } else { x - label.room }, label.span))
}

/// The top, relative to the baseline, and height of what `st`'s highlight or shading fills on a line.
fn shaded_height(pl: &ParaLayout, li: usize, st: &DrawStyle) -> Option<(f32, f32)> {
    let line = pl.lines.get(li)?;
    let (mut above, mut below) = (line.baseline - line.gap, line.height - line.baseline);
    if !matches!(pl.geom.line, LineSpacing::Exact(_)) {
        above = above.min(line.ascent);
        below = below.min(line.descent);
    }
    // Shading leaves out the room the text's own border takes; a highlight fills it.
    if st.shaded {
        above -= st.border_room();
        below -= st.border_room();
    }
    Some((-above, above + below))
}

/// Column-relative `(x, w)` underline spans for `frag`: a single span normally, or one span per
/// non-whitespace word for `Underline::Words`.
pub fn underline_spans(pl: &ParaLayout, f: &Frag, style: Underline) -> Vec<(f32, f32)> {
    if style != Underline::Words {
        return vec![(f.x, f.w)];
    }
    let Some(line) = pl.lines.get(f.line as usize) else { return Vec::new() };
    let cl = &pl.shaped.clusters;
    let mut out = Vec::new();
    let mut cur: Option<(f32, f32)> = None;
    for k in line.clusters.clone() {
        let c = &cl[k as usize];
        if c.end <= f.bytes.start || c.start >= f.bytes.end {
            continue;
        }
        if c.kind == Kind::Space {
            if let Some((a, b)) = cur.take() {
                out.push((a, b - a));
            }
            continue;
        }
        let x0 = pl.xs[k as usize];
        let x1 = x0 + pl.advs[k as usize];
        match &mut cur {
            Some((_, b)) => *b = x1,
            None => cur = Some((x0, x1)),
        }
    }
    if let Some((a, b)) = cur {
        out.push((a, b - a));
    }
    out
}

/// A mark over or under a letter, around the middle of the letter's baseline: a closed outline,
/// filled, or stroked at a width.
pub struct EmphasisMark {
    pub points: Vec<[f32; 2]>,
    pub stroke: Option<f32>,
}

/// The emphasis marks of a fragment's letters (spaces have none), from the paragraph's left edge
/// and the line's baseline. Their places and sizes are those of the characters Word draws.
pub fn emphasis_marks(pl: &ParaLayout, f: &Frag) -> Vec<EmphasisMark> {
    /// The ideographic comma, in ems from the middle of the letter.
    const COMMA: [[f32; 2]; 15] = [[-0.077, 1.140], [-0.056, 1.140], [-0.004, 1.123], [0.058, 1.082], [0.110, 1.032], [0.142, 0.987], [0.145, 0.954], [0.131, 0.923], [0.107, 0.913], [0.083, 0.923], [0.069, 0.943], [0.048, 0.987], [0.013, 1.042], [-0.029, 1.089], [-0.073, 1.130]];
    let st = &pl.shaped.styles[f.style as usize];
    // Height over the baseline, radius and stroke of round marks, in ems.
    let (y, r, stroke) = match st.emphasis {
        quire_model::Emphasis::None => return Vec::new(),
        quire_model::Emphasis::Dot => (1.072, 0.057, None),
        quire_model::Emphasis::Circle if st.high_circles => (1.067, 0.076, Some(0.043)),
        quire_model::Emphasis::Circle => (0.944, 0.078, Some(0.03)),
        quire_model::Emphasis::UnderDot => (-0.31, 0.065, None),
        quire_model::Emphasis::Comma => (0.0, 0.0, None),
    };
    let shape: Vec<[f32; 2]> = if st.emphasis == quire_model::Emphasis::Comma {
        COMMA.into()
    } else {
        (0..24).map(|i| (i as f32 * std::f32::consts::TAU / 24.0).sin_cos()).map(|(sin, cos)| [r * cos, y + r * sin]).collect()
    };
    let Some(line) = pl.lines.get(f.line as usize) else { return Vec::new() };
    let letters = line.clusters.clone().map(|k| k as usize).filter(|&k| {
        let c = &pl.shaped.clusters[k];
        c.kind == Kind::Text && c.start >= f.bytes.start && c.end <= f.bytes.end && c.adv > 0.0
    });
    letters
        .map(|k| {
            let x = pl.xs[k] + pl.advs[k] / 2.0;
            EmphasisMark { points: shape.iter().map(|p| [x + p[0] * st.size * st.scale_x, -st.shift - p[1] * st.size]).collect(), stroke: stroke.map(|w| w * st.size) }
        })
        .collect()
}

/// Points of a wavy underline along `[x, x + w]` centred vertically on `y`.
pub fn wave_points(x: f32, y: f32, w: f32, amp: f32, half_period: f32) -> Vec<[f32; 2]> {
    let step = half_period.max(1.2);
    let mut pts = Vec::new();
    let mut px = 0.0f32;
    let mut sign = -1.0f32;
    pts.push([x, y]);
    while px + step < w && pts.len() < 4000 {
        px += step;
        pts.push([x + px, y + sign * amp]);
        sign = -sign;
    }
    if px < w {
        pts.push([x + w, y]);
    }
    pts
}

/// Unsplit body row dimensions in points, before repeating headers or paging.
#[derive(Clone, Copy)]
pub struct RowSize {
    pub height: f32,
    pub natural: f32,
    /// Room added to an at-least height for borders and cell margins.
    pub inset: f32,
}

#[derive(Default)]
pub struct DocLayout {
    pub table_rows: FxHashMap<Path, Vec<RowSize>>,
    /// Body tables' grids, per page they're on.
    pub tables: Vec<TableBox>,
    pub pages: Vec<Page>,
    /// Where each paragraph landed: `(page, index into items or hf_items, is_hf)`.
    pub index: FxHashMap<(Story, Path), Vec<(u32, u32, bool)>>,
    /// Page of each heading paragraph (for the outline and table of contents).
    pub heading_pages: FxHashMap<Path, u32>,
    /// False when laid out incrementally with a page budget (`Engine::layout_upto`) and more pages remain.
    pub complete: bool,
}

impl DocLayout {
    pub fn place(&self, page: u32, idx: u32, hf: bool) -> Option<&ParaPlace> {
        let p = self.pages.get(page as usize)?;
        let items = if hf { &p.hf_items } else { &p.items };
        match items.get(idx as usize)? {
            Item::Para(pp) => Some(pp),
            _ => None,
        }
    }

    /// The placement showing byte `off` of a paragraph, and the line in it. `prefer_page` picks
    /// among repeated header/footer placements.
    pub fn locate(&self, pos: &Pos, prefer_page: Option<u32>) -> Option<(u32, &ParaPlace, usize)> {
        let list = self.index.get(&(pos.story, pos.path.clone()))?;
        let mut fallback = None;
        for &(page, idx, hf) in list {
            let pp = self.place(page, idx, hf)?;
            let li = pp.layout.line_of(pp.layout_offset(pos));
            if (pp.lines.start as usize..pp.lines.end as usize).contains(&li) {
                if hf && let Some(want) = prefer_page
                    && want != page
                {
                    fallback.get_or_insert((page, pp, li));
                    continue;
                }
                return Some((page, pp, li));
            }
        }
        fallback
    }

    /// Caret rectangle `(page, x, y, h)` for `pos`.
    pub fn caret(&self, pos: &Pos, prefer_page: Option<u32>) -> Option<(u32, f32, f32, f32)> {
        let (page, pp, li) = self.locate(pos, prefer_page)?;
        let l = &pp.layout.lines[li];
        let p = &self.pages[page as usize];
        let turned = p.vertical && pos.story == Story::Body;
        let x = pp.caret_x(li, pp.layout_offset(pos), turned);
        let top = pp.line_top(li);
        // The caret spans the text's ascent and descent, not the extra line spacing.
        let baseline = if turned { top + l.baseline } else { pp.baseline(li) };
        let y = top.max(baseline - l.ascent);
        let h = l.ascent + l.descent;
        if turned {
            return Some((page, p.w - y - h, x, h));
        }
        Some((page, x, y, h))
    }

    /// The position at page point `(x, y)`, searching body items (or header/footer items).
    pub fn hit(&self, page: u32, x: f32, y: f32, in_hf: bool) -> Option<Pos> {
        let p = self.pages.get(page as usize)?;
        let (x, y) = if p.vertical && !in_hf { (y, p.w - x) } else { (x, y) };
        let items = if in_hf { &p.hf_items } else { &p.items };
        // The paragraph whose line band contains y, preferring one whose x range contains x
        // (table cells sit side by side).
        let mut best: Option<(&ParaPlace, usize, f32)> = None;
        for it in items {
            let Item::Para(pp) = it else { continue };
            for li in pp.lines.clone() {
                let li = li as usize;
                let top = pp.line_top(li);
                let h = pp.layout.lines[li].height;
                let dy = if y < top { top - y } else if y > top + h { y - top - h } else { 0.0 };
                let w = pp.layout.width;
                let dx = if x < pp.x { pp.x - x } else if x > pp.x + w { x - pp.x - w } else { 0.0 };
                let d = dy * 4.0 + dx;
                if best.is_none_or(|(_, _, bd)| d < bd) {
                    best = Some((pp, li, d));
                }
            }
        }
        let (pp, li, _) = best?;
        let off = pp.hit(li, x, p.vertical && !in_hf);
        Some(pp.source_pos(off))
    }

    /// The image whose object character is at `pos` (its `OBJ` byte), where it's drawn.
    pub fn image_box(&self, pos: &Pos, prefer_page: Option<u32>) -> Option<ImageBox> {
        // Floating images are page items carrying their source.
        for (pi, p) in self.pages.iter().enumerate() {
            for it in p.items.iter().chain(p.hf_items.iter()) {
                if let Item::Image { x, y, w, h, src: Some(s), .. } = it
                    && s == pos
                    && prefer_page.is_none_or(|pp| pp == pi as u32 || matches!(pos.story, Story::Body))
                {
                    return Some(ImageBox { page: pi as u32, x: *x, y: *y, w: *w, h: *h, floating: true });
                }
            }
        }
        let (page, pp, li) = self.locate(pos, prefer_page)?;
        let sh = &pp.layout.shaped;
        let k = sh.text[..pp.layout_offset(pos).min(sh.text.len())].matches(OBJ).count();
        let o = pp.layout.objs.iter().find(|o| o.index as usize == k && o.line as usize == li).or_else(|| pp.layout.objs.iter().find(|o| o.index as usize == k))?;
        let Some(shape::ObjBox::Image { h, dx, dy, dw, dh, floating: false, .. }) = sh.objects.get(k) else { return None };
        let l = &pp.layout.lines[o.line as usize];
        let baseline = pp.line_top(o.line as usize) + l.pic_baseline.unwrap_or(l.baseline) - o.rise;
        Some(ImageBox { page, x: pp.x + o.x + dx, y: baseline - h + dy, w: *dw, h: *dh, floating: false })
    }

    /// The image under page point `(x, y)`: its object position and box. Floating images on top
    /// win over inline ones.
    pub fn image_at(&self, page: u32, x: f32, y: f32, in_hf: bool) -> Option<(Pos, ImageBox)> {
        let p = self.pages.get(page as usize)?;
        let items = if in_hf { &p.hf_items } else { &p.items };
        let inside = |b: ImageBox, angle: f32| {
            let (x, y) = b.turn_point(x, y, -angle);
            x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h
        };
        for it in items.iter().rev() {
            if let Item::Image { x, y, w, h, src: Some(s), adjust, .. } = it {
                let b = ImageBox { page, x: *x, y: *y, w: *w, h: *h, floating: true };
                if inside(b, adjust.rot) {
                    return Some((s.clone(), b));
                }
            }
        }
        for it in items {
            let Item::Para(pp) = it else { continue };
            for o in &pp.layout.objs {
                if !pp.lines.contains(&o.line) {
                    continue;
                }
                let Some(shape::ObjBox::Image { adjust, .. }) = pp.layout.shaped.objects.get(o.index as usize) else { continue };
                let Some(([x, y, w, h], _)) = pp.inline_picture(o) else { continue };
                let b = ImageBox { page, x, y, w, h, floating: false };
                if inside(b, adjust.rot) {
                    let off = pp.layout.shaped.text.match_indices(OBJ).nth(o.index as usize)?.0;
                    return Some((pp.source_pos(off), b));
                }
            }
        }
        None
    }

    /// The shape/text box at page point `(x, y)`, if any: its object position and hit part index.
    pub fn shape_at(&self, page: u32, x: f32, y: f32, in_hf: bool) -> Option<(Pos, usize)> {
        let p = self.pages.get(page as usize)?;
        let items = if in_hf { &p.hf_items } else { &p.items };
        for it in items.iter().rev() {
            if let Item::Shape { x: sx, y: sy, w, h, drawing, src: Some(src), .. } = it
                && x >= *sx && x <= *sx + *w && y >= *sy && y <= *sy + *h
            {
                let hit = drawing
                    .parts
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, pt)| {
                        let [rx, ry, rw, rh] = pt.rect;
                        let (px, py, pw, ph) = (*sx + rx * *w, *sy + ry * *h, rw * *w, rh * *h);
                        x >= px && x <= px + pw && y >= py && y <= py + ph && !pt.text.is_empty()
                    })
                    .or_else(|| drawing.parts.iter().enumerate().find(|(_, pt)| !pt.text.is_empty()))
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                return Some((src.clone(), hit));
            }
        }
        None
    }

    /// The placed bounding box of the shape at `pos`, if visible on any page.
    pub fn shape_box(&self, pos: &Pos, prefer_page: Option<u32>) -> Option<ImageBox> {
        for (pi, p) in self.pages.iter().enumerate() {
            for it in p.items.iter().chain(p.hf_items.iter()) {
                if let Item::Shape { x, y, w, h, drawing, src: Some(s), .. } = it
                    && s == pos
                    && prefer_page.is_none_or(|pp| pp == pi as u32 || matches!(pos.story, Story::Body))
                {
                    return Some(ImageBox {
                        page: pi as u32,
                        x: *x,
                        y: *y,
                        w: *w,
                        h: *h,
                        floating: drawing.anchor.is_some(),
                    });
                }
            }
        }
        None
    }

    /// Selection highlight rectangles `(page, x, y, w, h)` between two positions in one story.
    pub fn selection_rects(&self, doc: &Document, a: &Pos, b: &Pos) -> Vec<(u32, f32, f32, f32, f32)> {
        let mut out = Vec::new();
        if a.story != b.story {
            return out;
        }
        for path in doc.paras_in(a, b) {
            let Some(list) = self.index.get(&(a.story, path.clone())) else { continue };
            let Some(para) = doc.para(a.story, &path) else { continue };
            let s = if path == a.path { a.off() } else { 0 };
            let e = if path == b.path { b.off() } else { para.len() + 1 };
            for &(page, idx, hf) in list {
                let Some(pp) = self.place(page, idx, hf) else { continue };
                let p = &self.pages[page as usize];
                let rect = |x, y, w, h| if p.vertical && !hf {
                    (page, p.w - y - h, x, h, w)
                } else {
                    (page, x, y, w, h)
                };
                for li in pp.lines.clone() {
                    let li = li as usize;
                    let l = &pp.layout.lines[li];
                    let (ls, le) = (l.bytes.start as usize, l.bytes.end as usize);
                    let last_line = li + 1 == pp.layout.lines.len();
                    if e <= ls && !(e == ls && ls == le) && !(s == e) {
                        continue;
                    }
                    if s > le || (s == le && !last_line && le > ls) {
                        continue;
                    }
                    let cl = &pp.layout.shaped.clusters;
                    let turned = p.vertical && !hf;
                    let caret = |off| pp.caret_x(li, off, turned);
                    let mut segs: Vec<(f32, f32)> = Vec::new();
                    for k in l.clusters.clone() {
                        let c = &cl[k as usize];
                        if c.end as usize <= s || c.start as usize >= e {
                            continue;
                        }
                        let [cx0, cx1] = pp.span(li, k as usize, turned);
                        if let Some(last) = segs.last_mut()
                            && (cx0 - last.1).abs() <= 2.0
                        {
                            last.1 = last.1.max(cx1);
                        } else if let Some(last) = segs.last_mut()
                            && (cx1 - last.0).abs() <= 2.0
                        {
                            last.0 = last.0.min(cx0);
                        } else {
                            segs.push((cx0, cx1));
                        }
                    }
                    if segs.len() > 1 || !segs.is_empty() && l.clusters.clone().any(|k| cl[k as usize].is_rtl()) {
                        if e > le && (last_line || l.bytes.end as usize >= para.len())
                            && let Some(last) = segs.last_mut()
                        {
                            last.1 += 4.0;
                        }
                        for (a, b) in segs {
                            if b > a {
                                out.push(rect(a, pp.line_top(li), b - a, l.height));
                            }
                        }
                        continue;
                    }
                    // Printed letters start and end the line where they are, others where it was laid out.
                    let placed = |k: Option<u32>| !turned && k.is_some_and(|k| pp.layout.printed(li).is_placed(k as usize..k as usize + 1));
                    let mut ends = l.clusters.clone().rev().filter(|&k| !matches!(cl[k as usize].kind, Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak));
                    let x0 = if s > ls { caret(s) } else if placed(l.clusters.clone().next()) { caret(ls) } else { caret(ls).min(pp.x + l.left) };
                    let mut x1 = if e <= le { caret(e) } else if placed(ends.next()) && !l.hyphen { caret(le) } else { caret(le).max(pp.x + l.right) };
                    // Selected line ends (paragraph marks) show a small extra block.
                    if e > le && (last_line || l.bytes.end as usize >= para.len()) {
                        x1 += 4.0;
                    }
                    if x1 > x0 {
                        out.push(rect(x0, pp.line_top(li), x1 - x0, l.height));
                    }
                }
            }
        }
        out
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct ShapeKey {
    rev: u64,
    styles: u64,
    vertical: bool,
    upright: bool,
    ink: Rgb,
    in_cell: bool,
    page_info: u64,
    note_labels: u64,
    field_state: u64,
}

/// The formatting of the default paragraph style's text.
fn normal_chars(doc: &Document) -> CharProps {
    let normal = doc.styles.default_of(StyleKind::Paragraph).map(|s| &*s.id);
    doc.styles.resolve_char(normal, &CharProps::default())
}

/// The properties of `para` with its indents in twips; the document's grid makes each character
/// `char_space` points wider, for those in characters too.
pub(crate) fn para_props(doc: &Document, para: &Paragraph, char_space: f32, line_pitch: units::Twips) -> ParaProps {
    let mut props = doc.styles.resolve_para(&para.props, &doc.numbering);
    if line_pitch > 0 {
        props.space_from_lines(line_pitch);
    }
    if props.has_char_indents() {
        let first = para.runs.first().map_or(&para.mark, |r| &r.props);
        let own = doc.styles.resolve_char(doc.styles.para_style_id(&para.props), first);
        // Scaled text and letter spacing count too, as for a full-width letter (measured in Word).
        let times = if doc.settings.balance_double_byte { 2.0 } else { 1.0 };
        let wide = |c: &CharProps| c.size.unwrap_or(20) as f32 * 10.0 * c.scale.unwrap_or(100) as f32 / 100.0 + c.spacing.unwrap_or(0) as f32 * times + char_space * 20.0;
        props.resolve_char_indents(wide(&normal_chars(doc)), wide(&own));
    }
    props
}

/// Active vertical line grid (`w:docGrid`, `word-pages.md` Part 3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineGrid {
    #[default]
    None,
    /// Active vertical grid with missing/0 `w:linePitch`: snaps each line to its natural dot height.
    Natural,
    /// Active vertical grid with positive `w:linePitch` in twips.
    Pitch(units::Twips),
}

/// Section document grid settings (`w:docGrid`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DocGrid {
    /// Active vertical line grid.
    pub line: LineGrid,
    /// Active `w:linePitch` in twips for `beforeLines`/`afterLines` (0 = use 240-twip default).
    pub pitch: units::Twips,
    /// Extra horizontal character spacing (`w:charSpace / 4096`) for `linesAndChars`.
    pub char_space: f32,
    /// Horizontal character grid pitch (`Normal` font size + `char_space`) for `linesAndChars`; 0 = none.
    pub char_pitch: f32,
}

impl DocGrid {
    pub(crate) fn for_section(doc: &Document, sect: &Section) -> Self {
        let (line, pitch) = match sect.line_grid() {
            Some(Some(tw)) => (LineGrid::Pitch(tw), tw),
            Some(None) => (LineGrid::Natural, 0),
            None => (LineGrid::None, 0),
        };
        let (char_space, char_pitch) = match sect.char_grid_space() {
            Some(cs) => {
                (cs, (normal_chars(doc).size.unwrap_or(20) as f32 / 2.0 + cs).max(0.0))
            }
            None => (0.0, 0.0),
        };
        Self { line, pitch, char_space, char_pitch }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BreakKey {
    shape: ShapeKey,
    width: u32,
    decimal_room: u32,
    label: u64,
    bands: u64,
    grid_line: LineGrid,
    grid: [u32; 3],
    div_edges: Option<divs::Edges>,
}

/// The layout engine. Keep one per document window; it caches across edits.
pub struct Engine {
    /// Temporary paragraph revision and original blocks for a style separator chain.
    joined: Option<(u64, Vec<Block>)>,
    pub shaper: Shaper,
    shaped: FxHashMap<ShapeKey, (Arc<Shaped>, u32)>,
    broken: FxHashMap<BreakKey, (Arc<ParaLayout>, u32)>,
    fn_labels: FxHashMap<u32, Arc<str>>,
    en_labels: FxHashMap<u32, Arc<str>>,
    note_labels_hash: u64,
    pub(crate) field_state: fields::FieldState,
    generation: u32,
    /// Paragraphs (re)shaped during the last layout, for profiling.
    pub last_shaped: usize,
    /// Laying out a table: Word ignores page and column breaks inside cells.
    pub(crate) in_cell: bool,
    /// Additional room for a legacy cell's implicit decimal stop.
    pub(crate) decimal_room: f32,
    /// Laying out text turned to run upwards, whose lines' shading starts at their text.
    pub(crate) shade_from_text: bool,
    /// The innermost table around what is being laid out has fixed column widths.
    pub(crate) fixed_columns: bool,
    /// Collects the objects in the row being laid out that are placed on the page, not in their
    /// cell, for a table that has text around it.
    pub(crate) outside: Option<Vec<flow::Outside>>,
    /// The rows of the tables in the cell being laid out.
    pub(crate) inner: Vec<table::InnerRow>,
    /// The cell about to be laid out leaves out its last paragraph's mark (`w:hideMark`).
    pub(crate) hide_mark: bool,
    /// Width of the page's column around what is being laid out, whatever cell or box it's in.
    pub(crate) column: f32,
    pub(crate) chains: Arc<linked::Chains>,
    div_edges: FxHashMap<u64, divs::Edges>,
    /// In-line drawings with their text boxes fitted to their text, by paragraph revision,
    /// object place and styles revision.
    fitted: FxHashMap<(u64, usize, u64), Option<Arc<Drawing>>>,
    /// The page whose header or footer is being laid out, for the fields in its text boxes: its
    /// number, the number of pages and its chapter as text, and the rest.
    pub(crate) printed: Option<([String; 3], fields::PageInfo<'static>)>,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Engine {
        Self::with_shaper(Shaper::new())
    }

    /// Paginate a snapshot on a worker. Keep the partial layout's immutable
    /// paragraphs and fonts warm, with independent shaping buffers and caches.
    pub fn for_background_layout(&self) -> Engine {
        let mut shaper = Shaper::with_fonts(self.shaper.fonts.clone());
        shaper.wp_line_height = self.shaper.wp_line_height;
        shaper.no_leading = self.shaper.no_leading;
        Engine {
            generation: self.generation,
            shaped: self.shaped.clone(),
            broken: self.broken.clone(),
            ..Self::with_shaper(shaper)
        }
    }

    fn with_shaper(shaper: Shaper) -> Engine {
        Engine {
            chains: Default::default(),
            div_edges: FxHashMap::default(),
            fitted: FxHashMap::default(),
            printed: None,
            joined: None,
            shaper,
            shaped: FxHashMap::default(),
            broken: FxHashMap::default(),
            fn_labels: FxHashMap::default(),
            en_labels: FxHashMap::default(),
            note_labels_hash: 0,
            field_state: fields::FieldState::default(),
            generation: 0,
            last_shaped: 0,
            in_cell: false,
            decimal_room: 0.0,
            shade_from_text: false,
            fixed_columns: false,
            outside: None,
            inner: Vec::new(),
            hide_mark: false,
            column: 0.0,
        }
    }

    /// Drops cached paragraph layouts while keeping the initialized font system warm.
    pub fn clear_cache(&mut self) {
        self.shaped.clear();
        self.broken.clear();
        self.fitted.clear();
        self.fn_labels.clear();
        self.en_labels.clear();
        self.note_labels_hash = 0;
        self.field_state.clear();
        self.generation = 0;
        self.last_shaped = 0;
    }

    /// An in-line drawing with its text boxes fitted to their text, cached by the paragraph
    /// holding it; `None` when nothing is fitted or nothing changes.
    pub(crate) fn fitted_drawing(&mut self, doc: &Document, rev: u64, index: usize, d: &Arc<Drawing>) -> Option<Arc<Drawing>> {
        if d.anchor.is_some() || !d.parts.iter().any(|p| p.effects.auto_fit_height) {
            return None;
        }
        let key = (rev, index, doc.styles_rev);
        match self.fitted.get(&key) {
            Some(f) => f.clone(),
            None => {
                let f = flow::fitted_inline(self, doc, d);
                self.fitted.insert(key, f.clone());
                f
            }
        }
    }

    /// Lays out a paragraph at `width`, using caches.
    pub(crate) fn para_layout(
        &mut self,
        doc: &Document,
        para: &Paragraph,
        width: f32,
        label: Option<Label>,
        page_info: Option<&fields::PageInfo>,
    ) -> Arc<ParaLayout> {
        self.para_layout_wrapped(doc, para, width, label, page_info, &[])
    }

    /// The position of byte `off` of `para`, placed at `path`, in the paragraph it comes from.
    fn source_pos(&self, para: &Paragraph, story: Story, path: &Path, mut off: usize) -> Pos {
        let mut path = path.clone();
        if let Some((_, blocks)) = self.joined.as_ref().filter(|j| j.0 == para.rev) {
            for p in blocks[..blocks.len() - 1].iter().filter_map(Block::as_para) {
                if off < p.text.len() {
                    break;
                }
                off -= p.text.len();
                *path.last_mut().unwrap() += 1;
            }
        }
        Pos { story, path, offset: off as u32 }
    }

    /// `para_layout` with text wrapping around floating objects (`bands`, paragraph-relative).
    pub(crate) fn para_layout_wrapped(
        &mut self,
        doc: &Document,
        para: &Paragraph,
        width: f32,
        label: Option<Label>,
        page_info: Option<&fields::PageInfo>,
        bands: &[para::Band],
    ) -> Arc<ParaLayout> {
        self.para_layout_grid(doc, para, width, label, page_info, bands, DocGrid::default())
    }

    /// `para_layout_wrapped` on a section's document grid (`w:docGrid`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn para_layout_grid(
        &mut self,
        doc: &Document,
        para: &Paragraph,
        width: f32,
        label: Option<Label>,
        page_info: Option<&fields::PageInfo>,
        bands: &[para::Band],
        grid: DocGrid,
    ) -> Arc<ParaLayout> {
        self.para_layout_bands(doc, para, width, label, page_info, bands, grid, [0.0; 2])
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn para_layout_bands(
        &mut self,
        doc: &Document,
        para: &Paragraph,
        width: f32,
        label: Option<Label>,
        page_info: Option<&fields::PageInfo>,
        bands: &[para::Band],
        grid: DocGrid,
        wrap_room: [f32; 2],
    ) -> Arc<ParaLayout> {
        // An in-line drawing whose text boxes are fitted to their text (`a:spAutoFit`) is laid
        // out at the height Word gives it, so its line and what follows move with it.
        let fitted_para;
        let para = if self.joined.as_ref().is_none_or(|(rev, _)| *rev != para.rev)
            && para.objects.iter().any(|o| matches!(o, Inline::Shape(d) if d.anchor.is_none() && d.parts.iter().any(|p| p.effects.auto_fit_height)))
        {
            let mut p = para.clone();
            let mut changed = false;
            for (k, obj) in p.objects.iter_mut().enumerate() {
                let Inline::Shape(d) = obj else { continue };
                if let Some(f) = self.fitted_drawing(doc, para.rev, k, &d.clone()) {
                    *d = f;
                    changed = true;
                }
            }
            if changed {
                p.rev ^= 0x9e37_79b9_7f4a_7c15;
                fitted_para = p;
                &fitted_para
            } else {
                para
            }
        } else {
            para
        };
        // Only paragraphs with fields depend on page_info/field_state; only note-ref paragraphs depend on note labels.
        let has_any_field = para.objects.iter().any(|o| matches!(o, Inline::Field(_)));
        let printed = if has_any_field && page_info.is_none() { self.printed.clone() } else { None };
        let printed = printed.as_ref().map(|([page, num_pages, chapter], info)| fields::PageInfo { page, num_pages, chapter, ..*info });
        let page_info = page_info.or(printed.as_ref());
        let page_hash = if has_any_field {
            page_info.map_or(0, fields::PageInfo::hash_value)
        } else {
            0
        };
        let has_notes = para.objects.iter().any(|o| matches!(o, Inline::FootnoteRef(_) | Inline::EndnoteRef(_)));
        let skey = ShapeKey {
            rev: para.rev,
            styles: doc.styles_rev,
            vertical: self.shaper.vertical,
            upright: self.shaper.upright,
            ink: self.shaper.ink,
            in_cell: self.in_cell,
            page_info: page_hash,
            note_labels: if has_notes { self.note_labels_hash } else { 0 },
            field_state: if has_any_field { self.field_state.hash } else { 0 },
        };
        let generation = self.generation;
        let shaped = match self.shaped.get_mut(&skey) {
            Some((s, g)) => {
                *g = generation;
                s.clone()
            }
            None => {
                self.last_shaped += 1;
                let para_style = doc.styles.para_style_id(&para.props).map(str::to_owned);
                let ink = self.shaper.ink;
                self.shaper.ink = doc.styles.resolve_para(&para.props, &doc.numbering).shading.flatten().map_or(ink, shape::ink_on);
                let mut s = self.shaper.shape(&shape::ShapeInput {
                    sources: self.joined.as_ref().filter(|(rev, _)| *rev == para.rev)
                        .map_or(&[], |(_, blocks)| blocks),
                    para,
                    para_style: para_style.as_deref(),
                    doc,
                    page_info: if has_any_field { page_info } else { None },
                    field_state: &self.field_state,
                    fn_labels: &self.fn_labels,
                    en_labels: &self.en_labels,
                });
                self.shaper.ink = ink;
                if self.in_cell {
                    for c in &mut s.clusters {
                        if matches!(c.kind, shape::Kind::PageBreak | shape::Kind::ColumnBreak) {
                            c.kind = shape::Kind::Text;
                            c.adv = 0.0;
                        }
                    }
                }
                let s = Arc::new(s);
                self.shaped.insert(skey, (s.clone(), generation));
                s
            }
        };
        let label_hash = label.as_ref().map_or(0, |l| {
            let mut h = FxHasher::default();
            l.text.hash(&mut h);
            l.width.to_bits().hash(&mut h);
            h.finish() | 1
        });
        let bands_hash = if bands.is_empty() {
            0
        } else {
            let mut h = FxHasher::default();
            for b in bands {
                ([b.top, b.bottom, b.left, b.right, b.column].map(f32::to_bits), b.side as u8, b.poly, b.frame).hash(&mut h);
            }
            wrap_room.map(f32::to_bits).hash(&mut h);
            h.finish() | 1
        };
        let div_edges = self.div_edges.get(&para.rev).copied();
        let bkey = BreakKey {
            shape: skey,
            width: width.to_bits(),
            decimal_room: self.decimal_room.to_bits(),
            label: label_hash,
            bands: bands_hash,
            grid_line: grid.line,
            grid: [grid.char_space.to_bits(), grid.char_pitch.to_bits(), grid.pitch as u32],
            div_edges,
        };
        if let Some((l, g)) = self.broken.get_mut(&bkey) {
            *g = generation;
            return l.clone();
        }
        let props = para_props(doc, para, grid.char_space, grid.pitch);
        let mut geom = ParaGeom::from_props_settings(&props, &doc.settings);
        if let Some(e) = div_edges {
            e.apply(&props, &mut geom);
        }
        geom.in_cell = self.in_cell;
        geom.decimal_room = self.decimal_room;
        // Before Word 2013 a setting keeps contextual spacing out of tables (measured in Word).
        geom.contextual &= !(geom.in_cell && geom.legacy && doc.settings.space_same_style_in_table);
        geom.east_asian = match &doc.styles.default_chars.fonts.east_asia {
            Some(FontRef::Name(f)) => metric_override::chinese_or_japanese(f),
            Some(FontRef::Theme(t)) => Some(doc.theme.font(*t)).filter(|f| !f.is_empty()).is_none_or(metric_override::chinese_or_japanese),
            None => true,
        };
        if props.snap_to_grid != Some(false) {
            geom.grid = grid.line;
        }
        geom.char_space = grid.char_space;
        geom.line_pitch = grid.pitch;
        geom.char_grid = grid.char_pitch;
        let l = Arc::new(para::break_lines_wrapped(shaped, geom, width, label, bands, &[], &[], wrap_room));
        self.broken.insert(bkey, (l.clone(), generation));
        l
    }

    /// Lays out the whole document into paginated pages.
    pub fn layout(&mut self, doc: &Document) -> DocLayout {
        self.layout_with(doc, None, None)
    }

    /// Lays out at most the first `max_pages` pages for fast first-frame rendering on huge docs.
    /// When more pages remain, `DocLayout::complete` is `false` and the already-shaped paragraphs
    /// remain warm in the cache for the subsequent full `layout()`.
    pub fn layout_upto(&mut self, doc: &Document, max_pages: usize) -> DocLayout {
        self.layout_with(doc, None, Some(max_pages.max(1)))
    }

    /// Lays out the whole document onto a single continuous pageless surface of width `width_pt`.
    pub fn layout_pageless(&mut self, doc: &Document, width_pt: f32) -> DocLayout {
        self.layout_with(doc, Some(width_pt), None)
    }

    fn layout_with(&mut self, doc: &Document, pageless_w: Option<f32>, max_pages: Option<usize>) -> DocLayout {
        if self.shaper.fonts.set_embedded(&doc.embedded_fonts) {
            self.shaper.clear_metric_cache();
            self.clear_cache();
        }
        // Line heights depend on this document setting; shaped paragraphs cached under the other
        // rule are stale.
        let old = doc.settings.no_compat_mode || doc.settings.compat_mode != 0 && doc.settings.compat_mode < 15;
        let heights = (old && doc.settings.suppress_top_spacing_wp, old && doc.settings.no_leading);
        if (self.shaper.wp_line_height, self.shaper.no_leading) != heights {
            (self.shaper.wp_line_height, self.shaper.no_leading) = heights;
            self.clear_cache();
        }
        self.generation += 1;
        self.last_shaped = 0;
        let has_each_page = self.prepare_note_labels(doc);
        self.field_state.prepare(doc);
        self.chains = Arc::new(linked::Chains::of(doc));
        self.div_edges = divs::edges(doc);
        let mut out = flow::layout_document(self, doc, pageless_w, max_pages);
        let need_pageref_pass = self.field_state.has_pageref && pageless_w.is_none();
        let need_fn_pass = has_each_page && !doc.footnotes.is_empty() && pageless_w.is_none() && self.apply_each_page_footnotes(doc, &out);
        if need_pageref_pass || need_fn_pass {
            self.generation += 1;
            out = flow::layout_document(self, doc, pageless_w, max_pages);
        }
        for page in &mut out.pages {
            stack_objects(&mut page.items);
            stack_objects(&mut page.hf_items);
        }
        // Only prune caches on full layouts so incremental passes never evict later pages.
        if max_pages.is_none() {
            let keep = self.generation.saturating_sub(2);
            self.shaped.retain(|_, (_, g)| *g >= keep);
            self.broken.retain(|_, (_, g)| *g >= keep);
        }
        out
    }

    /// Computes footnote & endnote labels honoring document settings and section-level
    /// `<w:sectPr><w:footnotePr>` / `<w:endnotePr>` overrides (`numFmt`, `numStart`, `numRestart`).
    /// Returns `true` if any section uses `NoteRestart::EachPage` for footnotes.
    fn prepare_note_labels(&mut self, doc: &Document) -> bool {
        self.fn_labels.clear();
        self.en_labels.clear();
        if doc.footnotes.is_empty() && doc.endnotes.is_empty() {
            self.note_labels_hash = 0;
            return false;
        }
        // Split body into sections (same grouping as flow::layout_document).
        let mut sections: Vec<(&[Block], &Section)> = Vec::new();
        let mut start = 0;
        for (i, b) in doc.body.iter().enumerate() {
            if let Block::Para(p) = b
                && let Some(s) = &p.section
            {
                sections.push((&doc.body[start..=i], s));
                start = i + 1;
            }
        }
        sections.push((&doc.body[start..], &doc.final_section));

        // Word ignores the document settings' note numbering: each section's own properties
        // apply, with decimal/lowerRoman, 1 and continuous as the defaults (measured in Word).
        // The sequence counts references in the document; a section's start offsets its label.
        let mut fn_seq = 0u32;
        let mut en_seq = 0u32;
        // Notes with a custom mark show it in place of a number, and take no number.
        let custom: FxHashMap<u32, Arc<str>> = doc.footnotes.iter().filter_map(|n| n.mark.clone().map(|m| (n.id, m))).collect();
        let mut any_each_page = false;

        fn collect_refs(blocks: &[Block], fns: &mut Vec<u32>, ens: &mut Vec<u32>) {
            for b in blocks {
                match b {
                    Block::Para(p) => {
                        for o in &p.objects {
                            match o {
                                Inline::FootnoteRef(id) => fns.push(*id),
                                Inline::EndnoteRef(id) => ens.push(*id),
                                _ => {}
                            }
                        }
                    }
                    Block::Table(t) => {
                        for r in &t.rows {
                            for c in &r.cells {
                                collect_refs(&c.blocks, fns, ens);
                            }
                        }
                    }
                }
            }
        }

        for (blocks, sect) in sections.iter() {
            let fn_restart = sect.footnote_pr.as_ref().and_then(|p| p.restart).unwrap_or(NoteRestart::Continuous);
            let en_restart = sect.endnote_pr.as_ref().and_then(|p| p.restart).unwrap_or(NoteRestart::Continuous);
            if fn_restart == NoteRestart::EachPage {
                any_each_page = true;
            }
            if fn_restart == NoteRestart::EachSect {
                fn_seq = 0;
            }
            if en_restart == NoteRestart::EachSect {
                en_seq = 0;
            }
            let fn_start = sect.footnote_pr.as_ref().and_then(|p| p.start).unwrap_or(1).max(1);
            let en_start = sect.endnote_pr.as_ref().and_then(|p| p.start).unwrap_or(1).max(1);
            // Word numbers notes in the section's format (`w:sectPr/w:footnotePr`); the
            // document-wide one in settings.xml doesn't change it (measured).
            let fn_fmt = sect.footnote_pr.as_ref().and_then(|p| p.fmt.as_ref());
            let en_fmt = sect.endnote_pr.as_ref().and_then(|p| p.fmt.as_ref());

            let (mut fns, mut ens) = (Vec::new(), Vec::new());
            collect_refs(blocks, &mut fns, &mut ens);
            for id in fns {
                if let Some(mark) = custom.get(&id) {
                    self.fn_labels.entry(id).or_insert_with(|| mark.clone());
                    continue;
                }
                fn_seq = fn_seq.saturating_add(1);
                let n = fn_seq.saturating_add(fn_start - 1);
                let lbl: Arc<str> = match fn_fmt {
                    Some(f) => f.format(n).into(),
                    None => n.to_string().into(),
                };
                self.fn_labels.entry(id).or_insert(lbl);
            }
            for id in ens {
                en_seq = en_seq.saturating_add(1);
                let n = en_seq.saturating_add(en_start - 1);
                let fmt = en_fmt.unwrap_or(&numbering::NumFormat::LowerRoman);
                self.en_labels.entry(id).or_insert_with(|| fmt.format(n).into());
            }
        }
        self.rehash_note_labels();
        any_each_page
    }

    fn apply_each_page_footnotes(&mut self, doc: &Document, layout: &DocLayout) -> bool {
        let mut changed = false;
        let mut sections: Vec<&Section> = Vec::new();
        for b in &doc.body {
            if let Block::Para(p) = b
                && let Some(s) = &p.section
            {
                sections.push(s);
            }
        }
        sections.push(&doc.final_section);
        for page in &layout.pages {
            let mut seen: Vec<u32> = Vec::new();
            for it in &page.items {
                if let Item::Para(pp) = it
                    && let Story::Footnote(id) = pp.story
                    && !seen.contains(&id)
                {
                    seen.push(id);
                }
            }
            if seen.is_empty() {
                continue;
            }
            // Restart numbering on each page using the page section's format and start.
            let sect = sections.get(page.section as usize).copied().unwrap_or(&doc.final_section);
            let props = sect.footnote_pr.as_ref();
            let mut n = props.and_then(|p| p.start).unwrap_or(1).max(1);
            for id in seen {
                if doc.footnotes.iter().any(|note| note.id == id && note.mark.is_some()) {
                    continue;
                }
                let lbl: Arc<str> = match props.and_then(|p| p.fmt.as_ref()) {
                    Some(f) => f.format(n).into(),
                    None => n.to_string().into(),
                };
                if self.fn_labels.get(&id).is_none_or(|cur| cur != &lbl) {
                    self.fn_labels.insert(id, lbl);
                    changed = true;
                }
                n = n.saturating_add(1);
            }
        }
        if changed {
            self.rehash_note_labels();
        }
        changed
    }

    fn rehash_note_labels(&mut self) {
        let mut h = FxHasher::default();
        let mut fns: Vec<_> = self.fn_labels.iter().collect();
        fns.sort_by_key(|(k, _)| **k);
        for (k, v) in fns {
            k.hash(&mut h);
            v.hash(&mut h);
        }
        let mut ens: Vec<_> = self.en_labels.iter().collect();
        ens.sort_by_key(|(k, _)| **k);
        for (k, v) in ens {
            k.hash(&mut h);
            v.hash(&mut h);
        }
        self.note_labels_hash = h.finish() | 1;
    }
}

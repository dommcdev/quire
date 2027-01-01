//! PDF export: draws the laid-out pages (the same display list the screen draws) with embedded,
//! subset fonts, so the PDF matches what you see.

mod metafile;
pub mod placed;
mod picture_pixels;

use std::collections::HashMap;
use std::sync::Arc;

use krilla::Document;
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
use krilla::image::Image;
use krilla::page::PageSettings;
use krilla::num::NormalizedF32;
use krilla::paint::{Fill, FillRule, LineCap, LineJoin, LinearGradient, Paint, RadialGradient, SpreadMethod, Stop, Stroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use placed::PlacedGlyph;
use quire_layout::math::Piece;
use quire_layout::print::{Advances, Bar, PrintedLine, Printer, dots_to_points};
use quire_layout::{DocLayout, DrawStyle, Engine, Frag, Item, ObjBox, ObjPlace, ParaPlace, Relief, TabLeaderPlace};
use quire_layout::geom::{Contour, Curve};
use quire_model::{Document as Doc, GradientPath, GradientShape, LineCompound, LinePen, PenEnd, Rgb, ShadePattern, TextGradient, Underline};

/// PDF em size and horizontal transform. Text with a width of its own has whole dots for both.
pub fn printed_transform(st: &DrawStyle, points: f32) -> (f32, f32) {
    match st.printed_width() {
        Some([scaled, width]) if !st.upright => ((points.max(0.1) * 25.0 / 3.0).round() * 0.12, scaled as f32 / width as f32),
        _ => (points.max(0.1), st.scale_x),
    }
}

/// A font file, its face, and the font, bold and italic Word has for it: one of its widths each.
type FontKey = (u64, u32, &'static str, bool, bool);

/// Points in whole dots.
fn to_dots(pt: f32) -> i32 {
    quire_place::dots(quire_place::from_points(pt))
}

/// A grid shape position in whole dots. Layout points are f32, so an exact half
/// dot can arrive a few ten-thousandths off; those round to even like Word's ties.
fn grid_dots(pt: f32) -> i32 {
    let scaled = f64::from(pt) / quire_place::DOT;
    let twice = scaled * 2.0;
    if (twice - twice.round()).abs() < 1e-4 {
        (twice.round() / 2.0).round_ties_even() as i32
    } else {
        to_dots(pt)
    }
}

/// A grid shape's extent in whole dots, so both edges keep the same offset.
fn grid_len(pt: f32) -> i32 {
    (f64::from(pt) / quire_place::DOT).round() as i32
}

/// Whole-dot edges of a grid rectangle or line.
fn grid_edges(x: f32, y: f32, w: f32, h: f32) -> [i32; 4] {
    let (x0, y0) = (grid_dots(x), grid_dots(y));
    [x0, x0 + grid_len(w), y0, y0 + grid_len(h)]
}

/// What placed letters are filled with.
fn ink(st: &DrawStyle) -> Fill {
    let (c, alpha) = st.fx.fill.as_ref().map_or((st.color, 1.0), |f| (f.color, f.alpha));
    Fill { paint: color(c), opacity: NormalizedF32::new(alpha.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE), ..Default::default() }
}

/// Every glyph's width in the PDF: Word's for the letters it's known for, else the font's own.
fn pdf_widths(f: &parley::FontData, st: &DrawStyle) -> Option<Arc<[u16]>> {
    use skrifa::MetadataProvider;
    use skrifa::raw::TableProvider;
    let file = skrifa::FontRef::from_index(f.data.data(), f.index).ok()?;
    let upem = i32::from(file.head().ok()?.units_per_em()).max(1);
    let own = file.glyph_metrics(skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default());
    let width = |g: u16| quire_place::pdf::width(st.font_name(), st.bold, st.italic, ' ', own.advance_width(u32::from(g).into()).unwrap_or_default() as i32, upem) as u16;
    let mut widths: Vec<u16> = (0..file.maxp().ok()?.num_glyphs()).map(width).collect();
    let map = file.charmap();
    for c in ('\u{20}'..'\u{530}').chain('\u{1E00}'..'\u{2150}').rev() {
        if let Some(w) = map.map(c).and_then(|g| widths.get_mut(g.to_u32() as usize))
            && let Some(known) = st.pdf_width(c)
        {
            *w = known;
        }
    }
    Some(widths.into())
}

/// What a line has, to draw in the order of its text.
enum OnLine<'a> {
    Leader(&'a TabLeaderPlace),
    Text(&'a Frag),
    Object(&'a ObjPlace),
}

/// A paragraph's characters on a page, for where Word cuts its text operations.
struct Chars {
    chars: Vec<char>,
    /// Where the runs start, in order. What goes on from the page before starts one.
    runs: Vec<usize>,
    /// Whether each has a border; empty if none has.
    framed: Vec<bool>,
}

impl Chars {
    fn new(pp: &ParaPlace) -> Self {
        let sh = &pp.layout.shaped;
        let (places, chars): (Vec<usize>, Vec<char>) = sh.text.char_indices().unzip();
        let at = |byte: usize| places.partition_point(|&p| p < byte);
        let changes = sh.clusters.windows(2).filter(|w| w[0].style != w[1].style).map(|w| at(w[1].start as usize));
        let line = |i: u32| at(pp.layout.lines[i as usize].bytes.start as usize);
        let own = sh.runs.iter().map(|&r| at(r as usize));
        // A tab or an object is a run of its own, and so is what follows it or a line break.
        let signs = chars.iter().enumerate().flat_map(|(i, c)| match c {
            '\t' => i..i + 1,
            '\n' => i + 1..i + 2,
            &quire_model::OBJ => i..i + 2,
            _ => 0..0,
        });
        let mut runs: Vec<usize> = [0, line(pp.lines.start)].into_iter().chain(changes).chain(own).chain(signs).collect();
        runs.sort_unstable();
        if pp.layout.geom.legacy && sh.text.len() > 512 {
            for i in pp.lines.start + 1..pp.lines.end {
                let start = line(i);
                let next = runs.partition_point(|&r| r <= start);
                if quire_place::pdf::restarts(runs[next - 1], start) {
                    runs.insert(next, start);
                }
            }
        }
        let mut framed = Vec::new();
        if sh.styles.iter().any(|st| st.framed) {
            framed.resize(chars.len(), false);
            for c in sh.clusters.iter().filter(|c| sh.styles[c.style as usize].framed) {
                framed[at(c.start as usize)..at(c.end as usize)].fill(true);
            }
        }
        Self { runs, chars, framed }
    }

    /// The glyphs each operation starts with, and their number.
    fn cuts(&self, pp: &ParaPlace, line: &PrintedLine, clusters: std::ops::Range<usize>, glyphs: &[quire_layout::print::PrintedGlyph]) -> Vec<usize> {
        let sh = &pp.layout.shaped;
        // (A character each, nearly always.)
        let same = sh.clusters.len() == self.chars.len();
        let char_of = |k: usize| if same { k } else { sh.text[..sh.clusters.get(k).map_or(sh.text.len(), |c| c.start as usize)].chars().count() };
        let from = char_of(clusters.start);
        let starts = quire_place::pdf::operations(&self.chars, char_of(line.first)..char_of(clusters.end), &self.runs, !pp.layout.geom.legacy, |i| self.framed.get(i) == Some(&true));
        let mut cuts = vec![0];
        cuts.extend(starts.into_iter().filter(|&c| c > from).map(|c| glyphs.partition_point(|g| char_of(g.cluster as usize) < c)));
        cuts.push(glyphs.len());
        cuts.dedup();
        cuts
    }
}

struct Ctx<'a> {
    doc: &'a Doc,
    engine: &'a mut Engine,
    fonts: HashMap<FontKey, (Font, Arc<[u16]>)>,
    /// The page being drawn: its scale and height.
    page: (quire_place::pdf::Page, f32),
    images: HashMap<Arc<str>, Option<Image>>,
    /// Metafiles drawn as Word does, once looked at: `None` for one that stays a picture.
    metafiles: HashMap<Arc<str>, Option<Arc<metafile::Ready>>>,
    /// Dominant target `(w, h)` for repeated uncropped, unadjusted rasters (Part 4 §4.7).
    dominant_targets: HashMap<Arc<str>, (u32, u32)>,
    /// Drawing text that's turned or stretched, or on a turned page.
    turned: bool,
    /// Drawing the text of a text box in a group.
    grouped: bool,
}

/// A text gradient across a box (left, top, right and bottom), moved by `transform`.
fn gradient(g: &TextGradient, [l, t, r, b]: [f32; 4], transform: Transform) -> Option<Paint> {
    let (w, h) = (r - l, b - t);
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let stops: Vec<Stop> = g
        .stops
        .iter()
        .map(|&(at, c)| {
            let [r, g, b, a] = c.to_be_bytes();
            Stop { offset: NormalizedF32::new(at).unwrap_or(NormalizedF32::ZERO), color: rgb::Color::new(r, g, b).into(), opacity: NormalizedF32::new(a as f32 / 255.0).unwrap_or(NormalizedF32::ONE) }
        })
        .collect();
    let (spread_method, anti_alias) = (SpreadMethod::Pad, false);
    Some(match g.shape {
        GradientShape::Linear { angle, scaled } => {
            let (mut uy, mut ux) = angle.to_radians().sin_cos();
            if scaled {
                let len = (ux * h).hypot(uy * w).max(1e-6);
                (ux, uy) = (ux * h / len, uy * w / len);
            }
            // It ends where the lines across it leave the box.
            let half = ((w * ux).abs() + (h * uy).abs()) / 2.0;
            let (cx, cy) = ((l + r) / 2.0, (t + b) / 2.0);
            LinearGradient { x1: cx - ux * half, y1: cy - uy * half, x2: cx + ux * half, y2: cy + uy * half, transform, spread_method, stops, anti_alias }.into()
        }
        GradientShape::Path([fl, ft, fr, fb]) => {
            let (mx, my) = ((fl + 1.0 - fr) / 2.0, (ft + 1.0 - fb) / 2.0);
            let (cx, cy) = (l + mx * w, t + my * h);
            let cr = (mx.max(1.0 - mx) * w).hypot(my.max(1.0 - my) * h);
            RadialGradient { fx: cx, fy: cy, fr: 0.0, cx, cy, cr, transform, spread_method, stops, anti_alias }.into()
        }
    })
}

/// A shape's gradient as a real PDF shading, as Word writes it (a linear one across
/// the part's box, a circle path from the middle to the corners), in page points.
/// `None` for a path gradient in boxes or outlines, which Word turns into a picture
/// and we still paint in bands.
fn shape_gradient(part: &quire_model::ShapePart, grad: &quire_model::LinearGradient, at: [f32; 2], w: f32, h: f32, page_h: Option<f32>, mod_: quire_layout::geom::FillMod) -> Option<Paint> {
    let stops: Vec<Stop> = grad.stops.iter().map(|&(at, c)| {
        let [r, g, b, a] = mod_.apply(c).to_be_bytes();
        Stop { offset: NormalizedF32::new(at.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ZERO), color: rgb::Color::new(r, g, b).into(), opacity: NormalizedF32::new(a as f32 / 255.0).unwrap_or(NormalizedF32::ONE) }
    }).collect();
    let (spread_method, anti_alias, transform) = (SpreadMethod::Pad, false, Transform::identity());
    // The path is traced in PDF coordinates when the page height is known, and the
    // shading's coordinates are in that same space.
    let y = |v: f32| page_h.map_or(v, |ph| ph - v);
    Some(match part.effects.gradient_path {
        None => {
            let (start, end, _) = quire_layout::geom::gradient_vector(part, grad, w, h);
            LinearGradient { x1: at[0] + start[0], y1: y(at[1] + start[1]), x2: at[0] + end[0], y2: y(at[1] + end[1]), transform, spread_method, stops, anti_alias }.into()
        }
        Some(GradientPath::Circle) => {
            let (cx, cy) = (at[0] + w / 2.0, y(at[1] + h / 2.0));
            RadialGradient { fx: cx, fy: cy, fr: 0.0, cx, cy, cr: w.hypot(h) / 2.0, transform, spread_method, stops, anti_alias }.into()
        }
        Some(_) => return None,
    })
}

/// Strokes each line of a glyph's compound outline.
fn compound_outline(s: &mut Surface, glyph: &[Vec<[f32; 2]>], place: impl Fn([f32; 2]) -> [f32; 2], stroke: &Stroke, o: &quire_layout::OutlineStroke) {
    let contours: Vec<Vec<[f32; 2]>> = glyph.iter().map(|c| c.iter().map(|&p| place(p)).collect()).collect();
    // The outside is on the left of every outline of a glyph, or on the right of them all.
    let area = |c: &Vec<[f32; 2]>| (0..c.len()).map(|i| (c[i], c[(i + 1) % c.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f32>();
    let out = if contours.iter().map(area).sum::<f32>() >= 0.0 { 1.0 } else { -1.0 };
    let solid = o.pen.dash == Default::default();
    for c in &contours {
        for line in quire_layout::geom::dash_polyline(c, true, o.pen.dash, o.width) {
            for &[a, b] in o.pen.compound.bands() {
                let pts = quire_layout::geom::offset_line(&line, solid, (a + b) / 2.0 * o.width * out, o.pen.join == PenEnd::Round);
                let mut pb = PathBuilder::new();
                for (i, p) in pts.iter().enumerate() {
                    if i == 0 { pb.move_to(p[0], p[1]) } else { pb.line_to(p[0], p[1]) }
                }
                if solid {
                    pb.close();
                }
                if let Some(path) = pb.finish() {
                    s.set_stroke(Some(Stroke { width: (b - a) * o.width, dash: None, ..stroke.clone() }));
                    s.draw_path(&path);
                }
            }
        }
    }
}

/// Offset of emboss and imprint copies, points.
const RELIEF: f32 = 1.0;
/// Outline of hollow (`w:outline`) letters, points.
const HOLLOW_STROKE: f32 = 0.25;

/// A colour as Word writes it: neutral colours in DeviceGray, others in DeviceRGB.
fn paint_u8(r: u8, g: u8, b: u8) -> Paint {
    if r == g && g == b {
        krilla::color::luma::Color::new(r).into()
    } else {
        rgb::Color::new(r, g, b).into()
    }
}

fn color(c: Rgb) -> Paint {
    paint_u8(c.r(), c.g(), c.b())
}

fn fill_rect(s: &mut Surface, x: f32, y: f32, w: f32, h: f32, c: Rgb) {
    if let Some(p) = box_path(x, y, w.max(0.1), h.max(0.1)) {
        s.set_fill(Some(Fill { paint: color(c), ..Default::default() }));
        s.draw_path(&p);
    }
}

fn box_path(x: f32, y: f32, w: f32, h: f32) -> Option<krilla::geom::Path> {
    let rect = Rect::from_xywh(x, y, w, h)?;
    let mut pb = PathBuilder::new();
    pb.push_rect(rect);
    pb.finish()
}

/// Ends the clipping there is and starts clipping to `area`.
fn clip_to(s: &mut Surface, area: Option<[f32; 4]>, clipped: &mut bool) {
    if std::mem::take(clipped) {
        s.pop();
    }
    if let Some(c) = area.and_then(|[x, y, w, h]| Rect::from_xywh(x, y, w, h)).and_then(|r| { let mut pb = PathBuilder::new(); pb.push_rect(r); pb.finish() }) {
        s.push_clip_path(&c, &FillRule::NonZero);
        *clipped = true;
    }
}

/// A box behind text, with the pattern of its shading.
fn shade_rect(s: &mut Surface, x: f32, y: f32, w: f32, h: f32, c: Rgb, pattern: Option<ShadePattern>) {
    match ShadePattern::over(pattern, Some(c)) {
        Some(p) => fill_pattern(s, x, y, w, h, p),
        None => fill_rect(s, x, y, w, h, c),
    }
}

fn fill_pattern(s: &mut Surface, x: f32, y: f32, w: f32, h: f32, p: ShadePattern) {
    fill_pattern_with(s, x, y, w, h, p, Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, 0.0));
}

fn fill_pattern_with(s: &mut Surface, x: f32, y: f32, w: f32, h: f32, p: ShadePattern, transform: Transform) {
    let mut pb = PathBuilder::new();
    Rect::from_xywh(x, y, w.max(0.1), h.max(0.1)).into_iter().for_each(|r| pb.push_rect(r));
    let (Some(path), Some(size)) = (pb.finish(), Size::from_wh(ShadePattern::SIZE, ShadePattern::SIZE)) else { return };
    let dots = (0..64).rev().flat_map(|i| {
        let [_, r, g, b] = if p.dots >> i & 1 == 1 { p.fore } else { p.back }.0.to_be_bytes();
        [r, g, b, 255]
    });
    let mut builder = s.stream_builder();
    let mut one = builder.surface();
    // Upright in the file as Word's are: viewers round them alike.
    one.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, ShadePattern::SIZE));
    one.draw_image(Image::from_rgba8(dots.collect(), 8, 8), size);
    one.pop();
    one.finish();
    let pattern = krilla::paint::Pattern { stream: builder.finish(), transform, width: ShadePattern::SIZE, height: ShadePattern::SIZE };
    s.set_fill(Some(Fill { paint: pattern.into(), ..Default::default() }));
    s.set_stroke(None);
    s.draw_path(&path);
}

fn fill_rect_rgba(s: &mut Surface, x: f32, y: f32, w: f32, h: f32, rgba: u32) {
    let a = (rgba & 0xFF) as f32 / 255.0;
    if a <= 0.0 {
        return;
    }
    let Some(r) = Rect::from_xywh(x, y, w.max(0.1), h.max(0.1)) else { return };
    let mut pb = PathBuilder::new();
    pb.push_rect(r);
    if let Some(p) = pb.finish() {
        let c = paint_u8((rgba >> 24) as u8, (rgba >> 16) as u8, (rgba >> 8) as u8);
        let opacity = NormalizedF32::new(a.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE);
        s.set_fill(Some(Fill { paint: c, opacity, ..Default::default() }));
        s.draw_path(&p);
    }
}

/// One pass of a separable box blur on a `w × h` single-channel buffer.
fn box_blur_1d(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, horiz: bool) {
    if r == 0 || w == 0 || h == 0 {
        dst.copy_from_slice(src);
        return;
    }
    let win = (2 * r + 1) as f32;
    if horiz {
        for y in 0..h {
            let row = y * w;
            let mut sum = 0.0f32;
            for k in 0..=r {
                sum += src[row + k.min(w - 1)];
            }
            sum += src[row] * r as f32;
            for x in 0..w {
                dst[row + x] = sum / win;
                let add = src[row + (x + r + 1).min(w - 1)];
                let sub = src[row + x.saturating_sub(r)];
                sum += add - sub;
            }
        }
    } else {
        for x in 0..w {
            let mut sum = 0.0f32;
            for k in 0..=r {
                sum += src[k.min(h - 1) * w + x];
            }
            sum += src[x] * r as f32;
            for y in 0..h {
                dst[y * w + x] = sum / win;
                let add = src[(y + r + 1).min(h - 1) * w + x];
                let sub = src[y.saturating_sub(r) * w + x];
                sum += add - sub;
            }
        }
    }
}

impl Ctx<'_> {
    /// The font text in `st` is drawn with, and its glyphs' widths in a PDF.
    fn font(&mut self, f: &parley::FontData, st: &DrawStyle) -> Option<(Font, Arc<[u16]>)> {
        let key = (f.data.id(), f.index, st.font_name(), st.bold, st.italic);
        if let Some(font) = self.fonts.get(&key) {
            return Some(font.clone());
        }
        let widths = pdf_widths(f, st)?;
        let data: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(f.data.clone());
        let font = (Font::new_with_widths(data.into(), f.index, widths.clone())?, widths);
        self.fonts.insert(key, font.clone());
        Some(font)
    }

    fn decode_media(&self, media: &Arc<str>) -> Option<(u32, u32, Vec<u8>)> {
        let bytes = &self.doc.media(media)?.data;
        if quire_formats::metafile::is_metafile(bytes) {
            quire_formats::metafile::raster_fallback(bytes, 4.0, 3000)
        } else if bytes.windows(4).take(512).any(|w| w == b"<svg") {
            quire_formats::metafile::rasterize(bytes, 4.0, 3000)
        } else {
            quire_formats::metafile::decode_raster(bytes)
        }
    }

    /// A picture for an uncropped, unadjusted drawing at `(w, h)` points,
    /// downsampled with Word's rule for its size when triggered.
    fn image_for_size(&mut self, media: &Arc<str>, w: f32, h: f32) -> Option<Image> {
        let bytes = &self.doc.media(media)?.data;
        let Some(src) = picture_pixels::probe_raster_size(bytes) else {
            return self.image(media);
        };
        // A very dense 1-bit picture has its own rule (kept whole below
        // 750 dpi, shrunk to about 600 dpi above it) and ignores the plain
        // dominant size.
        if let Some((src, grey)) = picture_pixels::onebit_png_info(bytes) {
            let Some(target) = picture_pixels::dense_onebit_target(src, w, h) else {
                return self.image(media);
            };
            let key: Arc<str> = format!("{media}\u{1f}1bit{}x{}", target.0, target.1).into();
            if let Some(i) = self.images.get(&key) {
                return i.clone();
            }
            let data: krilla::Data = bytes.to_vec().into();
            let cs = if grey {
                krilla::image::ImageColorspace::Luma
            } else {
                krilla::image::ImageColorspace::Rgb
            };
            let img = Image::from_word_lossless(data, target, cs, false, 1, move |src| {
                picture_pixels::png_onebit_resized(src, target)
            });
            self.images.insert(key, Some(img.clone()));
            return Some(img);
        }
        let target = self
            .dominant_targets
            .get(media)
            .copied()
            .unwrap_or_else(|| picture_pixels::target_size(src, w, h));
        if target == src {
            return self.image(media);
        }
        let key: Arc<str> = format!("{media}\u{1f}ds{}x{}", target.0, target.1).into();
        if let Some(i) = self.images.get(&key) {
            return i.clone();
        }
        let data: krilla::Data = bytes.to_vec().into();
        let img = if bytes.starts_with(&[0xFF, 0xD8]) {
            picture_pixels::jpeg_resample_info(bytes).map(|(orig, cs)| {
                Image::from_word_jpeg(data, orig, target, cs, 1, move |src| {
                    picture_pixels::jpeg_resized(src, target)
                })
            })
        } else if bytes.starts_with(b"\x89PNG") {
            picture_pixels::png_resample_info(bytes).map(|(_, has_alpha)| {
                Image::from_word_lossless(
                    data,
                    target,
                    krilla::image::ImageColorspace::Rgb,
                    has_alpha,
                    1,
                    move |src| picture_pixels::png_resized(src, target),
                )
            })
        } else {
            None
        };
        let img = img.or_else(|| self.image(media));
        self.images.insert(key, img.clone());
        img
    }

    /// A picture with colour adjustments, drawn at `(drawn_w, drawn_h)` points:
    /// decoded, adjusted, shrunk as Word shrinks a plain picture where that is
    /// measured (a 512x512 JPEG filling a 122.9 pt shape with transparency is
    /// 341x341 in Word's PDF; palette PNGs stay full size), and kept under its
    /// own key.
    fn adjusted(&mut self, media: &Arc<str>, adjust: &quire_model::ImageAdjust, drawn_w: f32, drawn_h: f32) -> Option<Image> {
        if adjust.is_identity() {
            return self.image(media);
        }
        let target = if adjust.cut.is_none() && adjust.layer.is_none() {
            self.doc.media(media).and_then(|m| picture_pixels::adjusted_shrink_size(&m.data)).map(|src| picture_pixels::target_size(src, drawn_w, drawn_h))
        } else {
            None
        };
        let key: Arc<str> = format!("{media}#{}|{:?}", adjust.key(), target).into();
        if let Some(i) = self.images.get(&key) {
            return i.clone();
        }
        let img = self.decode_media(media).map(|(w, h, mut px)| {
            adjust.apply(&mut px, true);
            let (w, h, px) = quire_layout::geom::picture_pixels(adjust, w, h, px);
            // Word premultiplies adjusted pictures with a black matte, as it
            // does plain ones (flat patches at alpha 64/128/192 with
            // greyscale, brightness and contrast in Word's PDF; its main
            // bytes are sometimes 1-2 levels below floor(adjusted*alpha/255)).
            let (size, px) = match target {
                Some(dst) if dst != (w, h) && px.len() == (w * h * 4) as usize => {
                    (dst, picture_pixels::resize_rgba(&px, (w, h), dst))
                }
                _ => ((w, h), px),
            };
            if adjust.cut.is_some() || adjust.layer.is_some() {
                // Synthetic cut/layer pictures are not measured; leave them
                // as they were rather than premultiplying them.
                Image::from_rgba8(px, size.0, size.1)
            } else {
                Image::from_word_lossless(
                    px.into(),
                    size,
                    krilla::image::ImageColorspace::Rgb,
                    true,
                    0,
                    picture_pixels::rgba_black_matte,
                )
            }
        });
        self.images.insert(key, img.clone());
        img
    }

    fn image(&mut self, media: &Arc<str>) -> Option<Image> {
        if let Some(i) = self.images.get(media) {
            return i.clone();
        }
        let m = self.doc.media(media)?;
        let bytes = &m.data;
        let data = || bytes.to_vec().into();
        // By content: names and MIME types in documents aren't reliable.
        // Only JPEGs are smoothed when enlarged (measured in Word).
        let raster = |r: Option<(u32, u32, Vec<u8>)>| r.map(|(w, h, px)| Image::from_rgba8(px, w, h));
        let img = if bytes.starts_with(b"\x89PNG") {
            // Word's lossless PNG rules: 1-bit gray, /Indexed palettes (>265 px,
            // bpc 1/4/8 without tRNS), 8-bit L -> RGB, floor-premultiplied RGBA/LA/tRNS
            // with black-matte soft mask, and stripped profiles (P3/P6 probes).
            picture_pixels::png_lossless_info(bytes)
                .map(|(sz, cs, alpha)| {
                    Image::from_word_lossless(data(), sz, cs, alpha, 0, |src| {
                        picture_pixels::png_lossless(src, None)
                    })
                })
                .or_else(|| Image::from_png(data(), false).ok())
        } else if bytes.starts_with(&[0xFF, 0xD8]) {
            // (Word turns CMYK into RGB. What isn't understood stays as it is.)
            picture_pixels::cmyk_size(bytes)
                .map(|size| Image::from_word_jpeg(data(), size, size, krilla::image::ImageColorspace::Rgb, 1, picture_pixels::jpeg))
                .or_else(|| Image::from_jpeg_reencoded(data(), picture_pixels::jpeg).ok())
        } else if bytes.starts_with(b"GIF8") {
            // Word's GIF rules: /Indexed (>265 px) with >=4 palette entries and
            // 1-bit soft mask + white transparent entry for tRNS; tiny GIFs expand to RGB.
            picture_pixels::gif_lossless_info(bytes)
                .map(|(sz, alpha)| {
                    Image::from_word_lossless(
                        data(),
                        sz,
                        krilla::image::ImageColorspace::Rgb,
                        alpha,
                        0,
                        |src| picture_pixels::gif_lossless(src, None),
                    )
                })
                .or_else(|| Image::from_gif(data(), false).ok())
        } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Image::from_webp(data(), false).ok()
        } else if quire_formats::metafile::is_metafile(bytes) {
            raster(quire_formats::metafile::raster_fallback(bytes, 4.0, 3000))
        } else if &*m.mime == "image/svg+xml" || bytes.windows(4).take(512).any(|w| w == b"<svg") {
            raster(quire_formats::metafile::rasterize(bytes, 4.0, 3000))
        } else {
            raster(quire_formats::metafile::decode_raster(bytes))
        };
        self.images.insert(media.clone(), img.clone());
        img
    }

    /// Text standing by itself, on whole dots if its letters' places are known.
    fn text(&mut self, s: &mut Surface, text: &str, st: &DrawStyle, x: f32, baseline: f32) {
        if self.turned || !self.placed_text(s, text, st, x, baseline, Advances::Own, &[0]) {
            self.text_across(s, text, st, x, baseline, None);
        }
    }

    /// `starts`: the characters its text operations start at.
    #[allow(clippy::too_many_arguments)]
    fn placed_text(&mut self, s: &mut Surface, text: &str, st: &DrawStyle, x: f32, baseline: f32, advances: Advances, starts: &[usize]) -> bool {
        if !st.prints(text) {
            return false;
        }
        let runs = self.engine.shaper.glyph_runs(text, st);
        let Some(advances) = st.alone(text, &runs, advances) else { return false };
        let run = &runs[0];
        let Some((font, widths)) = self.font(&run.font, st) else { return false };
        let glyphs: Vec<PlacedGlyph> = run.glyphs.iter().zip(advances).map(|(g, advance)| PlacedGlyph { id: g.0, text: g.4.clone(), advance, width: widths.get(g.0 as usize).copied().unwrap_or(0).into() }).collect();
        let fill = ink(st);
        s.set_fill(Some(fill.clone()));
        s.set_stroke(None);
        let at = (to_dots(x), to_dots(baseline) - st.rise());
        let run = placed::Run { font: &font, em: st.em(), scale: st.printed_scale(), effects: st.fx.modern || self.grouped, at, text, glyphs: &glyphs, skew: run.skew, embolden: run.embolden && !st.metrics.is_some_and(quire_model::symbols::is_symbol_font), paint: fill };
        placed::draw_cut(s, &self.page.0, self.page.1, run, starts);
        true
    }

    /// The letters of `line` from cluster `from` on that look the same and follow each other. Returns
    /// the cluster after them.
    fn placed_letters(&mut self, s: &mut Surface, pp: &ParaPlace, line: &PrintedLine, chars: &Chars, from: usize, baseline: i32) -> usize {
        let sh = &pp.layout.shaped;
        let cl = &sh.clusters;
        let style = cl[from].style;
        let st = &sh.styles[style as usize];
        let first = line.glyphs.partition_point(|g| (g.cluster as usize) < from);
        let mut count = 0;
        let mut x = None;
        for g in &line.glyphs[first..] {
            // (The hyphen at the end goes with the letter before it.)
            let same = g.cluster as usize == cl.len() || cl[g.cluster as usize].style == style;
            if !same || x.is_some_and(|x| x != g.x) || line.glyphs[first].font != g.font {
                break;
            }
            count += 1;
            x = Some(g.x + g.advance);
        }
        let glyphs = &line.glyphs[first..first + count];
        let Some(last) = glyphs.last() else { return from + 1 };
        let hyphen = last.cluster as usize == cl.len();
        // Up to the next glyph's cluster: a ligature stands for those before it.
        let mut end = glyphs.iter().rev().find(|g| (g.cluster as usize) < cl.len()).map_or(from, |g| g.cluster as usize) + 1;
        while line.is_placed(end..end + 1) && line.glyphs.get(first + count).is_none_or(|g| g.cluster as usize > end) && cl[end].style == style {
            end += 1;
        }
        let Some((font, widths)) = self.font(&sh.fonts[last.font as usize].data, st) else { return end };
        let (a, b) = (cl[from].start as usize, cl[end - 1].end as usize);
        let mut text = sh.text[a..b].to_owned();
        if hyphen {
            text.push('-');
        }
        let placed: Vec<PlacedGlyph> = glyphs
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let k = g.cluster as usize;
                let text = if k == cl.len() {
                    b - a..text.len()
                } else {
                    let mut next = glyphs.get(i + 1).map_or(end, |g| (g.cluster as usize).min(end));
                    // Marks of no width aren't text of the letter before them: with them it would be
                    // drawn by itself, wherever it stands in the document.
                    while next > k + 1 && cl[next - 1].adv == 0.0 {
                        next -= 1;
                    }
                    cl[k].start as usize - a..cl[next - 1].end as usize - a
                };
                // (A damaged font may lack the glyph it names.)
                let (id, width) = widths.get(g.id as usize).map_or((0, 0), |&w| (g.id, w));
                PlacedGlyph { id: id.into(), text, advance: g.advance, width: width.into() }
            })
            .collect();
        let fill = ink(st);
        s.set_fill(Some(fill.clone()));
        s.set_stroke(None);
        let shift = st.rise();
        for cut in chars.cuts(pp, line, from..end, glyphs).windows(2) {
            let run = placed::Run { font: &font, em: st.em(), scale: st.printed_scale(), effects: st.fx.modern || self.grouped, at: (pp.edge() + glyphs[cut[0]].x, baseline - shift), text: &text, glyphs: &placed[cut[0]..cut[1]], skew: sh.fonts[last.font as usize].skew, embolden: sh.fonts[last.font as usize].embolden && !st.metrics.is_some_and(quire_model::symbols::is_symbol_font), paint: fill.clone() };
            placed::draw(s, &self.page.0, self.page.1, &run);
        }
        end
    }

    /// Where a box between dots is in the PDF: on them in a group's text boxes, elsewhere `placed`
    /// by the page's size (measured in Word).
    fn on_page(&self, [l, r, t, b]: [i32; 4], placed: impl FnOnce() -> [f32; 4]) -> [f32; 4] {
        if !self.grouped {
            return placed();
        }
        [l as f32 * 0.12, self.page.1 - b as f32 * 0.12, (r - l) as f32 * 0.12, (b - t) as f32 * 0.12]
    }

    fn bar(&self, s: &mut Surface, Bar { edges, color: c }: Bar) {
        let [x, y, w, h] = self.on_page(edges, || self.page.0.bar(edges).map(|v| v.parse::<f32>().unwrap_or_default()));
        let Some(rect) = Rect::from_xywh(x, y, w, h) else { return };
        let mut pb = PathBuilder::new();
        pb.push_rect(rect);
        let Some(path) = pb.finish() else { return };
        s.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, self.page.1));
        s.set_stroke(None);
        s.set_fill(Some(Fill { paint: color(c), ..Default::default() }));
        s.draw_path(&path);
        s.pop();
    }

    fn grid_pattern(&self, s: &mut Surface, edges: [i32; 4], pattern: ShadePattern) {
        let [x, y, w, h] = self.on_page(edges, || self.page.0.bar_f32(edges));
        s.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, self.page.1));
        fill_pattern_with(s, x, y, w, h, pattern, Transform::from_translate(0.0, self.page.1));
        s.pop();
    }

    fn table_bar(&self, s: &mut Surface, Bar { edges, color: c }: Bar) {
        let [x, y, w, h] = self.on_page(edges, || self.page.0.bar_f32(edges));
        let Some(rect) = Rect::from_xywh(x, y, w, h) else { return };
        let mut pb = PathBuilder::new();
        pb.push_rect(rect);
        let Some(path) = pb.finish() else { return };
        s.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, self.page.1));
        s.set_stroke(None);
        s.set_fill(Some(Fill { paint: color(c), ..Default::default() }));
        s.draw_path(&path);
        s.pop();
    }

    /// Text whose gradients go across a box: left, top, right and bottom.
    fn text_across(&mut self, s: &mut Surface, text: &str, st: &DrawStyle, x: f32, baseline: f32, across: Option<[f32; 4]>) {
        if text.is_empty() || st.hidden {
            return;
        }
        // Like text with placed letters, it stands on whole dots, scaled by the page's size: a Symbol
        // bullet and the Calibri text beside it have one baseline in Word's PDFs (288 lines of 8 probes).
        let (x, baseline) = if self.turned {
            (x, baseline)
        } else {
            let (left, dot) = (self.page.0.x(to_dots(x)), to_dots(baseline) - st.rise());
            (left.parse().unwrap_or(x), self.page.1 - self.page.0.y(dot).parse::<f32>().unwrap_or_default() + st.shift)
        };
        let runs = self.engine.shaper.glyph_runs(text, st);
        if st.fx.shadow.is_none_or(|s| !s.legacy) {
            return self.draw_runs(s, text, st, x, baseline, across, &runs);
        }
        // Word draws each letter right after its shadow.
        for run in &runs {
            for glyph in &run.glyphs {
                self.draw_runs(s, text, st, x, baseline, across, &[quire_layout::GlyphRunOut { glyphs: vec![glyph.clone()], ..run.clone() }]);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_runs(&mut self, s: &mut Surface, text: &str, st: &DrawStyle, x: f32, baseline: f32, across: Option<[f32; 4]>, runs: &[quire_layout::GlyphRunOut]) {
        let base = baseline - st.shift;
        let sx = st.scale_x;
        // Copies (shadows, relief) are drawn as glyph outlines, so they add no text to the text layer;
        // Word writes only `w:shadow` as text.
        // The paints are asked for with what puts something on the page into the glyphs' space.
        let mut draw_pass = |s: &mut Surface, dx: f32, dy: f32, fill: &dyn Fn(Transform) -> Option<Fill>, stroke: &dyn Fn(Transform) -> Option<Stroke>, outlined: bool| {
            for run in runs {
                let Some((font, _)) = self.font(&run.font, st) else { continue };
                let Some(&(_, x0, _, _, _)) = run.glyphs.first() else { continue };
                // Normalize by the printed size to keep the layout advances in points.
                let (_, scale) = printed_transform(st, run.size);
                // Word prints text at the printer's whole 600 dpi dots, whatever font and scaling.
                let size = (run.size.max(0.1) * 25.0 / 3.0).round() * 0.12;
                let wide = scale * run.squeeze;
                let squeeze = if scale == sx { run.squeeze } else { wide / sx };
                let mut pen = x0;
                let glyphs: Vec<KrillaGlyph> = run
                    .glyphs
                    .iter()
                    .map(|(id, gx, y, adv, r)| {
                        let x_offset = (gx - pen) / size / squeeze;
                        pen += adv;
                        KrillaGlyph {
                            glyph_id: GlyphId::new(*id),
                            // (A lengthened join's tatweels stand for no text.)
                            text_range: if text == "\u{640}" { 0..0 } else { r.clone() },
                            x_advance: adv / size / squeeze,
                            x_offset,
                            y_offset: -y / size,
                            y_advance: 0.0,
                            location: None,
                        }
                    })
                    .collect();
                // Word's synthetic bold: fill and outline the glyph in its own colour, 1/35 em wide.
                let paint = |s: &mut Surface, back: Transform, outlined: bool| {
                    let fill = fill(back);
                    let fake = if run.embolden && !outlined && !st.metrics.is_some_and(quire_model::symbols::is_symbol_font) {
                        fill.as_ref().map(|f| (f.paint.clone(), f.opacity))
                    } else {
                        None
                    };
                    s.set_fill(fill);
                    s.set_stroke(stroke(back).or_else(|| fake.map(|(paint, opacity)| Stroke { paint, opacity, width: size / 35.0, ..Default::default() })));
                };
                if st.upright {
                    // Each letter is turned back around its middle.
                    for (g, (_, gx, _, adv, _)) in glyphs.iter().zip(&run.glyphs) {
                        let (mx, my) = (x + dx + (gx + adv / 2.0) * sx, base + dy - st.middle());
                        s.push_transform(&Transform::from_row(0.0, -1.0, 1.0, 0.0, mx - my, my + mx));
                        let back = Transform::from_row(0.0, 1.0, -1.0, 0.0, my + mx, my - mx);
                        paint(s, back, outlined);
                        s.draw_glyphs(Point::from_xy(mx - adv / 2.0, my + st.middle()), std::slice::from_ref(g), font.clone(), text, size, outlined);
                        s.pop();
                    }
                    continue;
                }
                let skew = run.skew;
                let need_xform = skew != 0.0 || (wide - 1.0).abs() > 0.005;
                if need_xform {
                    let t = Transform::from_row(wide, 0.0, -skew.to_radians().tan(), 1.0, 0.0, 0.0);
                    s.push_transform(&Transform::from_translate(x + dx + x0 * sx, base + dy));
                    s.push_transform(&t);
                    let (k, px, py) = (skew.to_radians().tan(), x + dx + x0 * sx, base + dy);
                    let back = Transform::from_row(1.0 / wide, 0.0, k / wide, 1.0, (-px - k * py) / wide, -py);
                    paint(s, back, outlined);
                    s.draw_glyphs(Point::from_xy(0.0, 0.0), &glyphs, font, text, size, outlined);
                    s.pop();
                    s.pop();
                } else {
                    // A preceding fallback run may have used a synthetic slant.
                    paint(s, Transform::identity(), outlined);
                    s.draw_glyphs(Point::from_xy(x + dx + x0, base + dy), &glyphs, font, text, size, outlined);
                }
            }
            s.set_stroke(None);
        };
        // A paint of colour `c` at `alpha` opacity.
        let paint = |c: Rgb, alpha: f32| (color(c), NormalizedF32::new(alpha.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE));
        let fill = |c: Rgb, alpha: f32| {
            let (paint, opacity) = paint(c, alpha);
            Some(Fill { paint, opacity, ..Default::default() })
        };
        // Behind the letters: a shadow copy, then Word's emboss (black and grey copies up left,
        // which are hidden under the letters where they overlap them) or imprint (down right).
        let fx = &st.fx;
        if let Some(sh) = fx.shadow {
            draw_pass(s, sh.dx, sh.dy, &|_| fill(sh.color, sh.alpha), &|_| None, !sh.legacy);
        }
        let grey = Rgb(0x999999);
        // Grey copies first, then black ones over them.
        let (grey_at, black_at): (&[f32], &[f32]) = match fx.relief {
            Relief::None => (&[], &[]),
            Relief::Emboss => (&[RELIEF], &[-RELIEF]),
            Relief::Imprint => (&[-RELIEF], &[RELIEF]),
            Relief::Both => (&[RELIEF, -RELIEF], &[-RELIEF, RELIEF]),
        };
        for &d in grey_at {
            draw_pass(s, d, d, &|_| fill(grey, 1.0), &|_| None, true);
        }
        for &d in black_at {
            draw_pass(s, d, d, &|_| fill(Rgb::BLACK, 1.0), &|_| None, true);
        }
        // The letters: hollow ones are white inside an outline in their colour; otherwise their
        // colour, with any text outline stroked over it (centred on the outline).
        if fx.hollow {
            let stroke = Stroke { paint: color(st.color), width: HOLLOW_STROKE, ..Default::default() };
            draw_pass(s, 0.0, 0.0, &|_| fill(Rgb::WHITE, 1.0), &|_| Some(stroke.clone()), false);
        } else {
            let blend = |g: &Option<Arc<TextGradient>>, t: Transform| Some((gradient(g.as_ref()?, across?, t)?, NormalizedF32::ONE));
            let stroke = |t: Transform| fx.stroke.as_ref().map(|o| {
                let (paint, opacity) = blend(&o.gradient, t).unwrap_or_else(|| paint(o.color.unwrap_or(st.color), o.alpha));
                Stroke {
                    paint,
                    opacity,
                    width: o.width,
                    miter_limit: 10.0,
                    line_cap: line_cap(o.pen.cap),
                    line_join: line_join(o.pen.join),
                    dash: (o.pen.dash != Default::default()).then(|| StrokeDash { array: quire_layout::geom::dash_pattern(o.pen.dash).iter().map(|d| d * o.width).collect(), offset: 0.0 }),
                }
            });
            let fill = |t: Transform| match &fx.fill {
                Some(f) => blend(&f.gradient, t).map(|(paint, opacity)| Fill { paint, opacity, ..Default::default() }).or_else(|| fill(f.color, f.alpha)),
                None => fill(st.color, 1.0),
            };
            match (&fx.stroke, stroke(Transform::identity())) {
                (Some(o), Some(stroke)) if o.pen.compound != LineCompound::Single || o.gradient.is_some() => {
                    // (Poppler strokes text with a gradient in black, but not paths.)
                    draw_pass(s, 0.0, 0.0, &fill, &|_| None, false);
                    s.set_fill(None);
                    for run in runs {
                        for glyph in run.outlines().into_iter().flatten() {
                            compound_outline(s, &glyph, |[px, py]| [x + px * sx, base + py], &stroke, o);
                        }
                    }
                    s.set_stroke(None);
                }
                _ => draw_pass(s, 0.0, 0.0, &fill, &stroke, false),
            }
        }
    }

    fn underline(&self, s: &mut Surface, st: &DrawStyle, spans: &[(f32, f32)], x: f32, baseline: f32) {
        let thick = st.underline_thickness.max(0.5);
        if st.underline != Underline::None {
            let y = baseline - st.shift - st.underline_pos;
            let ucol = st.underline_color.unwrap_or(st.color);
            for (ux, uw) in spans.iter().copied() {
                let ux = x + ux;
                match st.underline {
                    // (Laid out as the kind it's drawn as.)
                    Underline::None | Underline::Other(_) => {}
                    Underline::Single | Underline::Words => {
                        fill_rect(s, ux, y, uw, thick, ucol);
                    }
                    Underline::Double => {
                        let t = (thick * 0.85).max(0.45);
                        fill_rect(s, ux, y, uw, t, ucol);
                        fill_rect(s, ux, y + t * 2.1, uw, t, ucol);
                    }
                    Underline::Thick => {
                        fill_rect(s, ux, y, uw, thick * 1.9, ucol);
                    }
                    Underline::Dotted => {
                        for (dx, dy, dw, dh) in quire_layout::dashes(ux, y, uw, thick, quire_model::BorderStyle::Dotted) {
                            fill_rect(s, dx, dy, dw, dh, ucol);
                        }
                    }
                    Underline::Dashed => {
                        for (dx, dy, dw, dh) in quire_layout::dashes(ux, y, uw, thick, quire_model::BorderStyle::Dashed) {
                            fill_rect(s, dx, dy, dw, dh, ucol);
                        }
                    }
                    Underline::Wave => {
                        let pts = quire_layout::wave_points(ux, y + thick * 0.5, uw, (thick * 1.1).max(0.85), (thick * 2.2).max(1.8));
                        let mut pb = PathBuilder::new();
                        for (i, p) in pts.iter().enumerate() {
                            if i == 0 {
                                pb.move_to(p[0], p[1]);
                            } else {
                                pb.line_to(p[0], p[1]);
                            }
                        }
                        if let Some(path) = pb.finish() {
                            s.set_fill(None);
                            s.set_stroke(Some(Stroke { paint: color(ucol), width: (thick * 0.85).max(0.45), ..Default::default() }));
                            s.draw_path(&path);
                            s.set_stroke(None);
                        }
                    }
                }
            }
        }
    }

    fn strike(&self, s: &mut Surface, st: &DrawStyle, x: f32, w: f32, baseline: f32) {
        let thick = st.underline_thickness.max(0.5);
        if st.strike || st.dstrike {
            let sy = baseline - st.shift - st.size * 0.28;
            fill_rect(s, x, sy, w, thick, st.color);
            if st.dstrike {
                fill_rect(s, x, sy - thick * 2.0, w, thick, st.color);
            }
        }
    }

    fn para(&mut self, s: &mut Surface, pp: &ParaPlace) {
        let pl = pp.layout.clone();
        let sh = &pl.shaped;
        let mut printer = (!self.turned).then(|| (Printer::new(&pl), Chars::new(pp)));
        for li in pp.lines.clone() {
            let li = li as usize;
            let line = &pl.lines[li];
            // (Turned text has no whole dots of its own to stand on.)
            let exact = pp.line_top(li) + line.baseline;
            let baseline = if self.turned { exact } else { pp.baseline(li) };
            if li == pl.lead
                && let Some((label, lx)) = &pl.label
            {
                let baseline = baseline - label.rise;
                if let Some(c) = label.style.highlight
                    && let Some((x, y, w, h)) = quire_layout::label_box(&pl)
                {
                    shade_rect(s, pp.x + x, baseline + y, w, h, c, label.style.shade_pattern);
                }
                if let Some((media, h)) = &label.picture {
                    self.draw_image(s, media, pp.x + lx, baseline - h, label.width, *h, [0.0; 4], &Default::default());
                }
                self.text(s, &label.text, &label.style, pp.marker_x(*lx, self.turned) + label.dx, baseline);
                self.underline(s, &label.style, &[(*lx, label.width)], pp.x, baseline);
                if let Some((x, w)) = quire_layout::label_strike(&pl) {
                    self.strike(s, &label.style, pp.x + x, w, baseline);
                }
                // An inkless space after the label keeps it a word of its own in the text layer
                // ("1. Text", not "1.Text"), as in Word's PDFs.
                if label.suffix != quire_model::numbering::Suffix::Nothing && !label.text.ends_with(char::is_whitespace) {
                    self.text(s, " ", &label.style, pp.printed_x(lx + label.width, self.turned), baseline);
                }
            }
            for (x, y, w, h, c, style) in quire_layout::char_border_edges(&pl, li) {
                for (x, y, w, h) in quire_layout::dashes(pp.x + x, baseline + y, w, h, style) {
                    fill_rect(s, x, y, w, h, c);
                }
            }
            let printed = printer.as_mut().map(|(p, _)| p.line(li));
            let marked = printed.as_ref().map_or_else(|| vec![false; line.clusters.len()], |p| pp.marked(li, p));
            if let Some(p) = &printed {
                pp.highlights(li, p, &marked).into_iter().for_each(|b| self.bar(s, b));
                pp.shadings(li, p).into_iter().for_each(|b| self.table_bar(s, b));
            }
            let mut drawn = 0;
            for halo in pl.frags.iter().filter(|f| f.line as usize == li).flat_map(|f| quire_layout::soft_copies(&pl, f)) {
                draw_halo(s, &halo, pp.x, baseline);
            }
            // (Unless it was placed with its line.)
            let hyphen = printed.as_ref().is_some_and(|p| p.glyphs.last().is_some_and(|g| g.cluster as usize == sh.clusters.len()));
            // Word writes a line in the order of its text, with fields, note numbers and leaders at
            // their places in it (read from its PDFs). It's also how the text is copied.
            let mut pieces: Vec<(u32, OnLine)> = (pl.leaders.iter().filter(|l| l.line as usize == li && !(hyphen && l.ends_line())).map(|l| (l.at, OnLine::Leader(l))))
                .chain(pl.frags.iter().filter(|f| f.line as usize == li).map(|f| (f.bytes.start, OnLine::Text(f))))
                .chain(pl.objs.iter().filter(|o| o.line as usize == li).map(|o| (o.at, OnLine::Object(o))))
                .collect();
            pieces.sort_by_key(|p| p.0);
            for (_, piece) in pieces {
                let f = match piece {
                    OnLine::Text(f) => f,
                    OnLine::Leader(l) => {
                        self.leader(s, pp, l, baseline);
                        continue;
                    }
                    OnLine::Object(o) => {
                        self.object(s, pp, o, printed.as_ref(), baseline);
                        continue;
                    }
                };
                let baseline = baseline - f.rise;
                let st = &sh.styles[f.style as usize];
                let x = pp.printed_x(f.x, self.turned);
                let own = pl.clusters_of(f);
                let marked = !own.is_empty() && marked[own.start - line.clusters.start as usize];
                if let Some(c) = st.highlight
                    && (!marked || st.shaded)
                    && !printed.as_ref().is_some_and(|p| pp.printed_shading(p, f).is_some())
                    && let Some((x, y, w, h)) = quire_layout::highlight_box(&pl, f)
                {
                    shade_rect(s, pp.x + x, baseline + y, w, h, c, st.shade_pattern);
                }
                let t = f.text(sh);
                let across = quire_layout::gradient_box(&pl, f).map(|[l, t, r, b]| [pp.x + l, baseline + t, pp.x + r, baseline + b]);
                if let (Some(p), Some((_, chars))) = (&printed, &printer)
                    && p.is_placed(own.clone())
                {
                    while drawn.max(own.start) < own.end {
                        drawn = self.placed_letters(s, pp, p, chars, drawn.max(own.start), to_dots(baseline));
                    }
                } else {
                    self.text_across(s, &t, st, x, baseline, across);
                }
                if st.underline != Underline::None && !(marked && st.bar_lined()) {
                    self.underline(s, st, &quire_layout::underline_spans(&pl, f, st.underline), pp.x, baseline);
                }
                for m in quire_layout::emphasis_marks(&pl, f) {
                    let mut pb = PathBuilder::new();
                    for (i, p) in m.points.iter().enumerate() {
                        let (px, py) = (pp.x + p[0], baseline + p[1]);
                        if i == 0 { pb.move_to(px, py) } else { pb.line_to(px, py) }
                    }
                    pb.close();
                    let Some(path) = pb.finish() else { continue };
                    let paint = color(st.color);
                    match m.stroke {
                        Some(width) => {
                            s.set_fill(None);
                            s.set_stroke(Some(Stroke { paint, width, ..Default::default() }));
                        }
                        None => {
                            s.set_stroke(None);
                            s.set_fill(Some(Fill { paint, ..Default::default() }));
                        }
                    }
                    s.draw_path(&path);
                    s.set_stroke(None);
                }
                if !marked {
                    self.strike(s, st, x, f.w, baseline);
                }
            }
            if let Some(p) = &printed {
                pp.rules(li, p, &marked).into_iter().for_each(|b| self.bar(s, b));
            }
        }
    }

    /// A tab's leader, or the hyphen ending a line.
    fn leader(&mut self, s: &mut Surface, pp: &ParaPlace, l: &TabLeaderPlace, baseline: f32) {
        let mut st = pp.layout.shaped.styles[l.style as usize].clone();
        // (The printed-cursor rule is measured left-to-right; right-to-left leaders keep
        // the layout grid, which loses no dots there.)
        if !self.turned && !pp.layout.geom.bidi && let Some((cursor, t, advances, starts)) = l.printed(pp.edge(), pp.layout.printed(l.line as usize)) {
            if self.placed_text(s, &t, &st, dots_to_points(cursor), baseline, Advances::Each(&advances), &starts) {
                return;
            }
        }
        let (x, t, extra) = l.on_page(pp.x);
        if !self.turned && let Some(pitch) = l.pitch() {
            // Word prints leaders 32 characters at a time, even if their grid pitch
            // equals the font advance (`docs/research/word-text.md`).
            let starts: Vec<usize> = (0..t.chars().count()).step_by(32).collect();
            if self.placed_text(s, &t, &st, pp.printed_x(x, false), baseline, Advances::Step(pitch), &starts) {
                return;
            }
        }
        st.letter_spacing += extra / st.scale_x;
        self.text(s, &t, &st, pp.printed_x(x, self.turned), baseline);
    }

    /// What stands on a line as one letter: a picture, a field's result, a formula.
    fn object(&mut self, s: &mut Surface, pp: &ParaPlace, o: &ObjPlace, printed: Option<&PrintedLine>, baseline: f32) {
        let pl = &pp.layout;
        let sh = &pl.shaped;
        let baseline = baseline - o.rise;
        match sh.objects.get(o.index as usize) {
            Some(ObjBox::Image { media, crop, adjust, floating: false, .. }) => {
                let Some(([ix, iy, iw, ih], cut)) = pp.inline_picture(o) else { return };
                let (media, adjust) = (media.clone(), *adjust);
                let clipped = cut.and_then(|[left, top, right, bottom]| Rect::from_ltrb(left, top, right.max(left + 0.01), bottom)).and_then(|r| { let mut pb = PathBuilder::new(); pb.push_rect(r); pb.finish() });
                if let Some(c) = &clipped { s.push_clip_path(c, &FillRule::NonZero); }
                self.draw_image(s, &media, ix, iy, iw, ih, *crop, &adjust);
                if clipped.is_some() { s.pop(); }
            }
            Some(ObjBox::Text { text, style, .. }) => {
                let st = sh.styles[*style as usize].clone();
                let x = pp.text_object_x(printed, o.index, o.x);
                let advances = ParaPlace::field_advances(printed, o);
                let words = o.field_words.as_ref().map_or(&**text, |w| &w.text);
                // (Word cuts a field's result as it does ordinary text.)
                let chars: Vec<char> = words.chars().collect();
                let starts = quire_place::pdf::operations(&chars, 0..chars.len(), &[0], !pl.geom.legacy, |_| false);
                if self.turned || !self.placed_text(s, words, &st, x, baseline, Advances::Each(&advances), &starts) {
                    self.text_across(s, words, &st, x, baseline, None);
                }
            }
            Some(ObjBox::Math { parts, .. } | ObjBox::Ruby { parts, .. }) => {
                let ruby = matches!(sh.objects.get(o.index as usize), Some(ObjBox::Ruby { .. }));
                let x0 = pp.x + o.x;
                let mut ink = parts.iter().find_map(|(_, _, p)| if let Piece::Text(_, st) = p { Some(st.color) } else { None }).unwrap_or(Rgb::BLACK);
                for (px, py, piece) in parts.iter() {
                    let (x, y) = (x0 + px, baseline + py);
                    match piece {
                        Piece::Text(t, st) => {
                            let (t, st) = (t.to_string(), st.clone());
                            if ruby {
                                self.text(s, &t, &st, x, y);
                            } else {
                                self.text_across(s, &t, &st, x, y, None);
                            }
                        }
                        Piece::Ink(c) => ink = *c,
                        // A formula's bars stand on whole printer dots, edges rounded
                        // separately: Word's fraction bar at 12 pt is 7 dots thick
                        // (measured in Word), not the exact 6.5.
                        Piece::Rule(w, h) if !self.turned && *w > 0.0 && *h > 0.0 => {
                            let (l, t) = (to_dots(x), to_dots(y));
                            let edges = [l, to_dots(x + w).max(l + 1), t, t + to_dots(*h).max(1)];
                            let [x, y, w, h] = self.on_page(edges, || self.page.0.bar(edges).map(|v| v.parse::<f32>().unwrap_or_default()));
                            if let Some(rect) = Rect::from_xywh(x, y, w, h) {
                                let mut pb = PathBuilder::new();
                                pb.push_rect(rect);
                                if let Some(path) = pb.finish() {
                                    s.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, self.page.1));
                                    s.set_stroke(None);
                                    s.set_fill(Some(Fill { paint: color(ink), ..Default::default() }));
                                    s.draw_path(&path);
                                    s.pop();
                                }
                            }
                        }
                        Piece::Rule(w, h) => fill_rect(s, x, y, *w, *h, ink),
                        Piece::Fill(pts) => draw_poly(s, pdf_page_h(s, self.page.1), [x, y], pts, &[], true, Some(ink.0 << 8 | 0xFF), None),
                        Piece::Line(pts, w) => {
                            let mut pb = PathBuilder::new();
                            for (i, p) in pts.iter().enumerate() {
                                if i == 0 {
                                    pb.move_to(x + p[0], y + p[1]);
                                } else {
                                    pb.line_to(x + p[0], y + p[1]);
                                }
                            }
                            if let Some(path) = pb.finish() {
                                s.set_fill(None);
                                s.set_stroke(Some(Stroke { paint: color(ink), width: w.max(0.3), ..Default::default() }));
                                s.draw_path(&path);
                                s.set_stroke(None);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Draws a DrawingML outer shadow (`a:outerShdw`) behind a picture.
    #[allow(clippy::too_many_arguments)]
    fn draw_image_shadow(
        &mut self,
        s: &mut Surface,
        media: &Arc<str>,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        crop: [f32; 4],
        adjust: &quire_model::ImageAdjust,
        sh: quire_model::ShapeShadow,
    ) {
        let (sx, sy, sw, sh_h) = sh.rect(x, y, w, h);
        let sh_alpha = ((sh.color & 0xFF) as f32 / 255.0) * (1.0 - adjust.transparency.clamp(0.0, 1.0));
        if sw <= 0.1 || sh_h <= 0.1 || sh_alpha <= 0.0 {
            return;
        }
        let Some((rw, rh, px)) = self.decode_media(media) else {
            let rgba = (sh.color & 0xFFFF_FF00) | (sh_alpha * 255.0).round() as u32;
            fill_rect_rgba(s, sx, sy, sw, sh_h, rgba);
            return;
        };
        let (rw, rh) = (rw as usize, rh as usize);
        if rw == 0 || rh == 0 {
            return;
        }
        let cx0 = ((crop[0].clamp(0.0, 0.99)) * rw as f32).floor() as usize;
        let cy0 = ((crop[1].clamp(0.0, 0.99)) * rh as f32).floor() as usize;
        let cx1 = (((1.0 - crop[2]).clamp(0.01, 1.0)) * rw as f32).ceil() as usize;
        let cy1 = (((1.0 - crop[3]).clamp(0.01, 1.0)) * rh as f32).ceil() as usize;
        let (cx1, cy1) = (cx1.clamp(cx0 + 1, rw), cy1.clamp(cy0 + 1, rh));
        let (cw, ch) = (cx1 - cx0, cy1 - cy0);

        let mut has_alpha = false;
        for row in cy0..cy1 {
            for col in cx0..cx1 {
                if px[(row * rw + col) * 4 + 3] < 250 {
                    has_alpha = true;
                    break;
                }
            }
            if has_alpha {
                break;
            }
        }
        if !has_alpha && sh.blur <= 0.5 {
            let rgba = (sh.color & 0xFFFF_FF00) | (sh_alpha * 255.0).round() as u32;
            fill_rect_rgba(s, sx, sy, sw, sh_h, rgba);
            return;
        }

        // Build a compact alpha silhouette (with optional Gaussian blur) for transparent or soft shadows.
        let max_dim = 256usize;
        let (mut bw, mut bh) = if cw.max(ch) > max_dim {
            let scale = max_dim as f32 / cw.max(ch) as f32;
            (((cw as f32 * scale).round() as usize).max(1), ((ch as f32 * scale).round() as usize).max(1))
        } else {
            (cw, ch)
        };
        if sh.blur > 0.5 && bw.max(bh) < 96 {
            let scale = 96.0 / bw.max(bh) as f32;
            bw = ((bw as f32 * scale).round() as usize).max(1);
            bh = ((bh as f32 * scale).round() as usize).max(1);
        }
        let (rx, ry, pad_x, pad_y) = if sh.blur > 0.5 {
            let rx = ((sh.blur * 0.45 * bw as f32 / sw).round() as usize).clamp(1, 24);
            let ry = ((sh.blur * 0.45 * bh as f32 / sh_h).round() as usize).clamp(1, 24);
            (rx, ry, (rx * 3).min(48), (ry * 3).min(48))
        } else {
            (0, 0, 0, 0)
        };
        let (tw, th) = (bw + pad_x * 2, bh + pad_y * 2);
        let mut alpha = vec![0.0f32; tw * th];
        for y_i in 0..bh {
            let src_y = cy0 + (y_i * ch / bh).min(ch - 1);
            for x_i in 0..bw {
                let src_x = cx0 + (x_i * cw / bw).min(cw - 1);
                alpha[(y_i + pad_y) * tw + (x_i + pad_x)] = px[(src_y * rw + src_x) * 4 + 3] as f32 / 255.0;
            }
        }
        if rx > 0 || ry > 0 {
            let mut tmp = vec![0.0f32; tw * th];
            for _ in 0..3 {
                box_blur_1d(&alpha, &mut tmp, tw, th, rx, true);
                box_blur_1d(&tmp, &mut alpha, tw, th, ry, false);
            }
        }
        let (cr, cg, cb) = ((sh.color >> 24) as u8, (sh.color >> 16) as u8, (sh.color >> 8) as u8);
        let mut out = Vec::with_capacity(tw * th * 4);
        for a in alpha {
            out.extend_from_slice(&[cr, cg, cb, (a * sh_alpha * 255.0).round().clamp(0.0, 255.0) as u8]);
        }
        let pad_pt_x = pad_x as f32 * sw / bw as f32;
        let pad_pt_y = pad_y as f32 * sh_h / bh as f32;
        let draw_w = (sw + pad_pt_x * 2.0).max(0.1);
        let draw_h = (sh_h + pad_pt_y * 2.0).max(0.1);
        if let Some(size) = Size::from_wh(draw_w, draw_h) {
            let img = Image::from_rgba8(out, tw as u32, th as u32);
            s.push_transform(&Transform::from_translate(sx - pad_pt_x, sy - pad_pt_y));
            s.draw_image(img, size);
            s.pop();
        }
    }

    /// One layer of the effects of a picture at `(x, y)`.
    fn draw_layer(&mut self, s: &mut Surface, media: &Arc<str>, x: f32, y: f32, (adjust, [dx, dy, w, h]): &(quire_model::ImageAdjust, [f32; 4])) {
        let (Some(img), Some(size)) = (self.adjusted(media, adjust, *w, *h), Size::from_wh(*w, *h)) else { return };
        s.push_transform(&Transform::from_translate(x + dx, y + dy));
        s.draw_image(img, size);
        s.pop();
    }

    /// The raster picture cropped to the whole source pixels Word keeps for `a:srcRect`,
    /// preserving Word's data format (Q75 JPEG, lossless/black-matted PNG, `/Indexed` GIF)
    /// and downsampling pictures via Word's 2-pass Fant + sub-pixel crop rule
    /// (large) or point bilinear (small) when triggered.
    fn cropped_raster(
        &mut self,
        media: &Arc<str>,
        adjust: &quire_model::ImageAdjust,
        crop: [f32; 4],
        w: f32,
        h: f32,
    ) -> Option<Image> {
        let tw_x = (f64::from(w) * 20.0).round().max(1.0) as u32;
        let tw_y = (f64::from(h) * 20.0).round().max(1.0) as u32;
        let key: Arc<str> = format!(
            "{}\u{1f}crop{:.6},{:.6},{:.6},{:.6}|{}x{}|{}",
            media,
            crop[0],
            crop[1],
            crop[2],
            crop[3],
            tw_x,
            tw_y,
            adjust.key()
        )
        .into();
        if let Some(img) = self.images.get(&key) {
            return img.clone();
        }
        let made = if adjust.is_identity() {
            let bytes = &self.doc.media(media)?.data;
            let native = if bytes.starts_with(&[0xFF, 0xD8]) {
                picture_pixels::jpeg_resample_info(bytes).and_then(|(src, cs)| {
                    let rect = picture_pixels::crop_rect(src, crop)?;
                    let dst = picture_pixels::crop_target_size(src, rect, crop, w, h);
                    if dst != rect.size() {
                        let data: krilla::Data = bytes.to_vec().into();
                        let tag = rect.hash_tag() ^ ((u64::from(dst.0) << 32) | u64::from(dst.1)) ^ 0x4344_534A;
                        return Some(Some(Image::from_word_jpeg(
                            data,
                            src,
                            dst,
                            cs,
                            tag,
                            move |b| picture_pixels::jpeg_cropped_resized(b, rect, dst),
                        )));
                    }
                    if rect.is_full(src) {
                        return Some(None);
                    }
                    let data: krilla::Data = bytes.to_vec().into();
                    Some(Some(Image::from_word_jpeg(
                        data,
                        src,
                        rect.size(),
                        cs,
                        rect.hash_tag(),
                        move |b| picture_pixels::jpeg_cropped(b, rect),
                    )))
                })
            } else if bytes.starts_with(b"\x89PNG") {
                picture_pixels::png_lossless_info(bytes).and_then(|(src, cs, has_alpha)| {
                    let rect = picture_pixels::crop_rect(src, crop)?;
                    let dst = picture_pixels::crop_target_size(src, rect, crop, w, h);
                    if dst != rect.size()
                        && let Some((_, rs_alpha)) = picture_pixels::png_resample_info(bytes)
                    {
                        let data: krilla::Data = bytes.to_vec().into();
                        let tag = rect.hash_tag() ^ ((u64::from(dst.0) << 32) | u64::from(dst.1)) ^ 0x4344_5350;
                        return Some(Some(Image::from_word_lossless(
                            data,
                            dst,
                            krilla::image::ImageColorspace::Rgb,
                            rs_alpha,
                            tag,
                            move |b| picture_pixels::png_cropped_resized(b, rect, dst),
                        )));
                    }
                    if rect.is_full(src) {
                        return Some(None);
                    }
                    let data: krilla::Data = bytes.to_vec().into();
                    Some(Some(Image::from_word_lossless(
                        data,
                        rect.size(),
                        cs,
                        has_alpha,
                        rect.hash_tag(),
                        move |b| picture_pixels::png_lossless(b, Some(rect)),
                    )))
                })
            } else if bytes.starts_with(b"GIF8") {
                picture_pixels::gif_lossless_info(bytes).and_then(|(src, has_alpha)| {
                    let rect = picture_pixels::crop_rect(src, crop)?;
                    if rect.is_full(src) {
                        return Some(None);
                    }
                    let data: krilla::Data = bytes.to_vec().into();
                    Some(Some(Image::from_word_lossless(
                        data,
                        rect.size(),
                        krilla::image::ImageColorspace::Rgb,
                        has_alpha,
                        rect.hash_tag(),
                        move |b| picture_pixels::gif_lossless(b, Some(rect)),
                    )))
                })
            } else {
                None
            };
            match native {
                Some(Some(img)) => Some(img),
                Some(None) => self.image(media),
                None => self.cropped_raster_fallback(media, adjust, crop),
            }
        } else {
            self.cropped_raster_fallback(media, adjust, crop)
        };
        self.images.insert(key, made.clone());
        made
    }

    fn cropped_raster_fallback(&self, media: &Arc<str>, adjust: &quire_model::ImageAdjust, crop: [f32; 4]) -> Option<Image> {
        let (w, h, px) = self.decode_media(media)?;
        let rect = picture_pixels::crop_rect((w, h), crop)?;
        let (cw, ch) = rect.size();
        let mut crop_px = Vec::with_capacity((cw * ch * 4) as usize);
        for row in rect.y0..rect.y0 + ch {
            let start = ((row * w + rect.x0) * 4) as usize;
            let end = (start + cw as usize * 4).min(px.len());
            if start < end {
                crop_px.extend_from_slice(&px[start..end]);
            }
        }
        if !adjust.is_identity() {
            adjust.apply(&mut crop_px, true);
        }
        Some(Image::from_word_lossless(
            crop_px.into(),
            (cw, ch),
            krilla::image::ImageColorspace::Rgb,
            true,
            rect.hash_tag(),
            picture_pixels::rgba_black_matte,
        ))
    }

    /// An image in `(x, y, w, h)`; a cropped one is drawn whole, clipped to the box.
    #[allow(clippy::too_many_arguments)]
    fn draw_image(&mut self, s: &mut Surface, media: &Arc<str>, x: f32, y: f32, w: f32, h: f32, crop: [f32; 4], adjust: &quire_model::ImageAdjust) {
        let (layers, instead) = quire_layout::picture::layers(adjust, crop, w, h);
        let own = layers.len() - instead as usize;
        layers[..own].iter().for_each(|l| self.draw_layer(s, media, x, y, l));
        let h_box = h;
        let pdf_h = pdf_page_h(s, self.page.1);
        if adjust.effects.camera.is_some() {
        } else if let Some(part) = quire_layout::geom::picture_shadow(adjust, w, h) {
            draw_shadow(s, pdf_h, &part, x, y, w, h);
        } else if let Some(sh) = adjust.shadow {
            self.draw_image_shadow(s, media, x, y, w, h, crop, adjust, sh);
        }
        if instead {
            layers[own..].iter().for_each(|l| self.draw_layer(s, media, x, y, l));
            return;
        }
        let cropped = crop.iter().any(|c| c.abs() > 1e-4);
        let raster = self.doc.media(media).is_some_and(|m| !quire_formats::metafile::is_metafile(&m.data) && !m.data.windows(4).take(512).any(|w| w == b"<svg"));
        let untouched = || *adjust == quire_model::ImageAdjust { vml: adjust.vml, back: adjust.back, ..Default::default() };
        if !raster && !cropped && untouched() && pdf_h.is_some() && self.draw_metafile(s, media, [x, y, w, h], adjust.back) {
            return;
        }
        let (sx, sy) = (1.0 - crop[0] - crop[2], 1.0 - crop[1] - crop[3]);
        let plain_raster = cropped && raster && sx > 1e-4 && sy > 1e-4
            && adjust.cut.is_none() && adjust.layer.is_none() && adjust.shape.is_none()
            && adjust.background.is_none() && adjust.effects.camera.is_none()
            && adjust.effects.soft <= 0.0 && adjust.effects.glow.is_none() && adjust.effects.reflection.is_none();
        let (img, fx, fy, fw, fh, frame_clip) = if plain_raster {
            let Some(img) = self.cropped_raster(media, adjust, crop, w, h) else { return };
            let (il, it, ir, ib) = (crop[0].max(0.0), crop[1].max(0.0), crop[2].max(0.0), crop[3].max(0.0));
            let (scx, scy) = (w / sx, h / sy);
            let fx = x + (il - crop[0]) * scx;
            let fy = y + (it - crop[1]) * scy;
            (img, fx, fy, (1.0 - il - ir) * scx, (1.0 - it - ib) * scy, false)
        } else {
            let Some(img) = (if !cropped && adjust.is_identity() {
                self.image_for_size(media, w, h)
            } else {
                // A cropped picture is drawn whole in its uncropped frame.
                let (fw, fh) = if sx > 1e-4 && sy > 1e-4 { (w / sx, h / sy) } else { (w, h) };
                self.adjusted(media, adjust, fw, fh)
            }) else { return };
            let pixels = raster;
            let crop = if cropped && pixels { quire_layout::picture::whole_pixels(crop, img.size()) } else { crop };
            let (fx, fy, fw, fh) = quire_model::Image::uncropped(crop, x, y, w, h);
            (img, fx, fy, fw, fh, cropped)
        };
        let Some(size) = Size::from_wh(fw.max(0.1), fh.max(0.1)) else { return };
        // Turned and mirrored about the picture's centre.
        let turned = adjust.rot.abs() > 1e-3 || adjust.flip_h || adjust.flip_v;
        // DrawingML images are always clipped to their box/quad/shape; VML and `.doc` images are
        // clipped only when turned, cropped, or cut to a shape (50/50 DML, 8/8 VML in corpus).
        let clip_rect = !adjust.vml || turned || frame_clip;
        let pdf_h = pdf_page_h(s, self.page.1);
        if let Some(h_page) = pdf_h {
            let clip_path = pdf_image_clip(h_page, x, y, w, h_box, adjust, turned, clip_rect);
            let [a, b, c, d, e, f] = pdf_image_matrix(h_page, fx, fy, fw, fh, x, y, w, h_box, adjust, turned);
            s.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, h_page));
            if let Some(cp) = &clip_path {
                s.push_clip_path(cp, &FillRule::EvenOdd);
            }
            s.push_transform(&Transform::from_row(a, b, -c, -d, pre_add(e, c), pre_add(f, d)));
            s.draw_image(img, Size::from_wh(1.0, 1.0).unwrap());
            s.pop();
            if clip_path.is_some() {
                s.pop();
            }
            s.pop();
        } else {
            let clip = match quire_layout::geom::picture_clip_contours(adjust, w, h_box) {
                Some(contours) => {
                    let mut pb = PathBuilder::new();
                    for c in &contours {
                        trace(&mut pb, None, [x, y], &c.points, &c.curves, true);
                    }
                    pb.finish().or_else(|| Rect::from_xywh(x, y, 1e-3, 1e-3).and_then(|r| { let mut pb = PathBuilder::new(); pb.push_rect(r); pb.finish() }))
                }
                None => clip_rect.then(|| Rect::from_xywh(x, y, w.max(0.1), h_box.max(0.1)).and_then(|r| { let mut pb = PathBuilder::new(); pb.push_rect(r); pb.finish() })).flatten(),
            };
            if turned {
                let (cx, cy) = (x + w / 2.0, y + h_box / 2.0);
                let (sx, sy) = (if adjust.flip_h { -1.0 } else { 1.0 }, if adjust.flip_v { -1.0 } else { 1.0 });
                // x' = a·x + c·y + e, y' = b·x + d·y + f: rotation after mirroring, about (cx, cy).
                let (sn, cs) = adjust.rot.to_radians().sin_cos();
                let (a, b, c, d) = (cs * sx, sn * sx, -sn * sy, cs * sy);
                let t = Transform::from_row(a, b, c, d, cx - a * cx - c * cy, cy - b * cx - d * cy);
                s.push_transform(&t);
            }
            if let Some(c) = &clip {
                s.push_clip_path(c, &FillRule::EvenOdd);
            }
            s.push_transform(&Transform::from_translate(fx, fy));
            s.draw_image(img, size);
            s.pop();
            if clip.is_some() {
                s.pop();
            }
            if turned {
                s.pop();
            }
        }
        if let Some((o, lines, closed)) = quire_layout::geom::picture_outline(adjust, x, y, w, h_box) {
            let stroke = pen_stroke(o.pen, closed, &[], o.width.max(THINNEST));
            for line in lines {
                draw_poly(s, pdf_h, [0.0, 0.0], &line, &[], closed, None, Some((o.color, stroke.clone())));
            }
        }
    }

    fn items(&mut self, s: &mut Surface, items: &[Item]) {
        // Keep hidden paragraphs in the editable layout, but omit them from
        // the PDF text layer when the clip has no printable height.
        let visible = || {
            let mut hidden = false;
            items.iter().filter(move |it| {
                if let Item::Clip(area) = it {
                    hidden = area.is_some_and(quire_layout::empty_clip);
                }
                !hidden
            })
        };
        let mut clipped = false;
        for it in visible() {
            match it {
                Item::Rect { x, y, w, h, color, cell: Some(cell), .. } => cell.bars(*x, *y, *w, *h, *color, |b| self.table_bar(s, b)),
                Item::Rect { x, y, w, h, color, cell: None, grid: false } => fill_rect(s, *x, *y, *w, *h, *color),
                Item::Rect { x, y, w, h, color, cell: None, grid: true } => self.table_bar(s, Bar { edges: grid_edges(*x, *y, *w, *h), color: *color }),
                Item::Pattern { x, y, w, h, pattern, grid: false } => fill_pattern(s, *x, *y, *w, *h, *pattern),
                Item::Pattern { x, y, w, h, pattern, grid: true } => self.grid_pattern(s, grid_edges(*x, *y, *w, *h), *pattern),
                Item::Image { x, y, w, h, media, crop, adjust, front: false, .. } => {
                    let media = media.clone();
                    self.draw_image(s, &media, *x, *y, *w, *h, *crop, adjust);
                }
                Item::Shape { front: false, .. } => self.shape(s, it),
                Item::Clip(area) => clip_to(s, *area, &mut clipped),
                _ => {}
            }
        }
        clip_to(s, None, &mut clipped);
        for it in visible() {
            match it {
                Item::Para(pp) => self.para(s, pp),
                Item::Label { x, baseline, text, style } => self.text(s, text, style, *x, *baseline),
                Item::Clip(area) => clip_to(s, *area, &mut clipped),
                _ => {}
            }
        }
        clip_to(s, None, &mut clipped);
        // Word draws paragraph and table borders after text and run highlights, before front objects.
        for it in visible() {
            match it {
                Item::Line { x, y, w, h, color, style: quire_layout::print::Rule::Plain(style), grid: false } => {
                    for (x, y, w, h) in quire_layout::dashes(*x, *y, *w, *h, *style) {
                        fill_rect(s, x, y, w, h, *color);
                    }
                }
                Item::Line { x, y, w, h, color, style: quire_layout::print::Rule::Plain(style), grid: true } => {
                    if matches!(style.drawn(), quire_model::BorderStyle::Dotted | quire_model::BorderStyle::Dashed) {
                        for (x, y, w, h) in quire_layout::dashes(*x, *y, *w, *h, *style) {
                            fill_rect(s, x, y, w, h, *color);
                        }
                    } else {
                        self.table_bar(s, Bar { edges: grid_edges(*x, *y, *w, *h), color: *color });
                    }
                }
                Item::Line { x, y, w, h, color, style, .. } => style.bars(*x, *y, *w, *h, *color, |b| self.table_bar(s, b)),
                Item::Clip(area) => clip_to(s, *area, &mut clipped),
                _ => {}
            }
        }
        clip_to(s, None, &mut clipped);
        // Images and shapes in front of text.
        for it in visible() {
            match it {
                Item::Image { x, y, w, h, media, crop, adjust, front: true, .. } => {
                    let media = media.clone();
                    self.draw_image(s, &media, *x, *y, *w, *h, *crop, adjust);
                }
                Item::Shape { front: true, .. } => self.shape(s, it),
                _ => {}
            }
        }
    }

    /// The picture filling a part whose unturned box is `(x, y, w, h)`, inside its outline.
    #[allow(clippy::too_many_arguments)]
    fn picture_fill(&mut self, s: &mut Surface, media: &Arc<str>, part: &quire_model::ShapePart, paths: &[Vec<quire_layout::geom::Contour>], x: f32, y: f32, w: f32, h: f32) {
        let fill = part.effects.picture;
        let ([fx, fy, fw, fh], (rot, flip_h, flip_v)) = quire_layout::geom::picture_frame(part, w, h);
        let (fx, fy) = (x + fx, y + fy);
        let mut pb = PathBuilder::new();
        for c in paths.iter().flatten().filter(|c| c.fill && c.points.len() >= 3) {
            pb.move_to(x + c.points[0][0], y + c.points[0][1]);
            for p in &c.points[1..] {
                pb.line_to(x + p[0], y + p[1]);
            }
            pb.close();
        }
        // A stroke-only shape has no area for a stretched or tiled picture.
        let Some(outline) = pb.finish() else { return };
        if let Some(tile) = fill.tile {
            // Word's PDF pattern uses image pixels as its local units. Only
            // its matrix converts from those pixels to the tile's point size.
            let Some(img) = self.image(media) else { return };
            let (tw, th) = img.size();
            let (tw, th) = (tw as f32, th as f32);
            let Some(size) = Size::from_wh(tw, th) else { return };
            let (sx, sy) = (tile.size[0] / tw, tile.size[1] / th);
            let mut builder = s.stream_builder();
            let mut one = builder.surface();
            one.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, th));
            one.draw_image(img, size);
            one.pop();
            one.finish();
            let stream = builder.finish();
            // From the first tile to the turned box, about its centre, then upright in PDF space.
            let (ox, oy) = if tile.on_page {
                // The one above the box's corner, on the page's grid.
                ((fx / tile.size[0]).floor() * tile.size[0], ((fy / tile.size[1]).floor() - 1.0) * tile.size[1])
            } else {
                // Word writes the tile above the origin here too. Moving
                // its matrix by one period is visible at raster boundaries.
                (fx + tile.at[0] * fw + tile.by[0], fy + tile.at[1] * fh + tile.by[1] - tile.size[1])
            };
            let (cx, cy) = (fx + fw / 2.0, fy + fh / 2.0);
            let (sn, cs) = rot.to_radians().sin_cos();
            let (mx, my) = (if flip_h { -1.0 } else { 1.0 }, if flip_v { -1.0 } else { 1.0 });
            let (a, b, c, d) = (cs * mx, sn * mx, -sn * my, cs * my);
            let (tx, ty) = (cx + a * (ox - cx) + c * (oy - cy), cy + b * (ox - cx) + d * (oy - cy));
            let opacity = NormalizedF32::new(1.0 - fill.transparency).unwrap_or(NormalizedF32::ONE);
            if let Some(pdf_h) = pdf_page_h(s, self.page.1) {
                let mut npb = PathBuilder::new();
                for cont in paths.iter().flatten().filter(|cont| cont.fill && cont.points.len() >= 3) {
                    if let Some(corners) = cont.curves.is_empty().then(|| quire_layout::geom::box_corners(&cont.points, cont.closed)).flatten() {
                        let x0 = pdf_num(f64::from(x) + f64::from(corners[0][0]));
                        let y_bot = f64::from(y) + f64::from(corners[0][1]);
                        let y_top = f64::from(y) + f64::from(corners[2][1]);
                        let rw = pdf_num(f64::from(corners[2][0]) - f64::from(corners[0][0]));
                        let rh = pdf_num(y_bot - y_top);
                        let y0 = pdf_num(f64::from(pdf_h) - y_bot);
                        npb.move_to(x0, y0);
                        npb.line_to(x0 + rw, y0);
                        npb.line_to(x0 + rw, y0 + rh);
                        npb.line_to(x0, y0 + rh);
                        npb.close();
                    } else {
                        let map = |p: [f32; 2]| (pdf_num(f64::from(x) + f64::from(p[0])), pdf_num(f64::from(pdf_h) - (f64::from(y) + f64::from(p[1]))));
                        let (x0, y0) = map(cont.points[0]);
                        npb.move_to(x0, y0);
                        for &p in &cont.points[1..] {
                            let (px, py) = map(p);
                            npb.line_to(px, py);
                        }
                        npb.close();
                    }
                }
                if let Some(native_outline) = npb.finish() {
                    let [a, b, c, d, tx, ty] = [a * sx, -b * sx, -c * sy, d * sy, tx + c * tile.size[1], pdf_h - (ty + d * tile.size[1])]
                        .map(|v| pdf_num(f64::from(v)));
                    let transform = Transform::from_row(a, b, c, d, tx, ty);
                    let pattern = krilla::paint::Pattern { stream, transform, width: tw, height: th };
                    s.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, pdf_h));
                    s.set_fill(Some(Fill { paint: pattern.into(), opacity, rule: FillRule::NonZero }));
                    s.set_stroke(None);
                    s.draw_path(&native_outline);
                    s.pop();
                    return;
                }
            }
            let transform = Transform::from_row(a * sx, b * sx, -c * sy, -d * sy, tx + c * tile.size[1], ty + d * tile.size[1]);
            let pattern = krilla::paint::Pattern { stream, transform, width: tw, height: th };
            s.set_fill(Some(Fill { paint: pattern.into(), opacity, rule: FillRule::NonZero }));
            s.set_stroke(None);
            s.draw_path(&outline);
            return;
        }
        let adjust = quire_model::ImageAdjust { rot, flip_h, flip_v, transparency: fill.transparency, ..Default::default() };
        // An unturned rectangle needs no clip.
        let plain = part.rot == 0.0 && fill.inset.iter().all(|v| *v >= 0.0) && matches!(&part.geom, quire_model::Geom::Preset(n, _) if &**n == "rect");
        if !plain {
            s.push_clip_path(&outline, &FillRule::NonZero);
        }
        let [l, t, r, b] = fill.inset;
        // (The picture turns about the box's centre, so an uneven inset turns with it.)
        let (iw, ih) = (fw * (1.0 - l - r), fh * (1.0 - t - b));
        let (dx, dy) = ((fx + fw * l + iw / 2.0) - (fx + fw / 2.0), (fy + fh * t + ih / 2.0) - (fy + fh / 2.0));
        let (dx, dy) = (if flip_h { -dx } else { dx }, if flip_v { -dy } else { dy });
        let (sn, cs) = rot.to_radians().sin_cos();
        let (cx, cy) = (fx + fw / 2.0 + dx * cs - dy * sn, fy + fh / 2.0 + dx * sn + dy * cs);
        if iw > 0.0 && ih > 0.0 {
            self.draw_image(s, media, cx - iw / 2.0, cy - ih / 2.0, iw, ih, fill.crop, &adjust);
        }
        if !plain {
            s.pop();
        }
    }

    /// A drawing: each part's outline filled and stroked, pictures, then its text.
    fn shape(&mut self, s: &mut Surface, it: &Item) {
        let Item::Shape { x, y, w, h, drawing, text, .. } = it else { return };
        let pdf_h = pdf_page_h(s, self.page.1);
        for part in &drawing.parts {
            let [rx, ry, rw, rh] = part.rect;
            let (px, py, pw, ph) = (x + rx * w, y + ry * h, (rw * w).max(0.0), (rh * h).max(0.0));
            let mut paths = quire_layout::geom::part_paths(part, pw, ph);
            if part.effects.dots != quire_model::Dots::None {
                quire_layout::geom::snap_dots(&mut paths, part.effects.dots, [px, py], 1.0);
            }
            let lw = part.line_w.max(THINNEST);
            let clip = part.effects.clip.and_then(|[cx, cy, cw, ch]| Rect::from_xywh(x + cx * w, y + cy * h, cw * w, ch * h)).and_then(|r| { let mut pb = PathBuilder::new(); pb.push_rect(r); pb.finish() });
            if let Some(c) = &clip {
                s.push_clip_path(c, &FillRule::NonZero);
            }
            draw_shadow(s, pdf_h, part, px, py, pw, ph);
            if let Some(m) = &part.image {
                self.picture_fill(s, m, part, &paths, px, py, pw.max(0.1), ph.max(0.1));
            }
            let gradient = quire_layout::geom::painted_gradient(part);
            let closed = paths.iter().flatten().all(|c| c.closed || !c.stroke);
            for mut contours in paths {
                if let Some(f) = quire_layout::geom::take_compound_fill(part, &mut contours) {
                    draw_compound(s, pdf_h, [px, py], &mut contours.iter().map(|c| (&c.points[..], &c.curves[..])), f);
                } else if let Some(grad) = gradient.as_ref() {
                    // A real shading where Word writes one; bands only for a path
                    // gradient in boxes or outlines, which Word turns into a picture.
                    let paint = shape_gradient(part, grad, [px, py], pw, ph, pdf_h, contours.first().map_or_default(|c| c.fill_mod));
                    match paint {
                        Some(paint) => {
                            let filled = contours.iter().filter(|c| c.fill && c.points.len() >= 3).map(|c| (&c.points[..], &c.curves[..]));
                            fill_outlines_paint(s, pdf_h, [px, py], filled, Fill { paint, opacity: NormalizedF32::ONE, rule: FillRule::EvenOdd });
                        }
                        None => {
                            for (cut, col) in quire_layout::geom::compound_strips(part, &contours, grad, pw, ph) {
                                draw_compound(s, pdf_h, [px, py], &mut cut.iter().map(|c| (&c[..], &[][..])), col);
                            }
                        }
                    }
                    contours.iter_mut().for_each(|c| c.fill = false);
                }
                for c in &contours {
                    if c.fill && c.points.len() >= 3 {
                        if let Some(f) = part.fill {
                            // PDF fill closes an open contour implicitly. Word
                            // only writes an explicit close if the path has one.
                            draw_poly(s, pdf_h, [px, py], &c.points, &c.curves, c.closed, Some(c.fill_mod.apply(f)), None);
                        }
                    }
                }
                if let Some(l) = part.line {
                    let pen = |closed| {
                        let dashes = part.effects.dashes.as_deref().unwrap_or(quire_layout::geom::dash_pattern(part.effects.line_dash));
                        (l, pen_stroke(quire_layout::geom::part_pen(part), closed, dashes, lw))
                    };
                    // One without arrow heads is a single path, whatever its pieces.
                    if (part.effects.head_end, part.effects.tail_end) == Default::default() {
                        contours.retain(|c| c.stroke);
                        // (Not the letters of WordArt.)
                        let pieces = if part.effects.text_path.is_some() { 1 } else { contours.len().max(1) };
                        contours.chunks(pieces).for_each(|c| draw_outline(s, pdf_h, [px, py], c, None, Some(pen(closed))));
                        continue;
                    }
                    for c in contours.iter().filter(|c| c.stroke) {
                        let mirrored = !part.effects.pen.old && part.flip_h != part.flip_v;
                        let (points, heads) = if c.closed { (c.points.clone(), Vec::new()) } else { quire_layout::geom::arrowed(&c.points, lw, 1.0, &part.effects, mirrored) };
                        if !heads.is_empty()
                            && let Some(shaft) = shaft(quire_layout::geom::outline_dashes(&points, c.closed, &part.effects, lw).as_deref().unwrap_or(std::slice::from_ref(&points)), lw, mirrored)
                        {
                            let heads = heads.iter().map(|h| (&h.points[..], &h.curves[..]));
                            fill_outlines(s, pdf_h, [px, py], shaft.iter().map(|q| (&q[..], &[][..])).chain(heads), l, FillRule::NonZero);
                            continue;
                        }
                        let curves = if heads.is_empty() { &c.curves[..] } else { &[] };
                        draw_poly(s, pdf_h, [px, py], &points, curves, c.closed, None, Some(pen(closed)));
                        for head in heads {
                            draw_poly(s, pdf_h, [px, py], &head.points, &head.curves, true, Some(l), None);
                        }
                    }
                }
            }
            if clip.is_some() {
                s.pop();
            }
        }
        for t in text {
            if let Some(b) = t.backdrop {
                empty_picture(s, b);
            }
            let clip = t.window([*x, *y, *w, *h]).and_then(|[x, y, w, h]| Rect::from_xywh(x, y, w, h)).and_then(|r| { let mut pb = PathBuilder::new(); pb.push_rect(r); pb.finish() });
            if let Some(c) = &clip {
                s.push_clip_path(c, &FillRule::NonZero);
            }
            if t.upright() {
                let grouped = std::mem::replace(&mut self.grouped, t.backdrop.is_some());
                self.items(s, &t.items);
                self.grouped = grouped;
                if clip.is_some() {
                    s.pop();
                }
                continue;
            }
            // Turned and stretched about the part's centre.
            for tr in [Transform::from_translate(t.cx, t.cy), Transform::from_rotate(t.rot), Transform::from_scale(t.scale[0], t.scale[1]), Transform::from_translate(-t.cx, -t.cy)] {
                s.push_transform(&tr);
            }
            let turned = std::mem::replace(&mut self.turned, true);
            self.items(s, &t.items);
            self.turned = turned;
            for _ in 0..4 + clip.is_some() as usize {
                s.pop();
            }
        }
    }
}

/// Renders `layout` (made from `doc` by `engine`) as a PDF.
pub fn export(doc: &Doc, layout: &DocLayout, engine: &mut Engine) -> Result<Vec<u8>, String> {
    export_pages(doc, layout, engine, None)
}

/// Collects target `(w, h)` across all uncropped, unadjusted drawings of each
/// raster so repeated uses share a single dominant XObject when
/// one occurrence's target dominates all others on both axes (Word P8 rule).
fn compute_dominant_targets(doc: &Doc, layout: &DocLayout, indices: &[usize]) -> HashMap<Arc<str>, (u32, u32)> {
    let mut uses: HashMap<Arc<str>, Vec<(u32, u32)>> = HashMap::new();
    let mut record = |media: &Arc<str>, w: f32, h: f32, crop: [f32; 4], adjust: &quire_model::ImageAdjust| {
        if crop.iter().any(|c| c.abs() > 1e-4) || !adjust.is_identity() {
            return;
        }
        let Some(m) = doc.media(media) else { return };
        let Some(src) = picture_pixels::probe_raster_size(&m.data) else { return };
        let target = picture_pixels::target_size(src, w, h);
        uses.entry(media.clone()).or_default().push(target);
    };
    fn walk_items(
        items: &[Item],
        record: &mut impl FnMut(&Arc<str>, f32, f32, [f32; 4], &quire_model::ImageAdjust),
    ) {
        let identity = quire_model::ImageAdjust::default();
        for it in items {
            match it {
                Item::Image { w, h, media, crop, adjust, .. } => {
                    record(media, *w, *h, *crop, adjust);
                }
                Item::Para(pp) => {
                    if let Some((label, _)) = &pp.layout.label
                        && let Some((media, lh)) = &label.picture
                    {
                        record(media, label.width, *lh, [0.0; 4], &identity);
                    }
                    let sh = &pp.layout.shaped;
                    for o in &pp.layout.objs {
                        if !pp.lines.contains(&o.line) {
                            continue;
                        }
                        if let Some(ObjBox::Image { dw, dh, media, crop, adjust, floating: false, .. }) =
                            sh.objects.get(o.index as usize)
                        {
                            record(media, *dw, *dh, *crop, adjust);
                        }
                    }
                }
                Item::Shape { w, h, drawing, text, .. } => {
                    for part in &drawing.parts {
                        if let Some(media) = &part.image {
                            let [_, _, rw, rh] = part.rect;
                            let (pw, ph) = ((rw * w).max(0.1), (rh * h).max(0.1));
                            let fill = part.effects.picture;
                            if fill.tile.is_none() {
                                let ([_, _, fw, fh], _) = quire_layout::geom::picture_frame(part, pw, ph);
                                let [l, t, r, b] = fill.inset;
                                let (iw, ih) = (fw * (1.0 - l - r), fh * (1.0 - t - b));
                                if iw > 0.0 && ih > 0.0 {
                                    let adj = quire_model::ImageAdjust {
                                        transparency: fill.transparency,
                                        ..Default::default()
                                    };
                                    record(media, iw, ih, fill.crop, &adj);
                                }
                            }
                        }
                    }
                    for st in text {
                        walk_items(&st.items, record);
                    }
                }
                _ => {}
            }
        }
    }
    for &i in indices {
        let page = &layout.pages[i];
        let mut header = page.hf_items.as_slice();
        if let Some(Item::Image { media, src: None, .. }) = header.first()
            && doc.settings.background_tile.as_ref().is_some_and(|(name, _, _)| name == media)
        {
            let n = header.iter().take_while(|it| matches!(it, Item::Image { media: m, src: None, .. } if m == media)).count();
            header = &header[n..];
        }
        walk_items(header, &mut record);
        walk_items(&page.items, &mut record);
    }
    let mut dominant = HashMap::new();
    for (media, list) in uses {
        if let Some(&dom) = list.iter().find(|&&(dw, dh)| list.iter().all(|&(uw, uh)| dw >= uw && dh >= uh)) {
            dominant.insert(media, dom);
        }
    }
    dominant
}

/// Renders selected 0-based `pages` (`None` = all pages) of `layout` as a PDF.
pub fn export_pages(doc: &Doc, layout: &DocLayout, engine: &mut Engine, pages: Option<&[usize]>) -> Result<Vec<u8>, String> {
    let mut pdf = Document::new();
    let indices: Vec<usize> = match pages {
        Some(list) => list.iter().copied().filter(|&i| i < layout.pages.len()).collect(),
        None => (0..layout.pages.len()).collect(),
    };
    if indices.is_empty() {
        return Err("No pages selected.".into());
    }
    let dominant_targets = compute_dominant_targets(doc, layout, &indices);
    let mut ctx = Ctx { doc, engine, fonts: HashMap::new(), images: HashMap::new(), metafiles: HashMap::new(), dominant_targets, turned: false, grouped: false, page: (quire_place::pdf::Page::new(12240.0, 15840.0), 792.0) };
    for i in indices {
        let page = &layout.pages[i];
        // Pages are whole dots too: A4 is 595.32 by 841.92 pt.
        let [width, height] = [page.w, page.h].map(|pt| quire_place::pdf::font_size(to_dots(pt)));
        let settings = PageSettings::from_wh(width, height).ok_or("bad page size")?.with_rgb_group(true);
        let twips = |pt: f32| f64::from((pt * 20.0).round());
        ctx.page = (quire_place::pdf::Page::new_oriented(twips(page.w), twips(page.h), page.landscape), height);
        let mut p = pdf.start_page_with(settings);
        let mut s = p.surface();
        // Word prints the page tiles as one upright PDF pattern, one unit per
        // pixel. The pattern itself is the page fill; there is no solid underlay
        // (ooxmlexport__fill and ooxmlexport__tdf126533_pageBitmap).
        let mut header = page.hf_items.as_slice();
        let mut background = doc.settings.print_page_color().map(color);
        if let Some(Item::Image { media, w, h, src: None, .. }) = header.first()
            && doc.settings.background_tile.as_ref().is_some_and(|(name, _, _)| name == media)
            && let Some(img) = ctx.image(media)
        {
            let (cols, rows) = img.size();
            let (cols, rows) = (cols as f32, rows as f32);
            if let Some(size) = Size::from_wh(cols, rows) {
                let mut builder = s.stream_builder();
                let mut one = builder.surface();
                one.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, rows));
                one.draw_image(img, size);
                one.pop();
                one.finish();
                let scale = |points: f32, pixels: f32| pdf_num(f64::from(points) / f64::from(pixels));
                let transform = Transform::from_row(scale(*w, cols), 0.0, 0.0, -scale(*h, rows), 0.0, 0.0);
                background = Some(krilla::paint::Pattern { stream: builder.finish(), transform, width: cols, height: rows }.into());
                let n = header.iter().take_while(|it| matches!(it, Item::Image { media: m, src: None, .. } if m == media)).count();
                header = &header[n..];
            }
        }
        if let Some(paint) = background
            && let Some(clip) = box_path(0.0, 0.0, width, height)
            && let Some(fill) = box_path(0.0, 0.0, width + 0.13, height + 0.13)
        {
            // Word clips and overshoots the MediaBox for either kind of paint
            // so edge pixels render at full coverage (px_bg_letter, px_bg_a4).
            s.push_clip_path(&clip, &FillRule::EvenOdd);
            s.set_fill(Some(Fill { paint, ..Default::default() }));
            s.set_stroke(None);
            s.draw_path(&fill);
            s.pop();
        }
        ctx.items(&mut s, header);
        if page.vertical {
            s.push_transform(&Transform::from_translate(page.w, 0.0));
            s.push_transform(&Transform::from_rotate(90.0));
        }
        ctx.turned = page.vertical;
        ctx.items(&mut s, &page.items);
        ctx.turned = false;
        if page.vertical {
            s.pop();
            s.pop();
        }
        ctx.items(&mut s, &page.border_items);
        s.finish();
        p.finish();
    }
    pdf.finish().map_err(|e| format!("PDF: {e:?}"))
}

/// A colour (`0xRRGGBBAA`) as paint and opacity.
fn paint(c: u32) -> (krilla::paint::Paint, NormalizedF32) {
    (paint_u8((c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8), NormalizedF32::new((c & 255) as f32 / 255.0).unwrap_or(NormalizedF32::ONE))
}

/// The thinnest outline of a shape or picture, in points (measured in Word).
const THINNEST: f32 = 0.14;

fn line_cap(end: PenEnd) -> LineCap {
    match end {
        PenEnd::Flat => LineCap::Butt,
        PenEnd::Round => LineCap::Round,
        PenEnd::Sharp => LineCap::Square,
    }
}

fn line_join(end: PenEnd) -> LineJoin {
    match end {
        PenEnd::Flat => LineJoin::Bevel,
        PenEnd::Round => LineJoin::Round,
        PenEnd::Sharp => LineJoin::Miter,
    }
}

/// Word formats PDF path and image operands as `f32` to 5 significant digits, rounding exact
/// halfway ties away from zero (measured in Word: `px_oval_ties` `612.125 -> 612.13`,
/// `552.125 -> 552.13`; `dml-shape-fillpattern` `243.125 -> 243.13`; `tdf137850` `296.625 -> 296.63`).
fn pdf_num(v: f64) -> f32 {
    if v.abs() < 1e-9 || !v.is_finite() {
        return 0.0;
    }
    let v = f64::from(v as f32);
    let places = (4 - v.abs().log10().floor() as i32).max(0);
    let scale = 10f64.powi(places);
    ((v * scale).round() / scale) as f32
}

/// Returns `Some(page_h)` when no outer transform (e.g. rotated text box or vertical page) is
/// active on `s`, so paths and images can be written directly in PDF bottom-up coordinates without
/// krilla's Y-flipping `1 0 0 -1 0 H cm` matrix (Word never emits a Y-flipping CTM).
fn pdf_page_h(s: &Surface, page_h: f32) -> Option<f32> {
    (s.cur_transform() == Transform::identity()).then_some(page_h)
}

/// The 6-entry PDF `cm` matrix for an image box `(fx, fy, fw, fh)` rotated/mirrored about
/// `(x + w/2, y + h/2)`, rounded to Word's 5 significant digits.
#[allow(clippy::too_many_arguments)]
fn pdf_image_matrix(page_h: f32, fx: f32, fy: f32, fw: f32, fh: f32, x: f32, y: f32, w: f32, h: f32, adjust: &quire_model::ImageAdjust, turned: bool) -> [f32; 6] {
    if !turned {
        return [
            pdf_num(f64::from(fw)),
            0.0,
            0.0,
            pdf_num(f64::from(fh)),
            pdf_num(f64::from(fx)),
            pdf_num(f64::from(page_h) - f64::from(fy) - f64::from(fh)),
        ];
    }
    let (cx, cy) = (f64::from(x) + f64::from(w) / 2.0, f64::from(y) + f64::from(h) / 2.0);
    let sx = if adjust.flip_h { -1.0 } else { 1.0 };
    let sy = if adjust.flip_v { -1.0 } else { 1.0 };
    let (sn, cs) = f64::from(adjust.rot).to_radians().sin_cos();
    let (ta, tb, tc, td) = (cs * sx, sn * sx, -sn * sy, cs * sy);
    let (te, tf) = (cx - ta * cx - tc * cy, cy - tb * cx - td * cy);
    let (fx, fy, fw, fh) = (f64::from(fx), f64::from(fy), f64::from(fw), f64::from(fh));
    [
        pdf_num(ta * fw),
        pdf_num(-tb * fw),
        pdf_num(-tc * fh),
        pdf_num(td * fh),
        pdf_num(ta * fx + tc * (fy + fh) + te),
        pdf_num(f64::from(page_h) - (tb * fx + td * (fy + fh) + tf)),
    ]
}

/// Returns `p` near `target + delta` such that `p - delta` hits `target` as closely as `f32` allows
/// when krilla composes `draw_image`'s unit Y-flip `(1, 0, 0, -1, 0, 1)`.
fn pre_add(target: f32, delta: f32) -> f32 {
    let sum = target + delta;
    let err = (sum - delta) - target;
    if err > 0.0 {
        let down = sum.next_down();
        if ((down - delta) - target).abs() < err.abs() {
            return down;
        }
    } else if err < 0.0 {
        let up = sum.next_up();
        if ((up - delta) - target).abs() < err.abs() {
            return up;
        }
    }
    sum
}

/// Word's image clip path in native PDF bottom-up coordinates with 5 significant digits:
/// shape contours (preserving Bézier curves) when `adjust.shape` is set, the rotated 4-corner
/// quad when turned, or the upright `(x, y, w, h)` rectangle when `clip_rect` is set (`px_img_*`).
#[allow(clippy::too_many_arguments)]
fn pdf_image_clip(page_h: f32, x: f32, y: f32, w: f32, h: f32, adjust: &quire_model::ImageAdjust, turned: bool, clip_rect: bool) -> Option<krilla::geom::Path> {
    let (cx, cy) = (f64::from(x) + f64::from(w) / 2.0, f64::from(y) + f64::from(h) / 2.0);
    let sx = if adjust.flip_h { -1.0 } else { 1.0 };
    let sy = if adjust.flip_v { -1.0 } else { 1.0 };
    let (sn, cs) = f64::from(adjust.rot).to_radians().sin_cos();
    let (ta, tb, tc, td) = (cs * sx, sn * sx, -sn * sy, cs * sy);
    let (te, tf) = (cx - ta * cx - tc * cy, cy - tb * cx - td * cy);
    let map = |px: f64, py: f64| {
        let (tx, ty) = if turned { (ta * px + tc * py + te, tb * px + td * py + tf) } else { (px, py) };
        (pdf_num(tx), pdf_num(f64::from(page_h) - ty))
    };

    if let Some(mut contours) = quire_layout::geom::picture_clip_contours(adjust, w, h) {
        let mut pb = PathBuilder::new();
        for c in &mut contours {
            for p in c.places_mut() {
                let (px, py) = (f64::from(x) + f64::from(p[0]), f64::from(y) + f64::from(p[1]));
                let (mx, my) = map(px, py);
                *p = [mx, my];
            }
            trace(&mut pb, None, [0.0, 0.0], &c.points, &c.curves, true);
        }
        // (A shape that's only a line shows none of its picture.)
        return pb.finish().or_else(|| {
            let (x0, y0) = map(f64::from(x), f64::from(y));
            Rect::from_xywh(x0, y0, 1e-3, 1e-3).and_then(|r| { let mut pb = PathBuilder::new(); pb.push_rect(r); pb.finish() })
        });
    }
    if !clip_rect {
        return None;
    }

    let mut pb = PathBuilder::new();
    if !turned {
        let x0 = pdf_num(f64::from(x));
        let rw = pdf_num(f64::from(w.max(0.1)));
        let rh = pdf_num(f64::from(h.max(0.1)));
        let y0 = pdf_num(f64::from(page_h) - f64::from(y) - f64::from(h.max(0.1)));
        pb.move_to(x0, y0);
        pb.line_to(x0 + rw, y0);
        pb.line_to(x0 + rw, y0 + rh);
        pb.line_to(x0, y0 + rh);
        pb.close();
    } else {
        let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        let (x0, y0) = map(f64::from(corners[0][0]), f64::from(corners[0][1]));
        pb.move_to(x0, y0);
        for &[cx, cy] in &corners[1..] {
            let (px, py) = map(f64::from(cx), f64::from(cy));
            pb.line_to(px, py);
        }
        pb.close();
    }
    pb.finish()
}

/// The stroke of an outline `width` wide with `dashes` in line widths, still without its colour.
fn pen_stroke(pen: LinePen, closed: bool, dashes: &[f32], width: f32) -> Stroke {
    let (cap, join, dashes) = quire_layout::geom::outline_pen(pen, closed, dashes, width);
    let dashes: Vec<f32> = dashes.into_iter().map(|d| pdf_num(f64::from(d))).collect();
    let dash = (!dashes.is_empty()).then_some(StrokeDash { array: dashes, offset: 0.0 });
    Stroke { width: pdf_num(f64::from(width)), line_cap: line_cap(cap), line_join: line_join(join), dash, ..Default::default() }
}

/// An outline from `[px, py]`, filled and stroked.
#[allow(clippy::too_many_arguments)]
fn draw_poly(s: &mut Surface, page_h: Option<f32>, [px, py]: [f32; 2], pts: &[[f32; 2]], curves: &[Curve], closed: bool, fill_col: Option<u32>, stroke_col: Option<(u32, Stroke)>) {
    if pts.len() < 2 {
        return;
    }
    let mut pb = PathBuilder::new();
    let around = curves.is_empty().then(|| quire_layout::geom::box_corners(pts, closed)).flatten();
    if let (Some(h), Some(c)) = (page_h, around) {
        // Upright rectangles in Word are `x y w h re` with 5-sig-fig operands (`px_rects`).
        // Tracing `(x0, y0) -> (x0+rw, y0+rh)` produces identical vertices without a Y-flip CTM.
        let x0 = pdf_num(f64::from(px) + f64::from(c[0][0]));
        let y_bot = f64::from(py) + f64::from(c[0][1]);
        let y_top = f64::from(py) + f64::from(c[2][1]);
        let rw = pdf_num(f64::from(c[2][0]) - f64::from(c[0][0]));
        let rh = pdf_num(y_bot - y_top);
        let y0 = pdf_num(f64::from(h) - y_bot);
        pb.move_to(x0, y0);
        pb.line_to(x0 + rw, y0);
        pb.line_to(x0 + rw, y0 + rh);
        pb.line_to(x0, y0 + rh);
        pb.close();
    } else {
        trace(&mut pb, page_h, [px, py], around.as_ref().map_or(pts, |a| &a[..]), curves, closed);
    }
    paint_path(s, page_h, pb, fill_col, stroke_col);
}

/// The pieces of one path from `at`, filled and stroked together.
fn draw_outline(s: &mut Surface, page_h: Option<f32>, at: [f32; 2], contours: &[Contour], fill_col: Option<u32>, stroke_col: Option<(u32, Stroke)>) {
    if let [c] = contours {
        return draw_poly(s, page_h, at, &c.points, &c.curves, c.closed, fill_col, stroke_col);
    }
    let mut pb = PathBuilder::new();
    contours.iter().for_each(|c| trace(&mut pb, page_h, at, &c.points, &c.curves, c.closed));
    paint_path(s, page_h, pb, fill_col, stroke_col);
}

fn paint_path(s: &mut Surface, page_h: Option<f32>, pb: PathBuilder, fill_col: Option<u32>, stroke_col: Option<(u32, Stroke)>) {
    let Some(path) = pb.finish() else { return };
    let fill = fill_col.map(|f| {
        let (paint, opacity) = paint(f);
        Fill { paint, opacity, ..Default::default() }
    });
    let stroke = stroke_col.map(|(l, stroke)| {
        let (paint, opacity) = paint(l);
        Stroke { paint, opacity, ..stroke }
    });
    if fill.is_none() && stroke.is_none() {
        return;
    }
    if let Some(h) = page_h {
        s.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, h));
    }
    s.set_fill(fill);
    s.set_stroke(stroke);
    s.draw_path(&path);
    s.set_stroke(None);
    if page_h.is_some() {
        s.pop();
    }
}

/// Outlines filled together, with holes where they overlap.
fn draw_compound<'a>(s: &mut Surface, page_h: Option<f32>, at: [f32; 2], outlines: &mut dyn Iterator<Item = (&'a [[f32; 2]], &'a [Curve])>, color: u32) {
    fill_outlines(s, page_h, at, outlines, color, FillRule::EvenOdd);
}

/// The outlines of straight strokes `width` wide, to fill as one with their arrow heads as Word
/// does: viewers draw a thin stroke heavier. `None` if some have a corner.
fn shaft(lines: &[Vec<[f32; 2]>], width: f32, mirrored: bool) -> Option<Vec<[[f32; 2]; 4]>> {
    let outline = |line: &Vec<[f32; 2]>| {
        let &[a, b] = &line[..] else { return None };
        let side = if mirrored { -width } else { width };
        let k = side / 2.0 / (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-3);
        let (dx, dy) = ((a[1] - b[1]) * k, (b[0] - a[0]) * k);
        Some([[a[0] - dx, a[1] - dy], [b[0] - dx, b[1] - dy], [b[0] + dx, b[1] + dy], [a[0] + dx, a[1] + dy]])
    };
    lines.iter().map(outline).collect()
}

/// Adds the outline through `points` and along its `curves` to a path.
fn trace(pb: &mut PathBuilder, page_h: Option<f32>, [x, y]: [f32; 2], points: &[[f32; 2]], curves: &[Curve], closed: bool) {
    let pt = |p: [f32; 2]| match page_h {
        Some(h) => (pdf_num(f64::from(x + p[0])), pdf_num(f64::from(h - (y + p[1])))),
        None => (x + p[0], y + p[1]),
    };
    let Some(&first) = points.first() else { return };
    let (fx, fy) = pt(first);
    pb.move_to(fx, fy);
    let mut curves = curves.iter().peekable();
    let mut i = 1;
    while let Some(&p) = points.get(i) {
        if let Some(c) = curves.next_if(|c| c.from + 1 == i)
            && let Some(&end) = points.get(c.to)
        {
            let [a, b] = c.control;
            let ((ax, ay), (bx, by), (ex, ey)) = (pt(a), pt(b), pt(end));
            pb.cubic_to(ax, ay, bx, by, ex, ey);
            i = c.to + 1;
        } else {
            let (px, py) = pt(p);
            pb.line_to(px, py);
            i += 1;
        }
    }
    if closed {
        pb.close();
    }
}

fn fill_outlines<'a>(s: &mut Surface, page_h: Option<f32>, at: [f32; 2], outlines: impl Iterator<Item = (&'a [[f32; 2]], &'a [Curve])>, color: u32, rule: FillRule) {
    let (paint, opacity) = paint(color);
    fill_outlines_paint(s, page_h, at, outlines, Fill { paint, opacity, rule });
}

fn fill_outlines_paint<'a>(s: &mut Surface, page_h: Option<f32>, [px, py]: [f32; 2], outlines: impl Iterator<Item = (&'a [[f32; 2]], &'a [Curve])>, fill: Fill) {
    let mut pb = PathBuilder::new();
    for (points, curves) in outlines.filter(|(points, _)| points.len() >= 3) {
        trace(&mut pb, page_h, [px, py], points, curves, true);
    }
    if let Some(path) = pb.finish() {
        if let Some(h) = page_h {
            s.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, h));
        }
        s.set_fill(Some(fill));
        s.set_stroke(None);
        s.draw_path(&path);
        if page_h.is_some() {
            s.pop();
        }
    }
}

/// The shadow and glow behind a part whose box is `(px, py, pw, ph)`.
fn draw_shadow(s: &mut Surface, page_h: Option<f32>, part: &quire_model::ShapePart, px: f32, py: f32, pw: f32, ph: f32) {
    let lw = part.line_w.max(THINNEST);
    // A see-through sharp shadow is drawn as a picture by `halos` below.
    if let Some(shadow) = part.effects.shadow.filter(|s| s.blur <= 0.0 && (quire_layout::halo::shadow_color(s.color, if part.fill.is_some() || part.effects.gradient.is_some() || part.image.is_some() { part.fill } else { part.line }) & 0xFF == 0xFF || part.effects.pen.old)) {
        let filled = part.fill.is_some() || part.effects.gradient.is_some() || part.image.is_some();
        let color = quire_layout::halo::shadow_color(shadow.color, if filled { part.fill } else { part.line });
        // The fill's and the outline's are one: they don't darken each other. Else each piece has the
        // opacity itself, as in Word's PDFs.
        let both = filled && shadow.outline && part.line.is_some();
        if both {
            s.push_opacity(NormalizedF32::new((color & 0xFF) as f32 / 255.0).unwrap_or(NormalizedF32::ONE));
        }
        let color = if both { color | 0xFF } else { color };
        for path in quire_layout::halo::shadow_paths(part, &shadow, pw, ph, 1.0) {
            let fill = |c: &quire_layout::geom::Contour| c.fill && c.closed && filled;
            if path.len() > 1 {
                draw_compound(s, page_h, [px, py], &mut path.iter().filter(|c| fill(c)).map(|c| (&c.points[..], &c.curves[..])), color);
            }
            for c in &path {
                let stroke = c.stroke && part.line.is_some() && (shadow.outline || !fill(c));
                draw_poly(s, page_h, [px, py], &c.points, &c.curves, c.closed, (path.len() == 1 && fill(c)).then_some(color), stroke.then(|| (color, pen_stroke(quire_layout::geom::part_pen(part), c.closed, &[], lw))));
            }
        }
        if both {
            s.pop();
        }
    }
    for halo in quire_layout::halo::halos(part, pw, ph) {
        draw_halo(s, &halo, px, py);
    }
}

/// The see-through picture Word prints behind text boxes in groups, three dots to a pixel (measured
/// in Word). Its edges are rounded to twips, then to dots.
fn empty_picture(s: &mut Surface, edges: [f32; 4]) {
    let [l, t, r, b] = edges.map(|e| to_dots((e * 20.0 + 0.505).floor() / 20.0));
    let (w, h) = ((r - l).max(1), (b - t).max(1));
    let Some(size) = Size::from_wh(w as f32 * 0.12, h as f32 * 0.12) else { return };
    // Word loses the last pixel of a multiple of three when its arithmetic falls short of it. This
    // comes nearest to when that is (92 of 136 sides), but isn't its rule.
    let pixels = |a: i32, b: i32| ((b as f32 * 0.12 - a as f32 * 0.12) / 72.0 * 200.0).max(1.0) as u32;
    let (cols, rows) = (pixels(l, l + w), pixels(t, t + h));
    s.push_transform(&Transform::from_translate(l as f32 * 0.12, t as f32 * 0.12));
    s.draw_image(Image::from_rgba8(vec![0; (cols * rows * 4) as usize], cols, rows), size);
    s.pop();
}

/// Draws a soft copy of what's at `(x, y)`.
fn draw_halo(s: &mut Surface, halo: &quire_layout::halo::Halo, x: f32, y: f32) {
    let Some(m) = halo.mask() else { return };
    let [mx, my, mw, mh] = m.rect;
    let Some(size) = Size::from_wh(mw, mh) else { return };
    let c = halo.color.to_be_bytes();
    let rgba = m.alpha.iter().flat_map(|&a| [c[0], c[1], c[2], (a as u32 * c[3] as u32 / 255) as u8]).collect();
    s.push_transform(&Transform::from_translate(x + mx, y + my));
    s.draw_image(Image::from_rgba8(rgba, m.cols as u32, m.rows as u32), size);
    s.pop();
}

#[cfg(test)]
mod tests {
    #[test]
    fn word_pdf_numbers_and_image_matrix() {
        // Measured in Word (`px_tri_ties`, `px_oval_ties`, `px_img_rot45`).
        assert_eq!(super::pdf_num(557.55005), 557.55);
        assert_eq!(super::pdf_num(f64::from(108.6_f32 + 286.75_f32 / 2.0_f32)), 251.98);
        assert_eq!(super::pdf_num(f64::from(151.85_f32 + 83.25_f32 / 2.0_f32)), 193.48);
        assert_eq!(super::pdf_num(f64::from(419.52_f32 - 169.875_f32)), 249.64);
        assert_eq!(super::pdf_num(f64::from(792.0_f32 - 118.125_f32)), 673.88);
        assert_eq!(super::pdf_num(612.125), 612.13);
        assert_eq!(super::pdf_num(243.125), 243.13);
        assert_eq!(super::pdf_num(296.625), 296.63);
        let mut adj = quire_model::ImageAdjust::default();
        adj.rot = 45.0;
        assert_eq!(
            super::pdf_image_matrix(792.0, 144.0, 144.0, 120.0, 80.0, 144.0, 144.0, 120.0, 80.0, &adj, true),
            [84.853, -84.853, 56.569, 56.569, 133.29, 622.14]
        );
        // Rotated quad clip corners and ellipse cubic Bézier clip match Word (`px_img_rot45`, `px_img_oval`).
        assert!(super::pdf_image_clip(792.0, 144.0, 144.0, 120.0, 80.0, &adj, true, true).is_some());
        assert_eq!(super::pre_add(622.3, 36.275) - 36.275, 622.3);
        let mut oval = quire_model::ImageAdjust::default();
        oval.shape = quire_model::PictureShape::new(quire_model::Geom::Preset("ellipse".into(), Vec::new()));
        let contours = quire_layout::geom::picture_clip_contours(&oval, 160.0, 100.0).unwrap();
        assert_eq!(contours.len(), 1);
        assert_eq!(contours[0].curves.len(), 4);
        assert!(super::pdf_image_clip(792.0, 100.0, 100.0, 160.0, 100.0, &oval, false, true).is_some());
        // Uncropped upright VML images have no per-image box clip (`n777345.docx`).
        let mut vml = quire_model::ImageAdjust::default();
        vml.vml = true;
        assert!(super::pdf_image_clip(792.0, 72.0, 74.15, 11.3, 11.3, &vml, false, false).is_none());
    }

    #[test]
    fn pictures_are_cropped_to_whole_pixels() {
        let part = |crop, (w, h): (u32, u32)| {
            let [l, t, r, b] = quire_layout::picture::whole_pixels(crop, (w, h));
            let (w, h) = (w as f32, h as f32);
            [l * w, t * h, (1.0 - l - r) * w, (1.0 - t - b) * h].map(|v| (v * 100.0).round() / 100.0)
        };
        // 149.3 to 1287.6 and 244.7 to 464.7.
        assert_eq!(part([0.04912, 0.27185, 0.57646, 0.48371], (3040, 900)), [149.0, 245.0, 1138.0, 220.0]);
        assert_eq!(part([0.0, 0.0, 0.0, 0.19756], (841, 661)), [0.0, 0.0, 841.0, 530.0]);
        // One with room around it stays.
        assert_eq!(quire_layout::picture::whole_pixels([-0.1, 0.0, 0.05, 0.0], (10, 10))[0], -0.1);
    }
}

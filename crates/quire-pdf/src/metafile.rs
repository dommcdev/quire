//! Metafile pictures (EMF) as Word writes them into its PDFs: their text as text and their bitmaps as
//! images, not one picture of it all.
//!
//! Word plays a metafile into a PDF form with a grid of its own. The size below fits the forms of 38 EMFs
//! in Word's PDFs of 28 real documents (7 in 3 others are of another size, not yet understood), the rest
//! every number in the forms of the 8 documents whose EMFs have text and icons alone:
//! - The frame is `frame / 100 mm * szlDevice / szlMillimeters` pixels, with the whole millimetres, not
//!   the micrometres after them. The form is one pixel larger each way.
//! - A pixel is 1/dpi inch: the EMF+ header's dpi, or without one that of `szlDevice / szlMillimeters`.
//! - The grid has the fewest units in a pixel that make 2880 or more an inch (600 dpi: 3000).
//! - The picture is stretched to the form's size in whole pixels, and every place is then rounded to the grid.
//!
//! A file with anything else in it stays a picture: [`read`] has nothing for it.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use krilla::geom::{Path, PathBuilder, Rect, Size, Transform};
use krilla::image::{Image, ImageColorspace, WordLossless};
use krilla::paint::{Fill, FillRule};
use krilla::surface::Surface;
use quire_formats::gdi_fonts;
use quire_model::{CharProps, Color, Document as Doc, FontRef, Fonts, Rgb};

use crate::{Ctx, pdf_num, pre_add};

/// What a metafile draws, in units of `unit` points from the top left of a form of `size` points.
pub struct Drawing {
    pub size: [f64; 2],
    pub unit: [f64; 2],
    pub ops: Vec<Op>,
}

/// Left, top, right, bottom.
type Box4 = [i32; 4];

pub enum Op {
    Text(Text),
    /// Its rows go up from the bottom of the box.
    Image { at: Box4, pixels: Pixels },
}

pub struct Pixels {
    pub size: (u32, u32),
    /// Red, green and blue, times the alpha.
    pub rgb: Vec<u8>,
    pub alpha: Option<Vec<u8>>,
}

pub struct Text {
    /// The start of its baseline.
    pub at: [i32; 2],
    pub em: i32,
    pub face: String,
    pub bold: bool,
    pub italic: bool,
    pub color: Rgb,
    pub text: String,
    /// One for each character.
    pub advances: Vec<i32>,
    pub clip: Option<Box4>,
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn i32_at(b: &[u8], at: usize) -> Option<i32> {
    u32_at(b, at).map(|v| v as i32)
}

fn part(b: &[u8], at: usize, len: usize) -> Option<&[u8]> {
    b.get(at..at.checked_add(len)?)
}

fn whole(v: f64) -> i32 {
    (v + 0.5).floor() as i32
}

/// A matrix: `x' = a x + c y + e`, `y' = b x + d y + f`.
type Matrix = [f64; 6];
const SAME: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// First `p`, then `q`.
fn then(p: &Matrix, q: &Matrix) -> Matrix {
    [
        p[0] * q[0] + p[1] * q[2],
        p[0] * q[1] + p[1] * q[3],
        p[2] * q[0] + p[3] * q[2],
        p[2] * q[1] + p[3] * q[3],
        p[4] * q[0] + p[5] * q[2] + q[4],
        p[4] * q[1] + p[5] * q[3] + q[5],
    ]
}

#[derive(Clone)]
struct Font {
    height: f64,
    bold: bool,
    italic: bool,
    face: String,
    /// It isn't turned, widened, underlined or struck out.
    plain: bool,
}

#[derive(Clone)]
struct Dc {
    world: Matrix,
    map_mode: u32,
    window: [[f64; 2]; 2],
    viewport: [[f64; 2]; 2],
    font: Option<Font>,
    color: u32,
    align: u32,
    opaque: bool,
}

/// How places in the file become units of the grid.
struct Grid {
    /// The frame's left and top in pixels.
    origin: [f64; 2],
    scale: [f64; 2],
}

impl Dc {
    /// From logical coordinates to the file's pixels.
    fn matrix(&self) -> Option<Matrix> {
        let [[wx, wy], [ww, wh]] = self.window;
        let [[vx, vy], [vw, vh]] = self.viewport;
        let [sx, sy] = match self.map_mode {
            1 => [1.0, 1.0],
            8 if ww != 0.0 && wh != 0.0 => [vw / ww, vh / wh],
            _ => return None,
        };
        Some(then(&self.world, &[sx, 0.0, 0.0, sy, vx - wx * sx, vy - wy * sy]))
    }

    /// The same when it only moves and stretches: stretch and offset across and down.
    fn upright(&self) -> Option<[[f64; 2]; 2]> {
        let m = self.matrix()?;
        (m[1] == 0.0 && m[2] == 0.0 && m[0] > 0.0 && m[3] > 0.0 && m.iter().all(|v| v.is_finite())).then_some([[m[0], m[4]], [m[3], m[5]]])
    }
}

/// The EMF+ records that draw nothing: header, end, `GetDC`, modes, saved states and transforms.
fn draws_nothing(emf_plus: u16) -> bool {
    matches!(emf_plus, 0x4001 | 0x4002 | 0x4004 | 0x401D..=0x4026 | 0x402A..=0x4031)
}

/// The EMF+ records of a comment, if it has any: their types and data.
fn emf_plus(comment: &[u8]) -> Option<Vec<(u16, &[u8])>> {
    let mut left = comment.get(4..)?.strip_prefix(b"EMF+")?;
    let mut out = Vec::new();
    while left.len() >= 12 {
        let (ty, size) = (u32_at(left, 0)? as u16, u32_at(left, 4)? as usize);
        if size < 12 || size > left.len() {
            break;
        }
        out.push((ty, &left[12..size]));
        left = &left[size..];
    }
    Some(out)
}

/// The records of an EMF: their types, and each whole.
fn records(b: &[u8]) -> impl Iterator<Item = (u32, &[u8])> {
    let mut at = 0usize;
    std::iter::from_fn(move || {
        let (ty, size) = (u32_at(b, at)?, u32_at(b, at + 4)? as usize);
        let r = part(b, at, size).filter(|r| r.len() >= 8)?;
        at += size;
        Some((ty, r))
    })
}

/// The drawing of an EMF, if all of it is covered.
pub fn read(b: &[u8]) -> Option<Drawing> {
    if b.get(40..44)? != b" EMF" {
        return None;
    }
    let pair = |at: usize| Some([f64::from(i32_at(b, at)?), f64::from(i32_at(b, at + 4)?)]);
    let ([left, top], [right, bottom]) = (pair(24)?, pair(32)?);
    let (pixels, mm) = (pair(72)?, pair(80)?);
    if pixels.iter().chain(&mm).any(|v| *v <= 0.0) || right <= left || bottom <= top {
        return None;
    }
    let mut dpi = [0, 1].map(|i| pixels[i] * 25.4 / mm[i]);
    let plus = records(b).take(3).filter(|r| r.0 == 70).find_map(|r| emf_plus(&r.1[8..])?.into_iter().find(|p| p.0 == 0x4001));
    if let Some((_, header)) = plus {
        let own = [f64::from(u32_at(header, 8)?), f64::from(u32_at(header, 12)?)];
        if own.contains(&0.0) {
            return None;
        }
        dpi = own;
    }
    let across = [0, 1].map(|i| pixels[i] / mm[i] / 100.0);
    let frame = [(right - left) * across[0], (bottom - top) * across[1]];
    let parts = dpi.map(|d| (2880.0 / d).ceil());
    let grid = Grid { origin: [left * across[0], top * across[1]], scale: [0, 1].map(|i| (frame[i] + 1.5).floor() * parts[i] / frame[i]) };
    let unit = [0, 1].map(|i| 72.0 / dpi[i] / parts[i]);
    let size = [0, 1].map(|i| (frame[i] + 1.0) * 72.0 / dpi[i]);
    Some(Drawing { size, unit, ops: play(b, &grid)? })
}

fn play(b: &[u8], grid: &Grid) -> Option<Vec<Op>> {
    let mut ops = Vec::new();
    let mut dc = Dc { world: SAME, map_mode: 1, window: [[0.0; 2], [1.0; 2]], viewport: [[0.0; 2], [1.0; 2]], font: None, color: 0, align: 0, opaque: true };
    let mut saved: Vec<Dc> = Vec::new();
    // (`None`: a pen, brush or palette.)
    let mut objects: HashMap<u32, Option<Font>> = HashMap::new();
    for (ty, r) in records(b).skip(1) {
        let n = |i: usize| i32_at(r, 8 + i * 4);
        let point = || Some([f64::from(n(0)?), f64::from(n(1)?)]);
        match ty {
            14 => break,
            9 => dc.window[1] = point()?,
            10 => dc.window[0] = point()?,
            11 => dc.viewport[1] = point()?,
            12 => dc.viewport[0] = point()?,
            // Modes of what isn't drawn here: brush origin, mapper flags, polygons, raster operation,
            // stretching, mitres, colour management; and the current point.
            13 | 16 | 19 | 20 | 21 | 27 | 58 | 98 => {}
            17 => dc.map_mode = n(0)? as u32,
            18 => dc.opaque = n(0)? == 2,
            22 => dc.align = n(0)? as u32,
            24 => dc.color = n(0)? as u32,
            25 => {}
            33 => saved.push(dc.clone()),
            34 => {
                // -1 is the last one saved, 1 the first.
                let to = n(0)?;
                let keep = if to < 0 { saved.len() as i64 + i64::from(to) } else { i64::from(to) - 1 };
                dc = saved.get(usize::try_from(keep).ok()?)?.clone();
                saved.truncate(keep as usize);
            }
            35 | 36 => {
                let mut m = SAME;
                for (i, v) in m.iter_mut().enumerate() {
                    *v = f64::from(f32::from_bits(n(i)? as u32));
                }
                dc.world = match if ty == 35 { 4 } else { n(6)? } {
                    1 => SAME,
                    2 => then(&m, &dc.world),
                    3 => then(&dc.world, &m),
                    _ => m,
                };
            }
            37 => {
                let id = n(0)? as u32;
                if id & 0x8000_0000 == 0 {
                    if let Some(font) = objects.get(&id)? {
                        dc.font = Some(font.clone());
                    }
                } else if matches!(id & 0xFF, 10..=14 | 16 | 17) {
                    dc.font = None;
                }
            }
            38 | 39 | 49 | 95 => _ = objects.insert(n(0)? as u32, None),
            40 => _ = objects.remove(&(n(0)? as u32)),
            48 => {}
            82 => {
                let style = part(r, 32, 8)?;
                let face = part(r, 40, 64)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0);
                let font = Font {
                    height: f64::from(n(1)?),
                    bold: n(5)? >= 600,
                    italic: style[0] != 0,
                    face: String::from_utf16(&face.collect::<Vec<_>>()).ok()?,
                    plain: n(2)? == 0 && n(3)? == 0 && style[1] == 0 && style[2] == 0,
                };
                objects.insert(n(0)? as u32, Some(font));
            }
            70 => {
                if emf_plus(&r[8..]).is_some_and(|plus| plus.iter().any(|p| !draws_nothing(p.0))) {
                    return None;
                }
            }
            84 => ops.push(Op::Text(text(r, &dc, grid)?)),
            114 => {
                let [[sx, dx], [sy, dy]] = dc.upright()?;
                let [x, y, w, h] = [n(4)?, n(5)?, n(6)?, n(7)?].map(f64::from);
                let at = |v: f64, i: usize, scale: f64, by: f64| whole((v * scale + by - grid.origin[i]) * grid.scale[i]);
                let (bmi, bits) = (part(r, u32_at(r, 84)? as usize, u32_at(r, 88)? as usize)?, part(r, u32_at(r, 92)? as usize, u32_at(r, 96)? as usize)?);
                let src = [i32_at(r, 44)?, i32_at(r, 48)?, i32_at(r, 100)?, i32_at(r, 104)?];
                let pixels = (n(8)? as u32 >> 16 == 0x1FF).then(|| blended(bmi, bits, src))??;
                let at = [at(x, 0, sx, dx), at(y, 1, sy, dy), at(x + w, 0, sx, dx), at(y + h, 1, sy, dy)];
                if at[2] <= at[0] || at[3] <= at[1] {
                    return None;
                }
                ops.push(Op::Image { at, pixels });
            }
            _ => return None,
        }
    }
    Some(ops)
}

/// The bitmap `AlphaBlend` draws, if it's a whole one with an alpha channel. Word keeps its rows and its
/// colours, which are already multiplied, and has white where nothing shows (5 icons).
fn blended(bmi: &[u8], bits: &[u8], src: [i32; 4]) -> Option<Pixels> {
    let (w, h) = (i32_at(bmi, 4)?, i32_at(bmi, 8)?);
    let masks = || (0..3).map(|i| u32_at(bmi, 40 + i * 4)).eq([0xFF_0000, 0xFF00, 0xFF].map(Some));
    let plain = match u32_at(bmi, 16)? {
        0 => true,
        3 => masks(),
        _ => false,
    };
    if !plain || u32_at(bmi, 12)? >> 16 != 32 || w <= 0 || h <= 0 || src != [0, 0, w, h] {
        return None;
    }
    let size = (w as u32, h as u32);
    let bits = part(bits, 0, (w as usize).checked_mul(h as usize)?.checked_mul(4)?)?;
    let rgb = bits.chunks_exact(4).flat_map(|p| if p[3] == 0 { [255; 3] } else { [p[2], p[1], p[0]] }).collect();
    let alpha: Vec<u8> = bits.chunks_exact(4).map(|p| p[3]).collect();
    Some(Pixels { size, rgb, alpha: alpha.iter().any(|a| *a != 255).then_some(alpha) })
}

/// The text of an `EMR_EXTTEXTOUTW` record.
fn text(r: &[u8], dc: &Dc, grid: &Grid) -> Option<Text> {
    const CLIPPED: u32 = 4;
    const WITHOUT_RECTANGLE: u32 = 0x100;
    let font = dc.font.as_ref().filter(|f| f.plain && f.height != 0.0)?;
    let [[sx, dx], [sy, dy]] = dc.upright()?;
    let n = |i: usize| i32_at(r, 36 + i * 4);
    let (count, options) = (n(2)? as usize, n(4)? as u32);
    if dc.opaque || options & !(CLIPPED | WITHOUT_RECTANGLE) != 0 || dc.align & !30 != 0 {
        return None;
    }
    let chars = part(r, n(3)? as usize, count.checked_mul(2)?)?;
    let text = String::from_utf16(&chars.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).ok()?;
    let steps = part(r, n(9)? as usize, count.checked_mul(4)?)?;
    if text.chars().count() != count || text.chars().any(char::is_control) {
        return None;
    }
    let at = |v: f64, i: usize, scale: f64, by: f64| whole((v * scale + by - grid.origin[i]) * grid.scale[i]);
    let (x, y) = (f64::from(n(0)?), f64::from(n(1)?));
    // Letters have their places at the file's own size: whole advances and a whole ascent, stretched.
    // Every advance is rounded by itself (142 letters), and centred text starts half its width in whole
    // pixels before its point.
    let steps: Vec<i32> = steps.chunks_exact(4).map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]])).collect();
    let width: i64 = steps.iter().map(|s| i64::from(*s)).sum();
    let x = match dc.align & 6 {
        0 => x,
        2 => x - width as f64,
        _ => x - (width / 2) as f64,
    };
    let em = if font.height < 0.0 { -font.height } else { gdi_fonts::em_of_cell(&font.face, font.bold, font.italic, font.height)? };
    let tall = || gdi_fonts::heights(&font.face, font.bold, font.italic, em * sy);
    let down = match dc.align & 24 {
        24 => 0.0,
        8 => tall().map(|t| t.ascent - t.height)?,
        _ => tall()?.ascent,
    };
    let [r8, g8, b8, _] = dc.color.to_le_bytes();
    let rect = [n(5)?, n(6)?, n(7)?, n(8)?].map(f64::from);
    Some(Text {
        advances: steps.iter().map(|s| whole(f64::from(*s) * sx * grid.scale[0])).collect(),
        at: [at(x, 0, sx, dx), at(y, 1, sy, dy + down)],
        em: whole(em * sy * grid.scale[1]),
        face: font.face.clone(),
        bold: font.bold,
        italic: font.italic,
        color: Rgb(u32::from_be_bytes([0, r8, g8, b8])),
        text,
        clip: (options & CLIPPED != 0).then(|| [at(rect[0], 0, sx, dx), at(rect[1], 1, sy, dy), at(rect[2], 0, sx, dx), at(rect[3], 1, sy, dy)]),
    })
}

/// A [`Drawing`] with its fonts found.
pub(crate) struct Ready {
    /// Of the form, in points.
    size: [f64; 2],
    ops: Vec<ReadyOp>,
}

enum ReadyOp {
    Text { font: krilla::text::Font, size: f32, at: [f32; 2], fill: Fill, text: String, glyphs: Vec<(u32, Range<usize>, i32, f32)>, clip: Option<Path> },
    /// Left, top, width and height.
    Image { image: Image, at: [f32; 4] },
}

impl Ctx<'_> {
    /// Draws the metafile `media` in the box at `(x, y)` as Word does, if all of it is covered.
    pub(crate) fn draw_metafile(&mut self, s: &mut Surface, media: &Arc<str>, x: f32, y: f32, w: f32, h: f32) -> bool {
        let page_h = self.page.1;
        if !self.metafiles.contains_key(media) {
            let ready = self.doc.media(media).and_then(|m| read(&m.data)).and_then(|d| self.metafile_ready(d));
            self.metafiles.insert(media.clone(), ready.map(Arc::new));
        }
        let Some(Some(ready)) = self.metafiles.get(media).cloned() else { return false };
        // Word gives the form in inches, half a dot right of and below the picture's place.
        let inches = |v: f32| pdf_num(f64::from(v) / 72.0);
        let (left, bottom) = (pdf_num(f64::from(x) + 0.06), pdf_num(f64::from(page_h) - f64::from(y) - f64::from(h) - 0.06));
        // Word's forms lean by a rounding error: one step of a 32-bit float of 72 times the place, over 72
        // times 72 (104 forms, or nothing when it happens to round right). It shows: PDF readers smooth
        // a bitmap that isn't quite upright in another way.
        let lean = |at: f32| -((72.0 * at).abs().next_up() - (72.0 * at).abs()) / 5184.0;
        // Each step by itself as in Word's PDF, for readers to multiply and round them in the same order.
        s.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, page_h));
        s.push_space(&Transform::from_row(inches(w), lean(bottom), lean(left), inches(h), left, bottom));
        s.push_space(&Transform::from_scale(pdf_num(72.0 / ready.size[0]), pdf_num(72.0 / ready.size[1])));
        for op in &ready.ops {
            match op {
                ReadyOp::Text { font, size, at, fill, text, glyphs, clip } => {
                    if let Some(clip) = clip {
                        s.push_clip_path(clip, &FillRule::NonZero);
                    }
                    s.set_fill(Some(fill.clone()));
                    s.set_stroke(None);
                    crate::placed::draw_free(s, font, *size, *at, text, glyphs);
                    if clip.is_some() {
                        s.pop();
                    }
                }
                ReadyOp::Image { image, at: [x, y, w, h] } => {
                    // (krilla's own images hang from their top left corner.)
                    s.push_transform(&Transform::from_row(*w, 0.0, 0.0, *h, *x, pre_add(*y, -*h)));
                    s.draw_image(image.clone(), Size::from_wh(1.0, 1.0).unwrap());
                    s.pop();
                }
            }
        }
        (0..3).for_each(|_| s.pop());
        true
    }

    fn metafile_ready(&mut self, d: Drawing) -> Option<Ready> {
        let across = |v: i32| f64::from(v) * d.unit[0];
        let up = |v: i32| d.size[1] - f64::from(v) * d.unit[1];
        let mut ops = Vec::new();
        // (The document's own defaults have no say in a picture.)
        let plain = Doc::default();
        for op in d.ops {
            ops.push(match op {
                Op::Image { at: [l, t, r, b], pixels: p } => {
                    let at = [across(l), up(t), across(r) - across(l), up(t) - up(b)].map(pdf_num);
                    let (size, has_alpha) = (p.size, p.alpha.is_some());
                    let word = WordLossless { color: p.rgb, bpc: 8, palette: None, alpha: p.alpha, alpha_bpc: 8, black_matte: has_alpha };
                    let key = [&word.color[..], word.alpha.as_deref().unwrap_or_default()].concat();
                    ReadyOp::Image { image: Image::from_word_lossless(key.into(), size, ImageColorspace::Rgb, has_alpha, 0, move |_| Ok(word)), at }
                }
                Op::Text(t) => {
                    let name = Some(FontRef::Name(t.face.as_str().into()));
                    let props = CharProps { fonts: Fonts { ascii: name.clone(), h_ansi: name, ..Default::default() }, bold: Some(t.bold), italic: Some(t.italic), color: Some(Color::Rgb(t.color)), ..Default::default() };
                    let (style, _) = self.engine.shaper.draw_style(&plain, None, &props);
                    let size = pdf_num(f64::from(t.em) * d.unit[0]);
                    let runs = self.engine.shaper.glyph_runs(&t.text, &style);
                    let [run] = &runs[..] else { return None };
                    if size <= 0.0 || run.embolden || run.skew != 0.0 || !style.prints(&t.text) || run.glyphs.len() != t.advances.len() {
                        return None;
                    }
                    let (font, widths) = self.font(&run.font, &style)?;
                    let glyphs = run.glyphs.iter().zip(&t.advances).map(|(g, a)| (g.0, g.4.clone(), widths.get(g.0 as usize).copied().unwrap_or(0).into(), (f64::from(*a) * d.unit[0]) as f32));
                    let clip = match t.clip {
                        None => None,
                        Some([l, t, r, b]) => {
                            let corners = [across(l), up(b), across(r), up(t)].map(|v| v as f32);
                            let mut path = PathBuilder::new();
                            path.push_rect(Rect::from_ltrb(corners[0], corners[1], corners[2], corners[3])?);
                            path.finish()
                        }
                    };
                    ReadyOp::Text { font, size, at: [pdf_num(across(t.at[0])), pdf_num(up(t.at[1]))], fill: Fill { paint: crate::color(t.color), ..Default::default() }, glyphs: glyphs.collect(), text: t.text, clip }
                }
            });
        }
        Some(Ready { size: d.size, ops })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(ty: u32, data: &[i32]) -> Vec<u8> {
        [ty as i32, data.len() as i32 * 4 + 8].iter().chain(data).flat_map(|v| v.to_le_bytes()).collect()
    }

    /// An EMF with a frame, its device's pixels and millimetres, and `records` in it.
    fn emf(frame: [i32; 2], device: [i32; 4], records: &[Vec<u8>]) -> Vec<u8> {
        let mut head = [0; 23];
        (head[6], head[7]) = (frame[0], frame[1]);
        head[8] = i32::from_le_bytes(*b" EMF");
        head[16..20].copy_from_slice(&device);
        let mut out = record(1, &head);
        records.iter().for_each(|r| out.extend(r));
        out.extend(record(14, &[0, 16, 20]));
        out
    }

    fn font(height: i32, face: &str) -> Vec<u8> {
        let mut data = vec![1, height, 0, 0, 0, 400, 0, 0];
        let name: Vec<u16> = face.encode_utf16().chain(std::iter::repeat(0)).take(32).collect();
        data.extend(name.chunks(2).map(|c| i32::from(c[0]) | i32::from(c[1]) << 16));
        record(82, &data)
    }

    fn words(at: [i32; 2], clip: [i32; 2], text: &str, steps: &[i32]) -> Vec<u8> {
        let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let letters: Vec<i32> = units.chunks(2).map(|c| i32::from(c[0]) | i32::from(*c.get(1).unwrap_or(&0)) << 16).take(steps.len().div_ceil(2)).collect();
        let mut data = vec![0, 0, 0, 0, 1, 0, 0, at[0], at[1], steps.len() as i32, 76, 4, 0, 0, clip[0], clip[1], 76 + letters.len() as i32 * 4];
        data.extend(letters);
        data.extend(steps);
        record(84, &data)
    }

    /// `EmbeddedExcelChart` and `fdo81381`: an icon's label on a screen of 72 dpi.
    fn label() -> Vec<u8> {
        emf([3649, 2361], [1366, 768, 482, 271], &[record(18, &[1]), font(-11, "Tahoma"), record(37, &[1]), words([40, 47], [102, 66], "Slide", &[6, 2, 2, 6, 6])])
    }

    #[test]
    fn text_is_on_the_grid_of_words_form() {
        let d = read(&label()).unwrap();
        let points = |v: i32, i: usize| f64::from(v) * d.unit[i];
        let near = |a: f64, b: f64| assert!((a - b).abs() < 0.0006, "{a} isn't {b}");
        near(d.size[0], 104.436);
        near(d.size[1], 67.926);
        let [Op::Text(t)] = &d.ops[..] else { panic!() };
        // Word: `11.173 Tf`, `40.228 8.9605 Tm`, a clip 102.61 by 67.09 from the top.
        near(points(t.em, 0), 11.173);
        near(points(t.at[0], 0), 40.228);
        near(d.size[1] - points(t.at[1], 1), 8.9605);
        let clip = t.clip.unwrap();
        near(points(clip[2], 0) / 10.0, 10.261);
        near(points(clip[3], 1), 67.09);
        // Each rounded by itself: `TJ` numbers 18, 50, 50 and 14 after the first four letters.
        assert_eq!(t.advances, [247, 82, 82, 247, 247]);
        assert_eq!(t.text, "Slide");
    }

    #[test]
    fn damaged_metafiles_and_others_stay_pictures() {
        let whole = label();
        for end in 0..whole.len() {
            read(&whole[..end]);
        }
        for at in 0..whole.len() {
            for byte in [0, 0x7F, 0xFF] {
                let mut b = whole.clone();
                b[at] = byte;
                read(&b);
            }
        }
        // A record that isn't covered (`EMR_PAINTRGN`).
        assert!(read(&emf([3649, 2361], [1366, 768, 482, 271], &[record(74, &[0; 6])])).is_none());
    }
}

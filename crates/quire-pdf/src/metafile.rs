//! Metafile pictures (EMF) as Word writes them into its PDFs: their text as text and their bitmaps as
//! images, not one picture of it all.
//!
//! Word plays a metafile into a PDF form with a grid of its own. The size below fits the forms of 38 EMFs
//! in Word's PDFs of 28 real documents (7 in 3 others are of another size, not yet understood), the rest
//! every number in the forms of the 12 documents whose EMFs are covered whole and now exact:
//! - The frame is `frame / 100 mm * szlDevice / szlMillimeters` pixels, with the whole millimetres, not
//!   the micrometres after them. The form is one pixel larger each way.
//! - A pixel is 1/dpi inch: the EMF+ header's dpi, or without one that of `szlDevice / szlMillimeters`.
//! - The grid has the fewest units in a pixel that make 2880 or more an inch (600 dpi: 3000).
//! - The picture is stretched to the form's size in whole pixels, and every place is then rounded to the
//!   grid, from sixteenths of a unit.
//!
//! - Of a file with both EMF+ and plain records, GDI+ plays the EMF+ ones, and plain ones only after a `GetDC`.
//! - Word calculates in 32-bit floats, and the form's size comes out two ten-millionths smaller than it is
//!   (in 7 of 8 forms with a clip to measure it by). That decides how halves are rounded.
//!
//! A file with anything else in it stays a picture: [`read`] has nothing for it.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use krilla::geom::{Path, PathBuilder, Rect, Size, Transform};
use krilla::image::{Image, ImageColorspace, WordLossless};
use krilla::paint::{Fill, FillRule, LineCap, LineJoin, Stroke};
use krilla::surface::Surface;
use quire_formats::gdi_fonts;
use quire_model::{CharProps, Color, Document as Doc, FontRef, Fonts, Rgb};

use crate::{Ctx, pdf_num, pre_add};

/// What a metafile draws, in units of the grid from the top left of a form of `size` points.
pub struct Drawing {
    size: [f32; 2],
    /// Units in an inch.
    per_inch: [f32; 2],
    ops: Vec<Op>,
}

impl Drawing {
    /// A length or place across in points, calculated in the order that rounds 4 of 5 halves as Word does.
    fn across(&self, v: i32) -> f32 {
        v as f32 * (1.0 / self.per_inch[0]) * 72.0
    }

    /// A height.
    fn tall(&self, v: i32) -> f32 {
        v as f32 * (1.0 / self.per_inch[1]) * 72.0
    }

    /// A place down, counted up from the bottom.
    fn up(&self, v: i32) -> f32 {
        self.size[1] - self.tall(v)
    }
}

/// Left, top, right, bottom.
type Box4 = [i32; 4];

pub struct Op {
    pub clip: Option<Box4>,
    pub what: What,
}

pub enum What {
    Text(Text),
    Fill { at: Box4, color: Rgb },
    /// From a point across or down to another.
    Line { from: [i32; 2], to: [i32; 2], width: i32, color: Rgb, square_cap: bool },
    /// `EMR_RECTANGLE`: the box as written, filled and outlined in one path.
    Rect { at: Box4, fill: Option<Rgb>, stroke: Option<(i32, Rgb)> },
    /// `EMR_POLYGON`: its points as written, filled and outlined in one closed path.
    Polygon { points: Vec<[i32; 2]>, fill: Option<Rgb>, stroke: Option<(i32, Rgb)> },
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
    /// Turned a quarter turn counter-clockwise: the baseline goes up the form.
    pub turned: bool,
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
    ((v * 16.0).round() / 16.0 + 0.5).floor() as i32
}

/// A `COLORREF`, whose highest byte says only where it is from.
fn color(c: u32) -> Rgb {
    let [r, g, b, _] = c.to_le_bytes();
    Rgb(u32::from_be_bytes([0, r, g, b]))
}

fn meet(a: Option<Box4>, b: Option<Box4>) -> Option<Box4> {
    match (a, b) {
        (Some(a), Some(b)) => Some([a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]),
        (a, b) => a.or(b),
    }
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
    /// Tenths of a degree the baseline is turned, counter-clockwise.
    escapement: i32,
    /// It isn't widened, underlined or struck out.
    plain: bool,
}

#[derive(Clone, Copy)]
struct Pen {
    style: u32,
    width: f64,
    color: u32,
}

#[derive(Clone)]
enum Object {
    Font(Font),
    /// A solid or alternate pen: its style, width and colour.
    Pen(Pen),
    /// A solid brush.
    Brush(u32),
    Nothing(Kind),
    /// Dashed pens, hatched brushes and the like.
    Other(Kind),
}

#[derive(Clone, Copy)]
enum Kind {
    Pen,
    Brush,
    Palette,
}

#[derive(Clone)]
struct Dc {
    world: Matrix,
    map_mode: u32,
    window: [[f64; 2]; 2],
    viewport: [[f64; 2]; 2],
    font: Option<Font>,
    pen: Object,
    brush: Object,
    /// The current point.
    at: [f64; 2],
    /// Of what's drawn, from `EMR_SETMETARGN` and since.
    clip: [Option<Box4>; 2],
    /// The raster operation is the usual one.
    copies: bool,
    color: u32,
    /// The background colour, for text with the opaque option.
    back: u32,
    align: u32,
    opaque: bool,
}

/// How places in the file become units of the grid.
struct Grid {
    /// The frame's left and top in pixels.
    origin: [f64; 2],
    scale: [f64; 2],
    /// Its size in units.
    size: [i32; 2],
    dpi: [f64; 2],
}

impl Grid {
    /// The place across (`i` 0) or down (1) of `v` pixels.
    fn at(&self, v: f64, i: usize) -> i32 {
        whole((v - self.origin[i]) * self.scale[i])
    }

    /// A box of pixels.
    fn area(&self, b: [f64; 4]) -> Box4 {
        [self.at(b[0], 0), self.at(b[1], 1), self.at(b[2], 0), self.at(b[3], 1)]
    }

    /// The part of `b` on the form.
    fn cut(&self, b: Box4) -> Box4 {
        [b[0].max(0), b[1].max(0), b[2].min(self.size[0]), b[3].min(self.size[1])]
    }
}

impl Dc {
    /// The logical box `b` in pixels.
    fn area(&self, [l, t, r, b]: [f64; 4]) -> Option<[f64; 4]> {
        let [[sx, dx], [sy, dy]] = self.upright()?;
        Some([l * sx + dx, t * sy + dy, r * sx + dx, b * sy + dy])
    }

    fn select(&mut self, o: Object) {
        match o {
            Object::Font(f) => self.font = Some(f),
            Object::Pen(_) | Object::Nothing(Kind::Pen) | Object::Other(Kind::Pen) => self.pen = o,
            Object::Brush(_) | Object::Nothing(Kind::Brush) | Object::Other(Kind::Brush) => self.brush = o,
            Object::Nothing(Kind::Palette) | Object::Other(Kind::Palette) => {}
        }
    }

    /// Selects one of Windows' own objects.
    fn select_stock(&mut self, id: u32) {
        self.select(match id {
            0 => Object::Brush(0xFF_FFFF),
            1 => Object::Brush(0xC0_C0C0),
            2 => Object::Brush(0x80_8080),
            3 => Object::Brush(0x40_4040),
            4 => Object::Brush(0),
            5 => Object::Nothing(Kind::Brush),
            6 => Object::Pen(Pen { style: 0, width: 0.0, color: 0xFF_FFFF }),
            7 => Object::Pen(Pen { style: 0, width: 0.0, color: 0 }),
            8 => Object::Nothing(Kind::Pen),
            15 => Object::Other(Kind::Palette),
            _ => {
                self.font = None;
                return;
            }
        });
    }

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

/// The state of an EMF+ player, as far as it matters.
#[derive(Default)]
struct Plus {
    /// Whether it plays the plain records that follow.
    gives_way: bool,
    world: Option<Matrix>,
    /// The regions of the file that hide nothing.
    open_regions: Vec<u16>,
}

impl Plus {
    /// Plays the records of a comment: only the colour of the whole form is drawn, and nothing may clip it.
    fn play(&mut self, records: &[(u16, u16, &[u8])], grid: &Grid, ops: &mut Vec<Op>) -> Option<()> {
        let floats = |b: &[u8], at: usize| -> Option<[f64; 4]> {
            let mut out = [0.0; 4];
            for (i, v) in out.iter_mut().enumerate() {
                *v = f64::from(f32::from_bits(u32_at(b, at + i * 4)?));
            }
            Some(out)
        };
        let whole_form = |world: &Option<Matrix>, [x, y, w, h]: [f64; 4]| {
            let m = world.filter(|m| m[1] == 0.0 && m[2] == 0.0)?;
            let area = grid.area([x * m[0] + m[4], y * m[3] + m[5], (x + w) * m[0] + m[4], (y + h) * m[3] + m[5]]);
            (grid.cut(area) == [0, 0, grid.size[0], grid.size[1]]).then_some(())
        };
        for &(ty, flags, data) in records {
            self.gives_way = ty == 0x4004;
            match ty {
                // Header, end, `GetDC`, modes, saved states.
                0x4001 | 0x4002 | 0x4004 | 0x401D..=0x4025 | 0x4031 => {}
                // An object: a region is the whole plane or a rectangle.
                0x4008 => {
                    self.open_regions.retain(|r| *r != flags & 0xFF);
                    let open = flags >> 8 == 4 && match u32_at(data, 8)? {
                        0x1000_0003 => true,
                        0x1000_0000 => whole_form(&Some(SAME), floats(data, 12)?).is_some(),
                        _ => false,
                    };
                    if open {
                        self.open_regions.push(flags & 0xFF);
                    }
                }
                // `FillRects` in a colour of its own.
                0x400A if flags == 0x8000 && u32_at(data, 4)? == 1 && u32_at(data, 0)? >> 24 == 0xFF => {
                    whole_form(&self.world, floats(data, 8)?)?;
                    ops.push(Op { clip: None, what: What::Fill { at: [0, 0, grid.size[0], grid.size[1]], color: Rgb(u32_at(data, 0)? & 0xFF_FFFF) } });
                }
                0x402A => {
                    let (a, b) = (floats(data, 0)?, floats(data, 8)?);
                    self.world = Some([a[0], a[1], a[2], a[3], b[2], b[3]]);
                }
                0x402B => self.world = Some(SAME),
                0x4026 | 0x402C..=0x402F => self.world = None,
                // Pages in pixels.
                0x4030 if flags == 2 && u32_at(data, 0)? == 1f32.to_bits() => {}
                0x4032 if flags == 0 => whole_form(&Some(SAME), floats(data, 0)?)?,
                0x4034 if flags >> 8 == 0 && self.open_regions.contains(&flags) => {}
                _ => return None,
            }
        }
        Some(())
    }
}

/// The EMF+ records of a comment, if it has any: their types, flags and data.
fn emf_plus(comment: &[u8]) -> Option<Vec<(u16, u16, &[u8])>> {
    let mut left = part(comment, 4, u32_at(comment, 0)? as usize)?.strip_prefix(b"EMF+")?;
    let mut out = Vec::new();
    while left.len() >= 12 {
        let (ty, flags, size) = (u32_at(left, 0)? as u16, (u32_at(left, 0)? >> 16) as u16, u32_at(left, 4)? as usize);
        if size < 12 || size > left.len() {
            break;
        }
        out.push((ty, flags, &left[12..size]));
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
    let mixed = plus.is_some();
    if let Some((.., header)) = plus {
        let own = [f64::from(u32_at(header, 8)?), f64::from(u32_at(header, 12)?)];
        if own.contains(&0.0) {
            return None;
        }
        dpi = own;
    }
    let across = [0, 1].map(|i| pixels[i] / mm[i] / 100.0);
    let frame = [(right - left) * across[0], (bottom - top) * across[1]];
    let parts = dpi.map(|d| (2880.0 / d).ceil());
    let units = [0, 1].map(|i| (frame[i] + 1.5).floor() * parts[i]);
    let grid = Grid { origin: [left * across[0], top * across[1]], scale: [0, 1].map(|i| units[i] / frame[i]), size: units.map(|u| u as i32), dpi };
    let size = [0, 1].map(|i| ((frame[i] + 1.0) * 72.0 / dpi[i] * (1.0 - 2e-7)) as f32);
    Some(Drawing { size, per_inch: [0, 1].map(|i| (dpi[i] * parts[i]) as f32), ops: play(b, &grid, mixed)? })
}

/// `mixed`: it has EMF+ records too.
fn play(b: &[u8], grid: &Grid, mixed: bool) -> Option<Vec<Op>> {
    let mut ops = Vec::new();
    let mut dc = Dc {
        world: SAME,
        map_mode: 1,
        window: [[0.0; 2], [1.0; 2]],
        viewport: [[0.0; 2], [1.0; 2]],
        font: None,
        pen: Object::Pen(Pen { style: 0, width: 0.0, color: 0 }),
        brush: Object::Brush(0xFF_FFFF),
        at: [0.0; 2],
        clip: [None; 2],
        copies: true,
        color: 0,
        back: 0xFF_FFFF,
        align: 0,
        opaque: true,
    };
    let mut saved: Vec<Dc> = Vec::new();
    let mut objects: HashMap<u32, Object> = HashMap::new();
    let mut plus = Plus { gives_way: !mixed, ..Default::default() };
    for (ty, r) in records(b).skip(1) {
        if !plus.gives_way && !matches!(ty, 14 | 70) {
            continue;
        }
        let n = |i: usize| i32_at(r, 8 + i * 4);
        let point = || Some([f64::from(n(0)?), f64::from(n(1)?)]);
        match ty {
            14 => break,
            9 => dc.window[1] = point()?,
            10 => dc.window[0] = point()?,
            11 => dc.viewport[1] = point()?,
            12 => dc.viewport[0] = point()?,
            // Modes of what isn't drawn here: brush origin, mapper flags, polygons, stretching, mitres and
            // colour management.
            13 | 16 | 19 | 21 | 58 | 98 => {}
            20 => dc.copies = n(0)? == 13,
            27 => dc.at = point()?,
            28 => dc.clip = [meet(dc.clip[0], dc.clip[1]), None],
            30 => {
                let area = dc.area([f64::from(n(0)?), f64::from(n(1)?), f64::from(n(2)?), f64::from(n(3)?)])?;
                dc.clip[1] = meet(dc.clip[1], Some(grid.area(area)));
            }
            // A region in pixels takes the clip's place, if it's one box; without one there's none.
            75 if n(1)? == 5 => {
                dc.clip[1] = match n(0)? {
                    0 => None,
                    _ if n(4)? == 1 => Some(grid.area([f64::from(n(10)?), f64::from(n(11)?), f64::from(n(12)?), f64::from(n(13)?)])),
                    _ => return None,
                }
            }
            17 => dc.map_mode = n(0)? as u32,
            18 => dc.opaque = n(0)? == 2,
            22 => dc.align = n(0)? as u32,
            24 => dc.color = n(0)? as u32,
            25 => dc.back = n(0)? as u32,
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
                if id & 0x8000_0000 == 0 { dc.select(objects.get(&id)?.clone()) } else { dc.select_stock(id & 0xFF) }
            }
            38 => {
                let style = n(1)? as u32;
                let pen = match style & 0xF {
                    0 | 6 | 8 if n(2)? >= 0 => Object::Pen(Pen { style, width: f64::from(n(2)?), color: n(4)? as u32 }),
                    5 => Object::Nothing(Kind::Pen),
                    _ => Object::Other(Kind::Pen),
                };
                objects.insert(n(0)? as u32, pen);
            }
            39 => {
                let brush = match n(1)? {
                    0 => Object::Brush(n(2)? as u32),
                    1 => Object::Nothing(Kind::Brush),
                    _ => Object::Other(Kind::Brush),
                };
                objects.insert(n(0)? as u32, brush);
            }
            49 => _ = objects.insert(n(0)? as u32, Object::Other(Kind::Palette)),
            95 => {
                // `EMR_EXTCREATEPEN`: a solid or alternate pen with no style entries of its own.
                let style = n(5)? as u32;
                let pen = match (style & 0xF, n(7)?, n(10)?) {
                    (_, 1, _) => Object::Nothing(Kind::Pen),
                    (0 | 8, 0, 0) if n(6)? >= 0 => Object::Pen(Pen { style, width: f64::from(n(6)?), color: n(8)? as u32 }),
                    _ => Object::Other(Kind::Pen),
                };
                objects.insert(n(0)? as u32, pen);
            }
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
                    escapement: n(3)?,
                    plain: n(2)? == 0 && style[1] == 0 && style[2] == 0,
                };
                objects.insert(n(0)? as u32, Object::Font(font));
            }
            70 => {
                if let Some(records) = emf_plus(&r[8..]) {
                    plus.play(&records, grid, &mut ops)?;
                }
            }
            54 => {
                let to = point()?;
                let what = line(&dc, grid, dc.at, to)?;
                dc.at = to;
                ops.push(Op { clip: meet(dc.clip[0], dc.clip[1]), what });
            }
            3 => {
                if let Some(what) = polygon(&dc, grid, r)? {
                    ops.push(Op { clip: meet(dc.clip[0], dc.clip[1]), what });
                }
            }
            43 => {
                if let Some(what) = rectangle(&dc, grid, [n(0)?, n(1)?, n(2)?, n(3)?].map(f64::from))? {
                    ops.push(Op { clip: meet(dc.clip[0], dc.clip[1]), what });
                }
            }
            76 => {
                const NOTHING: i32 = 0xAA_0029;
                const PATTERN: i32 = 0xF0_0021;
                let at = match (n(8)?, &dc.brush) {
                    (NOTHING, _) | (PATTERN, Object::Nothing(_)) => continue,
                    (PATTERN, Object::Brush(brush)) => Some(*brush),
                    _ => None,
                };
                let [x, y, w, h] = [n(4)?, n(5)?, n(6)?, n(7)?].map(f64::from);
                let area = grid.area(dc.area([x, y, x + w, y + h])?);
                ops.push(Op { clip: meet(dc.clip[0], dc.clip[1]), what: What::Fill { at: area, color: color(at?) } });
            }
            84 => {
                let (text, clip, fill) = text(r, &dc, grid)?;
                let clip = meet(meet(dc.clip[0], dc.clip[1]), clip);
                if let Some(at) = fill {
                    ops.push(Op { clip, what: What::Fill { at, color: color(dc.back) } });
                }
                ops.push(Op { clip, what: What::Text(text) });
            }
            114 => {
                let [x, y, w, h] = [n(4)?, n(5)?, n(6)?, n(7)?].map(f64::from);
                let at = grid.area(dc.area([x, y, x + w, y + h])?);
                let (bmi, bits) = (part(r, u32_at(r, 84)? as usize, u32_at(r, 88)? as usize)?, part(r, u32_at(r, 92)? as usize, u32_at(r, 96)? as usize)?);
                let src = [i32_at(r, 44)?, i32_at(r, 48)?, i32_at(r, 100)?, i32_at(r, 104)?];
                let pixels = (n(8)? as u32 >> 16 == 0x1FF).then(|| blended(bmi, bits, src))??;
                if at[2] <= at[0] || at[3] <= at[1] {
                    return None;
                }
                ops.push(Op { clip: meet(dc.clip[0], dc.clip[1]), what: What::Image { at, pixels } });
            }
            81 => {
                // `EMR_STRETCHDIBITS`: a whole bitmap copied to its rectangle (7 files in the
                // corpus have this as their only uncovered record; Word puts the bitmap in the
                // form at its own size, 312 by 703 in `tdf109137`).
                if !dc.copies || n(15)? != 0xCC_0020u32 as i32 || n(14)? != 0 {
                    return None;
                }
                let [x, y, w, h] = [n(4)?, n(5)?, n(16)?, n(17)?].map(f64::from);
                let at = grid.area(dc.area([x, y, x + w, y + h])?);
                let (bmi, bits) = (part(r, u32_at(r, 48)? as usize, u32_at(r, 52)? as usize)?, part(r, u32_at(r, 56)? as usize, u32_at(r, 60)? as usize)?);
                let src = [n(6)?, n(7)?, n(8)?, n(9)?];
                let pixels = dib(bmi, bits, src)?;
                if at[2] <= at[0] || at[3] <= at[1] {
                    return None;
                }
                ops.push(Op { clip: meet(dc.clip[0], dc.clip[1]), what: What::Image { at, pixels } });
            }
            _ => return None,
        }
    }
    Some(ops)
}

/// A whole uncompressed 24- or 32-bit bitmap, as `StretchDIBits` copies it: rows from the
/// bottom unless the height is negative. Every length is checked; anything else stays a picture.
fn dib(bmi: &[u8], bits: &[u8], src: [i32; 4]) -> Option<Pixels> {
    let (w, h) = (i32_at(bmi, 4)?, i32_at(bmi, 8)?);
    let bpp = u32_at(bmi, 12)? >> 16;
    if u32_at(bmi, 0)? < 40 || u32_at(bmi, 16)? != 0 || w <= 0 || h == 0 || src != [0, 0, w, h.abs()] || !matches!(bpp, 24 | 32) {
        return None;
    }
    let (w, rows) = (w as usize, h.unsigned_abs() as usize);
    if w.checked_mul(rows)? > 16_000_000 {
        return None;
    }
    let stride = (w * bpp as usize).div_ceil(32) * 4;
    let bits = part(bits, 0, stride.checked_mul(rows)?)?;
    let bytes = (bpp / 8) as usize;
    // Image rows go up from the bottom of the box: a positive height's rows already do.
    let mut rgb = Vec::with_capacity(w * rows * 3);
    for row in 0..rows {
        let from = if h > 0 { row } else { rows - 1 - row };
        for px in bits[from * stride..from * stride + w * bytes].chunks_exact(bytes) {
            rgb.extend([px[2], px[1], px[0]]);
        }
    }
    Some(Pixels { size: (w as u32, rows as u32), rgb, alpha: None })
}

/// A pen's width in units of the grid, and whether it is geometric. A cosmetic pen is a pixel
/// wide however wide it says; an alternate one is a hairline of 0.14 pt (11 lines in
/// `wDateValueFormat`, whose other pens are 0.67677 pt a pixel).
fn pen_width(pen: Pen, dc: &Dc, grid: &Grid) -> Option<(i32, bool)> {
    let [[sx, _], [_, _]] = dc.upright()?;
    let geometric = pen.style & 0x1_0000 != 0 || pen.width > 1.0;
    let pixels = if pen.style & 0xF == 8 {
        0.14 * grid.dpi[0] / 72.0
    } else if geometric {
        pen.width * sx
    } else {
        1.0
    };
    (pixels.is_finite() && pixels > 0.0).then(|| (whole(pixels * grid.scale[0]).max(1), geometric))
}

/// `EMR_LINETO`. A cosmetic pen, and a geometric one from `EMR_EXTCREATEPEN`, goes from the middle
/// of its first pixel to the middle of its last, which is the one before its end, with square caps;
/// a wide pen of `EMR_CREATEPEN` goes from point to point as written, with butt caps (53 lines in
/// each of `wDateValueFormat`'s three EMFs: level, upright and at an angle, pens 0, 1 and 2 wide,
/// and an alternate pen). A cosmetic line at an angle isn't measured, so it stays a picture.
fn line(dc: &Dc, grid: &Grid, from: [f64; 2], to: [f64; 2]) -> Option<What> {
    let Object::Pen(pen) = dc.pen else { return None };
    let [[sx, dx], [sy, dy]] = dc.upright()?;
    let [x0, y0, x1, y1] = [from[0] * sx + dx, from[1] * sy + dy, to[0] * sx + dx, to[1] * sy + dy];
    if !dc.copies {
        return None;
    }
    let (width, geometric) = pen_width(pen, dc, grid)?;
    let ext = pen.style & 0x1_0000 != 0 || pen.style & 0xF == 8;
    let (from, to, square_cap) = if geometric && !ext {
        ([x0, y0], [x1, y1], false)
    } else {
        if x0 != x1 && y0 != y1 {
            return None;
        }
        let step = [x1 - x0, y1 - y0].map(|d| if d > 0.0 { 1.0 } else if d < 0.0 { -1.0 } else { 0.0 });
        ([x0 + 0.5, y0 + 0.5], [x1 + 0.5 - step[0], y1 + 0.5 - step[1]], true)
    };
    Some(What::Line {
        from: [grid.at(from[0], 0), grid.at(from[1], 1)],
        to: [grid.at(to[0], 0), grid.at(to[1], 1)],
        width,
        color: color(pen.color),
        square_cap,
    })
}

/// `EMR_RECTANGLE`: the box as written, with no half-pixel shift, filled with the brush and
/// outlined with the pen in one path (70 rectangles in `wDateValueFormat`, 2 in `tdf122563`).
/// Nothing when neither brush nor pen draws.
fn rectangle(dc: &Dc, grid: &Grid, b: [f64; 4]) -> Option<Option<What>> {
    if !dc.copies {
        return None;
    }
    let fill = match dc.brush {
        Object::Brush(c) => Some(color(c)),
        Object::Nothing(Kind::Brush) => None,
        _ => return None,
    };
    let stroke = match dc.pen {
        Object::Pen(pen) if pen.style & 0xF != 6 => Some((pen_width(pen, dc, grid)?.0, color(pen.color))),
        Object::Nothing(Kind::Pen) => None,
        _ => return None,
    };
    let at = grid.area(dc.area(b)?);
    if at[2] <= at[0] || at[3] <= at[1] {
        return None;
    }
    Some((fill.is_some() || stroke.is_some()).then_some(What::Rect { at, fill, stroke }))
}

/// `EMR_POLYGON`: its points as written, with no half-pixel shift, filled with the brush and
/// outlined with the pen in one closed path (13 polygons in `tdf122563`, the grid lines of a
/// table, all with a null pen). Nothing when neither brush nor pen draws.
fn polygon(dc: &Dc, grid: &Grid, r: &[u8]) -> Option<Option<What>> {
    if !dc.copies {
        return None;
    }
    let fill = match dc.brush {
        Object::Brush(c) => Some(color(c)),
        Object::Nothing(Kind::Brush) => None,
        _ => return None,
    };
    let stroke = match dc.pen {
        Object::Pen(pen) if pen.style & 0xF != 6 => Some((pen_width(pen, dc, grid)?.0, color(pen.color))),
        Object::Nothing(Kind::Pen) => None,
        _ => return None,
    };
    let count = usize::try_from(i32_at(r, 24)?).ok()?;
    if count < 2 || count > 100_000 {
        return None;
    }
    let [[sx, dx], [sy, dy]] = dc.upright()?;
    let mut points = Vec::with_capacity(count);
    for i in 0..count {
        let (x, y) = (f64::from(i32_at(r, 28 + i * 8)?), f64::from(i32_at(r, 32 + i * 8)?));
        points.push([grid.at(x * sx + dx, 0), grid.at(y * sy + dy, 1)]);
    }
    Some((fill.is_some() || stroke.is_some()).then_some(What::Polygon { points, fill, stroke }))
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

/// The text of an `EMR_EXTTEXTOUTW` record, and its own clip.
/// The text, its own clip, and the box the opaque option fills with the background colour
/// (nothing when that box is empty, as in every such record in the corpus: 20 in `tdf122563`,
/// 4 in `mathtype`, all with an empty rectangle and a transparent background mode).
fn text(r: &[u8], dc: &Dc, grid: &Grid) -> Option<(Text, Option<Box4>, Option<Box4>)> {
    const OPAQUE: u32 = 2;
    const CLIPPED: u32 = 4;
    const WITHOUT_RECTANGLE: u32 = 0x100;
    let font = dc.font.as_ref().filter(|f| f.plain && f.height != 0.0)?;
    let [[sx, dx], [sy, dy]] = dc.upright()?;
    let n = |i: usize| i32_at(r, 36 + i * 4);
    let (count, options) = (n(2)? as usize, n(4)? as u32);
    if dc.opaque || options & !(OPAQUE | CLIPPED | WITHOUT_RECTANGLE) != 0 || dc.align & !30 != 0 {
        return None;
    }
    let chars = part(r, n(3)? as usize, count.checked_mul(2)?)?;
    let text = String::from_utf16(&chars.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).ok()?;
    let steps = part(r, n(9)? as usize, count.checked_mul(4)?)?;
    if text.chars().count() != count || text.chars().any(char::is_control) {
        return None;
    }
    let (x, y) = (f64::from(n(0)?), f64::from(n(1)?));
    // Letters have their places at the file's own size: whole advances and a whole ascent, stretched.
    // Every advance is rounded by itself (142 letters), and centred text starts half its width in whole
    // pixels before its point.
    let steps: Vec<i32> = steps.chunks_exact(4).map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]])).collect();
    let width: i64 = steps.iter().map(|s| i64::from(*s)).sum();
    let along = match dc.align & 6 {
        0 => 0.0,
        2 => -(width as f64),
        _ => -((width / 2) as f64),
    };
    let x = x + along;
    let em = if font.height < 0.0 { -font.height } else { gdi_fonts::em_of_cell(&font.face, font.bold, font.italic, font.height)? };
    let tall = || gdi_fonts::heights(&font.face, font.bold, font.italic, em * sy);
    let down = match dc.align & 24 {
        24 => 0.0,
        8 => tall().map(|t| t.ascent - t.height)?,
        _ => tall()?.ascent,
    };
    let rect = [n(5)?, n(6)?, n(7)?, n(8)?].map(f64::from);
    let clip = if options & CLIPPED != 0 { Some(grid.area(dc.area(rect)?)) } else { None };
    let fill = if options & OPAQUE != 0 && rect[2] > rect[0] && rect[3] > rect[1] { Some(grid.area(dc.area(rect)?)) } else { None };
    // A quarter turn counter-clockwise (escapement 900, the y-axis label in
    // `wDateValueFormat`): the baseline goes up from the reference point, centred text starts
    // half its width below it, and the ascent moves the baseline right. Word's text matrix
    // there is `0 1 -1 0` at the start of the baseline. Other angles stay pictures.
    let turned = match font.escapement {
        0 => false,
        900 => true,
        _ => return None,
    };
    let text = Text {
        advances: steps.iter().map(|s| whole(f64::from(*s) * if turned { sy * grid.scale[1] } else { sx * grid.scale[0] })).collect(),
        at: if turned {
            [grid.at((x - along + down) * sx + dx, 0), grid.at((y - along) * sy + dy, 1)]
        } else {
            [grid.at(x * sx + dx, 0), grid.at(y * sy + dy + down, 1)]
        },
        em: whole(em * sy * grid.scale[1]),
        face: font.face.clone(),
        bold: font.bold,
        italic: font.italic,
        color: color(dc.color),
        text,
        turned,
    };
    Some((text, clip, fill))
}

/// A [`Drawing`] with its fonts found.
pub(crate) struct Ready {
    /// Of the form, in points.
    size: [f32; 2],
    ops: Vec<(Option<Path>, ReadyOp)>,
}

enum ReadyOp {
    Text { font: krilla::text::Font, size: f32, at: [f32; 2], fill: Fill, text: String, glyphs: Vec<(u32, Range<usize>, i32, f32)>, turned: bool },
    Fill(Path, Fill),
    Line(Path, Stroke),
    Rect(Path, Option<Fill>, Option<Stroke>),
    Polygon(Path, Option<Fill>, Option<Stroke>),
    /// Left, top, width and height.
    Image { image: Image, at: [f32; 4] },
}

impl Ctx<'_> {
    /// Draws the metafile `media` in the box at `(x, y)` as Word does, on the colour `back`, if all of it is
    /// covered.
    pub(crate) fn draw_metafile(&mut self, s: &mut Surface, media: &Arc<str>, [x, y, w, h]: [f32; 4], back: Option<Rgb>) -> bool {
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
        if let Some(back) = back {
            // The picture's box, and again the form's.
            s.set_fill(Some(Fill { paint: crate::color(back), ..Default::default() }));
            s.set_stroke(None);
            for [x, y] in [[pdf_num(x.into()), pdf_num(f64::from(page_h) - f64::from(y) - f64::from(h))], [left, bottom]] {
                let mut path = PathBuilder::new();
                if let Some(r) = Rect::from_xywh(x, y, pdf_num(w.into()), pdf_num(h.into())) {
                    path.push_rect(r);
                }
                if let Some(path) = path.finish() {
                    s.draw_path(&path);
                }
            }
        }
        s.push_space(&Transform::from_row(inches(w), lean(bottom), lean(left), inches(h), left, bottom));
        s.push_space(&Transform::from_scale(pdf_num((72.0 / ready.size[0]).into()), pdf_num((72.0 / ready.size[1]).into())));
        let form = Rect::from_xywh(0.0, 0.0, ready.size[0], ready.size[1]).and_then(|r| {
            let mut path = PathBuilder::new();
            path.push_rect(r);
            path.finish()
        });
        if let Some(form) = &form {
            s.push_clip_path(form, &FillRule::NonZero);
        }
        for (clip, op) in &ready.ops {
            if let Some(clip) = clip {
                s.push_clip_path(clip, &FillRule::NonZero);
            }
            match op {
                ReadyOp::Text { font, size, at, fill, text, glyphs, turned } => {
                    s.set_fill(Some(fill.clone()));
                    s.set_stroke(None);
                    if *turned {
                        s.push_transform(&Transform::from_row(0.0, 1.0, -1.0, 0.0, at[0], at[1]));
                        crate::placed::draw_free(s, font, *size, [0.0, 0.0], text, glyphs);
                        s.pop();
                    } else {
                        crate::placed::draw_free(s, font, *size, *at, text, glyphs);
                    }
                }
                ReadyOp::Fill(path, fill) => {
                    s.set_fill(Some(fill.clone()));
                    s.set_stroke(None);
                    s.draw_path(path);
                }
                ReadyOp::Line(path, stroke) => {
                    s.set_fill(None);
                    s.set_stroke(Some(stroke.clone()));
                    s.draw_path(path);
                    s.set_stroke(None);
                }
                ReadyOp::Rect(path, fill, stroke) | ReadyOp::Polygon(path, fill, stroke) => {
                    s.set_fill(fill.clone());
                    s.set_stroke(stroke.clone());
                    s.draw_path(path);
                    s.set_stroke(None);
                }
                ReadyOp::Image { image, at: [x, y, w, h] } => {
                    // (krilla's own images hang from their top left corner.)
                    s.push_transform(&Transform::from_row(*w, 0.0, 0.0, *h, *x, pre_add(*y, -*h)));
                    s.draw_image(image.clone(), Size::from_wh(1.0, 1.0).unwrap());
                    s.pop();
                }
            }
            if clip.is_some() {
                s.pop();
            }
        }
        (0..3 + usize::from(form.is_some())).for_each(|_| s.pop());
        true
    }

    fn metafile_ready(&mut self, mut d: Drawing) -> Option<Ready> {
        let num = |v: f32| pdf_num(v.into());
        let mut ops = Vec::new();
        // (The document's own defaults have no say in a picture.)
        let plain = Doc::default();
        let drawn = std::mem::take(&mut d.ops);
        let area = |[l, t, r, b]: Box4| {
            let mut path = PathBuilder::new();
            path.push_rect(Rect::from_xywh(num(d.across(l)), num(d.up(b)), num(d.across(r.saturating_sub(l))), num(d.tall(b.saturating_sub(t))))?);
            path.finish()
        };
        let solid = |c: Rgb| Fill { paint: crate::color(c), ..Default::default() };
        for Op { clip, what } in drawn {
            // (What nothing of is left shows nothing.)
            let empty = |b: &Box4| b[2] <= b[0] || b[3] <= b[1];
            if clip.as_ref().is_some_and(empty) || matches!(&what, What::Fill { at, .. } if empty(at)) {
                continue;
            }
            let op = match what {
                What::Fill { at, color } => ReadyOp::Fill(area(at)?, solid(color)),
                What::Line { from, to, width, color, square_cap } => {
                    let mut path = PathBuilder::new();
                    path.move_to(num(d.across(from[0])), num(d.up(from[1])));
                    path.line_to(num(d.across(to[0])), num(d.up(to[1])));
                    let cap = if square_cap { LineCap::Square } else { LineCap::Butt };
                    let stroke = Stroke { paint: crate::color(color), width: num(d.across(width)), line_cap: cap, line_join: LineJoin::Round, ..Default::default() };
                    ReadyOp::Line(path.finish()?, stroke)
                }
                What::Rect { at, fill, stroke } => {
                    let stroke = stroke.map(|(width, color)| Stroke { paint: crate::color(color), width: num(d.across(width)), line_cap: LineCap::Butt, line_join: LineJoin::Round, ..Default::default() });
                    ReadyOp::Rect(area(at)?, fill.map(solid), stroke)
                }
                What::Polygon { points, fill, stroke } => {
                    let mut path = PathBuilder::new();
                    for (i, [x, y]) in points.iter().enumerate() {
                        if i == 0 {
                            path.move_to(num(d.across(*x)), num(d.up(*y)));
                        } else {
                            path.line_to(num(d.across(*x)), num(d.up(*y)));
                        }
                    }
                    path.close();
                    let stroke = stroke.map(|(width, color)| Stroke { paint: crate::color(color), width: num(d.across(width)), line_cap: LineCap::Butt, line_join: LineJoin::Round, ..Default::default() });
                    ReadyOp::Polygon(path.finish()?, fill.map(solid), stroke)
                }
                What::Image { at: [l, t, r, b], pixels: p } => {
                    let at = [d.across(l), d.up(t), d.across(r.saturating_sub(l)), d.tall(b.saturating_sub(t))].map(num);
                    let (size, has_alpha) = (p.size, p.alpha.is_some());
                    let word = WordLossless { color: p.rgb, bpc: 8, palette: None, alpha: p.alpha, alpha_bpc: 8, black_matte: has_alpha };
                    let key = [&word.color[..], word.alpha.as_deref().unwrap_or_default()].concat();
                    ReadyOp::Image { image: Image::from_word_lossless(key.into(), size, ImageColorspace::Rgb, has_alpha, 0, move |_| Ok(word)), at }
                }
                What::Text(t) => {
                    let name = Some(FontRef::Name(t.face.as_str().into()));
                    let props = CharProps { fonts: Fonts { ascii: name.clone(), h_ansi: name, ..Default::default() }, bold: Some(t.bold), italic: Some(t.italic), color: Some(Color::Rgb(t.color)), ..Default::default() };
                    let (style, _) = self.engine.shaper.draw_style(&plain, None, &props);
                    let size = num(d.across(t.em));
                    let runs = self.engine.shaper.glyph_runs(&t.text, &style);
                    let [run] = &runs[..] else { return None };
                    if size <= 0.0 || run.embolden || run.skew != 0.0 || !style.prints(&t.text) || run.glyphs.len() != t.advances.len() {
                        return None;
                    }
                    let (font, widths) = self.font(&run.font, &style)?;
                    let glyphs = run.glyphs.iter().zip(&t.advances).map(|(g, a)| (g.0, g.4.clone(), widths.get(g.0 as usize).copied().unwrap_or(0).into(), d.across(*a)));
                    ReadyOp::Text { font, size, at: [num(d.across(t.at[0])), num(d.up(t.at[1]))], fill: solid(t.color), glyphs: glyphs.collect(), text: t.text, turned: t.turned }
                }
            };
            ops.push((if let Some(c) = clip { Some(area(c)?) } else { None }, op));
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
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.0006, "{a} isn't {b}");
        near(d.size[0], 104.436);
        near(d.size[1], 67.926);
        let [Op { clip, what: What::Text(t) }] = &d.ops[..] else { panic!() };
        // Word: `11.173 Tf`, `40.228 8.9605 Tm`, a clip 102.61 by 67.09 from the top.
        near(d.across(t.em), 11.173);
        near(d.across(t.at[0]), 40.228);
        near(d.up(t.at[1]), 8.9605);
        let clip = clip.unwrap();
        near(d.across(clip[2]) / 10.0, 10.261);
        near(d.tall(clip[3]), 67.09);
        // Each rounded by itself: `TJ` numbers 18, 50, 50 and 14 after the first four letters.
        assert_eq!(t.advances, [247, 82, 82, 247, 247]);
        assert_eq!(t.text, "Slide");
    }

    /// `tdf122594`: a sheet's grid, in a file of 96 dpi with EMF+ records, whose plain ones count after a
    /// `GetDC` only.
    fn sheet() -> Vec<u8> {
        let plus = |records: &[[i32; 7]]| {
            let data: Vec<i32> = records.iter().flat_map(|r| r[..(r[1] / 4) as usize].to_vec()).collect();
            record(70, &[&[data.len() as i32 * 4 + 4, i32::from_le_bytes(*b"EMF+")][..], &data].concat())
        };
        let header = [0x1_4001, 28, 16, 0xDBC0_1002u32 as i32, 1, 96, 96];
        let get_dc = [0x4004, 12, 0, 0, 0, 0, 0];
        let line = |from: [i32; 2], to: [i32; 2]| [record(27, &from), record(54, &to)].concat();
        let fill = |[x, y, w, h]: [i32; 4]| record(76, &[0, 0, 0, 0, x, y, w, h, 0xF0_0021, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        emf([5108, 1084], [1024, 768, 271, 203], &[
            plus(&[header]),
            fill([0, 0, 9, 9]),
            plus(&[get_dc]),
            record(30, &[0, 0, 193, 41]),
            record(39, &[2, 0, 0xD4_D4D4, 0]),
            record(37, &[2]),
            record(38, &[3, 0, 0, 0, 0xD4_D4D4]),
            record(37, &[3]),
            line([0, 20], [192, 20]),
            fill([0, 20, 192, 1]),
            line([64, 0], [64, 41]),
            plus(&[[0x4002, 12, 0, 0, 0, 0, 0]]),
            fill([0, 0, 9, 9]),
        ])
    }

    #[test]
    fn grid_lines_are_where_word_has_them() {
        let d = read(&sheet()).unwrap();
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.0051, "{a} isn't {b}");
        let [across, fill, down] = &d.ops[..] else { panic!("{} operations", d.ops.len()) };
        let clip = across.clip.unwrap();
        near(d.across(clip[2]), 145.5);
        near(d.tall(clip[3]), 31.5);
        // `0.75 w`, `0.375 15.758 m 144.35 15.758 l`, `48.625 31.133 m 48.625 0.40783 l`.
        let line = |op: &Op, want: [f32; 4]| {
            let What::Line { from, to, width, .. } = op.what else { panic!() };
            near(d.across(width), 0.75);
            [d.across(from[0]), d.up(from[1]), d.across(to[0]), d.up(to[1])].into_iter().zip(want).for_each(|(a, b)| near(a, b));
        };
        line(across, [0.375, 15.758, 144.35, 15.758]);
        line(down, [48.625, 31.133, 48.625, 0.40783]);
        // `0 15.383 144.75 0.75 re`: its top is 614.48 units down, which is 614.5 in sixteenths.
        let What::Fill { at: [l, t, r, b], .. } = fill.what else { panic!() };
        assert_eq!((l, t), (0, 615));
        near(d.up(b), 15.383);
        near(d.across(r), 144.75);
    }

    #[test]
    fn rectangles_and_wide_and_alternate_pens_are_where_word_has_them() {
        // `wDateValueFormat`: a bar, a diagonal of a pen 2 wide, an alternate pen's grid line and
        // a legend line of a geometric pen 2 wide, on a screen of 1600 by 900 over 382 by 215 mm.
        let pen = |id, style, width, color| record(38, &[id, style, width, 0, color]);
        let ext = |id, style, width, color| record(95, &[id, 56, 0, 56, 0, style, width, 0, color, 0, 0, 0]);
        let d = read(&emf([14325, 9556], [1600, 900, 382, 215], &[
            record(39, &[6, 0, 0xFF_0000, 0]),
            record(37, &[6]),
            pen(5, 0, 1, 0x80_0000),
            record(37, &[5]),
            record(43, &[80, 214, 87, 366]),
            pen(5, 0, 2, 0xFF),
            record(37, &[5]),
            record(27, &[66, 88]),
            record(54, &[83, 78]),
            ext(5, 520, 1, 0x80_8080),
            record(37, &[5]),
            record(27, &[48, 285]),
            record(54, &[591, 285]),
            ext(5, 66048, 2, 0xFF_0000),
            record(37, &[5]),
            record(27, &[54, 23]),
            record(54, &[68, 23]),
        ]))
        .unwrap();
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.0051, "{a} isn't {b}");
        let [rect, diagonal, alternate, legend] = &d.ops[..] else { panic!("{} operations", d.ops.len()) };
        // Word: `54.238 23.109 4.7374 103.17 re B*`, stroke 0.67677 wide.
        let What::Rect { at, fill, stroke } = rect.what else { panic!() };
        assert_eq!(fill, Some(Rgb(0x0000FF)));
        let (width, _) = stroke.unwrap();
        near(d.across(width), 0.67677);
        near(d.across(at[0]), 54.238);
        near(d.up(at[3]), 23.109);
        near(d.across(at[2] - at[0]), 4.7374);
        near(d.tall(at[3] - at[1]), 103.17);
        let line = |op: &Op, want: [f32; 5], square: bool| {
            let What::Line { from, to, width, square_cap, .. } = op.what else { panic!() };
            assert_eq!(square_cap, square);
            [d.across(from[0]), d.up(from[1]), d.across(to[0]), d.up(to[1]), d.across(width)].into_iter().zip(want).for_each(|(a, b)| near(a, b));
        };
        // Word: `44.739 211.82 m 56.269 218.62 l`, 1.3535 wide, butt caps.
        line(diagonal, [44.739, 211.82, 56.269, 218.62, 1.3535], false);
        // Word: `32.872 77.741 m 400.31 77.741 l`, 0.14 wide.
        line(alternate, [32.872, 77.741, 400.31, 77.741, 0.14], true);
        // Word: `36.957 255.59 m 45.755 255.59 l`, 1.3535 wide, square caps.
        line(legend, [36.957, 255.59, 45.755, 255.59, 1.3535], true);
    }

    #[test]
    fn polygons_are_where_word_has_them() {
        // `tdf122563`: a table's top grid line as a polygon, in a window of 2540 logical units
        // to 96 pixels, in a file whose EMF+ header says 94 by 96 dpi.
        let plus = |records: &[[i32; 7]]| {
            let data: Vec<i32> = records.iter().flat_map(|r| r[..(r[1] / 4) as usize].to_vec()).collect();
            record(70, &[&[data.len() as i32 * 4 + 4, i32::from_le_bytes(*b"EMF+")][..], &data].concat())
        };
        let d = read(&emf([9031, 2257], [341, 85, 90, 22], &[
            plus(&[[0x1_4001, 28, 16, 0xDBC0_1002u32 as i32, 1, 94, 96], [0x4004, 12, 0, 0, 0, 0, 0]]),
            record(17, &[8]),
            record(11, &[96, 96]),
            record(9, &[2540, 2540]),
            record(39, &[1, 0, 0, 0]),
            record(37, &[1]),
            record(38, &[2, 5, 0, 0, 0xFF_FFFF]),
            record(37, &[2]),
            record(3, &[-13, -13, 11258, 13, 7, -13, 13, -13, 0, -13, -13, 11258, -13, 11258, 0, 11258, 13, -13, 13]),
        ]))
        .unwrap();
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.013, "{a} isn't {b}");
        let [Op { what: What::Polygon { points, fill, stroke }, .. }] = &d.ops[..] else { panic!("{} operations", d.ops.len()) };
        assert_eq!(*fill, Some(Rgb(0)));
        assert_eq!(*stroke, None);
        // Word: `-0.37062 65.789 m -0.37062 66.152 l -0.37062 66.515 l 326.69 66.515 l … h f*`.
        let want = [[-0.37062, 65.789], [-0.37062, 66.152], [-0.37062, 66.515], [326.69, 66.515], [326.69, 66.152], [326.69, 65.789], [-0.37062, 65.789]];
        assert_eq!(points.len(), want.len());
        for ([x, y], [wx, wy]) in points.iter().zip(want) {
            near(d.across(*x), wx);
            near(d.up(*y), wy);
        }
    }

    #[test]
    fn opaque_text_fills_its_rectangle_with_the_background_colour() {
        // `tdf122563` and `mathtype`: the opaque option with an empty rectangle fills nothing;
        // with a rectangle it fills that rectangle in the background colour, under the text.
        let mut opaque = words([40, 47], [102, 66], "Slide", &[6, 2, 2, 6, 6]);
        opaque[52..56].copy_from_slice(&2i32.to_le_bytes());
        let d = read(&emf([3649, 2361], [1366, 768, 482, 271], &[record(18, &[1]), record(25, &[0xFF]), font(-11, "Tahoma"), record(37, &[1]), opaque])).unwrap();
        let [fill, text] = &d.ops[..] else { panic!("{} operations", d.ops.len()) };
        let What::Fill { at, color } = fill.what else { panic!() };
        assert_eq!(color, Rgb(0xFF_0000));
        assert_eq!(at[0], 0);
        assert!(matches!(text.what, What::Text(_)));
    }

    #[test]
    fn stretch_dibits_copies_a_whole_bitmap() {
        // `tdf109137`: a 312 by 703, 24-bit bitmap copied whole; here 2 by 2, rows padded to
        // 8 bytes, the bottom row first in the file.
        let bmi = [40, 2, 2, 1 | 24 << 16, 0, 16, 0, 0, 0, 0];
        let bits = [0x00FF_0000, 0x0000_00FFu32 as i32, 0xFF00_00FFu32 as i32, 0x0000_FFFF];
        let mut data = vec![0, 0, 1, 1, 0, 0, 0, 0, 2, 2, 80, 40, 120, 16, 0, 0xCC_0020u32 as i32, 2, 2];
        data.extend(bmi);
        data.extend(bits);
        let d = read(&emf([1000, 1000], [100, 100, 25, 25], &[record(81, &data)])).unwrap();
        let [Op { what: What::Image { pixels, .. }, .. }] = &d.ops[..] else { panic!("{} operations", d.ops.len()) };
        assert_eq!(pixels.size, (2, 2));
        // Bottom row (red, green) first, then the top row (blue, white), as red-green-blue.
        assert_eq!(pixels.rgb, [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
    }

    #[test]
    fn turned_text_goes_up_from_its_reference_point() {
        // `wDateValueFormat`: Arial turned a quarter turn, centred on (0, 206) with advances
        // summing to 94, so the baseline starts 47 units below the reference point.
        let mut turned_font = font(-12, "Arial");
        turned_font[20..24].copy_from_slice(&900i32.to_le_bytes());
        let d = read(&emf([14325, 9556], [1600, 900, 382, 215], &[
            record(18, &[1]),
            turned_font,
            record(37, &[1]),
            record(22, &[6]),
            words([0, 206], [0, 0], "Partikelanzahl [#]", &[8, 7, 4, 3, 3, 6, 7, 3, 7, 7, 6, 7, 7, 3, 3, 3, 7, 3]),
        ]))
        .unwrap();
        let [Op { what: What::Text(t), .. }] = &d.ops[..] else { panic!("{} operations", d.ops.len()) };
        assert!(t.turned);
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.02, "{a} isn't {b}");
        // Word: `0 1 -1 0 8.1454 99.822 Tm` in a form 399 pixels tall at 0.67677 pt a pixel.
        near(d.across(t.at[0]), 8.1454);
        near(d.up(t.at[1]), 99.822);
    }

    #[test]
    fn damaged_metafiles_and_others_stay_pictures() {
        for whole in [label(), sheet()] {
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
        }
        // A record that isn't covered (`EMR_PAINTRGN`).
        assert!(read(&emf([3649, 2361], [1366, 768, 482, 271], &[record(74, &[0; 6])])).is_none());
    }
}

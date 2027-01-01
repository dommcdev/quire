//! Windows metafiles (WMF, EMF) to SVG, so pictures Word stores that way (equations, clip art,
//! charts, pasted drawings) can be shown and printed. Covers the GDI drawing records documents
//! use: lines, polygons, beziers, paths, rectangles, ellipses, arcs, text and bitmaps, with
//! window/viewport mapping and world transforms. EMF+ records are skipped (dual files carry GDI
//! records too); clipping is ignored, and of the raster operations only the ones icons use work.

use std::fmt::Write as _;

use crate::gdi_fonts;
use quire_model::fonts::{BUNDLED, SUBSTITUTES};
use quire_model::symbols::symbol_to_unicode;

fn u16_at(b: &[u8], o: usize) -> u16 {
    if o + 2 <= b.len() {
        u16::from_le_bytes([b[o], b[o + 1]])
    } else {
        0
    }
}
fn i16_at(b: &[u8], o: usize) -> i16 {
    u16_at(b, o) as i16
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    if o + 4 <= b.len() {
        u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
    } else {
        0
    }
}
fn i32_at(b: &[u8], o: usize) -> i32 {
    u32_at(b, o) as i32
}
fn f32_at(b: &[u8], o: usize) -> f32 {
    f32::from_bits(u32_at(b, o))
}

/// Whether `b` looks like an EMF or WMF file.
pub fn is_metafile(b: &[u8]) -> bool {
    is_emf(b) || is_wmf(b)
}

fn is_emf(b: &[u8]) -> bool {
    u32_at(b, 0) == 1 && b.get(40..44) == Some(b" EMF")
}

fn is_wmf(b: &[u8]) -> bool {
    u32_at(b, 0) == 0x9AC6_CDD7
        || (matches!(u16_at(b, 0), 1 | 2)
            && u16_at(b, 2) == 9
            && matches!(u16_at(b, 4), 0x0100 | 0x0300))
}

/// Converts a WMF or EMF to an SVG document.
pub fn to_svg(b: &[u8]) -> Option<String> {
    if is_emf(b) {
        emf(b)
    } else if is_wmf(b) {
        wmf(b)
    } else {
        None
    }
}

/// An affine transform `[a, b, c, d, e, f]`: x' = a x + c y + e, y' = b x + d y + f.
type M = [f64; 6];
const ID: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn mul(p: &M, q: &M) -> M {
    // p then q.
    [
        p[0] * q[0] + p[1] * q[2],
        p[0] * q[1] + p[1] * q[3],
        p[2] * q[0] + p[3] * q[2],
        p[2] * q[1] + p[3] * q[3],
        p[4] * q[0] + p[5] * q[2] + q[4],
        p[4] * q[1] + p[5] * q[3] + q[5],
    ]
}

fn apply(m: &M, x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

#[derive(Clone, Copy, Debug)]
struct Pen {
    style: u32,
    width: f64,
    color: u32,
}

#[derive(Clone, Copy, Debug)]
struct Brush {
    style: u32,
    color: u32,
}

#[derive(Clone, Debug)]
struct Font {
    height: f64,
    weight: i32,
    italic: bool,
    underline: bool,
    strike: bool,
    escapement: f64,
    face: String,
    /// `lfPitchAndFamily`: what kind of font to use when the face isn't there.
    family: u8,
}

impl Font {
    /// The CSS family list: the face, its stand-ins, then the kind of font GDI would pick.
    fn families(&self) -> String {
        let lower = self.face.to_ascii_lowercase();
        let subs = SUBSTITUTES.iter().find(|(n, _)| *n == lower).map_or(&[][..], |(_, s)| s);
        let generic = match self.family >> 4 {
            1 => "Times New Roman",
            3 => "Courier New",
            _ => "Arial",
        };
        let generic_subs = SUBSTITUTES.iter().find(|(n, _)| generic.eq_ignore_ascii_case(n)).map_or(&[][..], |(_, s)| s);
        let quoted = |n: &str| format!("'{}'", n.replace('\'', ""));
        std::iter::once(self.face.as_str()).chain(subs.iter().copied()).chain([generic]).chain(generic_subs.iter().copied()).map(quoted).collect::<Vec<_>>().join(", ")
    }
}

/// How a bitmap goes onto what's already drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Blit {
    Copy,
    /// `SRCAND`: white leaves the picture as it is (the mask half of an icon).
    And,
    /// `SRCPAINT`, `SRCINVERT`: black leaves the picture as it is (the colour half).
    Or,
    /// `AlphaBlend` with premultiplied pixels, all faded by this much.
    Alpha(u8),
}

impl Blit {
    fn from_rop(rop: u32) -> Blit {
        match rop {
            0x0088_00C6 => Blit::And,
            0x00EE_0086 | 0x0066_0046 => Blit::Or,
            _ => Blit::Copy,
        }
    }
}

/// The raster operation that leaves the picture alone.
const ROP_NOP: u32 = 0x00AA_0029;
const R2_XORPEN: u32 = 7;
const R2_COPYPEN: u32 = 13;

#[derive(Clone, Debug)]
enum Obj {
    Pen(Pen),
    Brush(Brush),
    Font(Font),
    /// A WMF region: its rectangles.
    Region(Vec<Box4>),
    Other,
}

/// Left, top, right, bottom.
type Box4 = [f64; 4];

fn intersect(a: Box4, b: Box4) -> Option<Box4> {
    let r = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
    (r[0] < r[2] && r[1] < r[3]).then_some(r)
}

/// The parts of the disjoint rectangles `a` outside every rectangle of `b`.
fn subtract(a: &[Box4], b: &[Box4]) -> Vec<Box4> {
    let mut left = a.to_vec();
    for &cut in b {
        left = left
            .into_iter()
            .flat_map(|r| match intersect(r, cut) {
                None => vec![r],
                Some(c) => [[r[0], r[1], r[2], c[1]], [r[0], c[3], r[2], r[3]], [r[0], c[1], c[0], c[3]], [c[2], c[1], r[2], c[3]]]
                    .into_iter()
                    .filter(|p| p[0] < p[2] && p[1] < p[3])
                    .collect(),
            })
            .collect();
    }
    left
}

/// SVG path data of `rects`.
fn rects_d(rects: &[Box4]) -> String {
    rects.iter().map(|[l, t, r, b]| format!("M{l:.2} {t:.2} H{r:.2} V{b:.2} H{l:.2} Z ")).collect()
}

/// Wider than any drawing: the clip region when nothing is clipped.
const EVERYWHERE: Box4 = [-1e6, -1e6, 1e6, 1e6];

/// The clip region, in device space.
#[derive(Clone, Debug)]
enum Clip {
    /// Disjoint rectangles.
    Rects(Vec<Box4>),
    /// The `<clipPath>` with this number.
    Path(usize),
}

/// `RGN_AND`, `RGN_OR`, `RGN_XOR`, `RGN_DIFF` and `RGN_COPY`: how a new region joins the clip region.
const RGN_AND: u32 = 1;
const RGN_OR: u32 = 2;
const RGN_XOR: u32 = 3;
const RGN_DIFF: u32 = 4;
const RGN_COPY: u32 = 5;

/// The rectangles of an EMF `RGNDATA`.
fn rgn_data(b: &[u8]) -> Vec<Box4> {
    let n = (u32_at(b, 8) as usize).min(b.len() / 16);
    let at = u32_at(b, 0) as usize;
    (0..n).map(|i| [0, 4, 8, 12].map(|k| i32_at(b, at + i * 16 + k) as f64)).collect()
}

#[derive(Clone, Debug)]
struct Dc {
    world: M,
    map_mode: u32,
    win_org: (f64, f64),
    win_ext: (f64, f64),
    vp_org: (f64, f64),
    vp_ext: (f64, f64),
    pen: Pen,
    brush: Brush,
    font: Font,
    text_color: u32,
    back_color: u32,
    text_align: u32,
    fill_rule_winding: bool,
    pos: (f64, f64),
    clip: Option<Clip>,
}

impl Default for Dc {
    fn default() -> Self {
        Dc {
            world: ID,
            map_mode: 1,
            win_org: (0.0, 0.0),
            win_ext: (1.0, 1.0),
            vp_org: (0.0, 0.0),
            vp_ext: (1.0, 1.0),
            pen: Pen {
                style: 0,
                width: 0.0,
                color: 0,
            },
            brush: Brush {
                style: 0,
                color: 0xFFFFFF,
            },
            font: Font {
                height: 12.0,
                weight: 400,
                italic: false,
                underline: false,
                strike: false,
                escapement: 0.0,
                face: "Arial".into(),
                family: 0,
            },
            text_color: 0,
            back_color: 0xFFFFFF,
            text_align: 0,
            fill_rule_winding: false,
            pos: (0.0, 0.0),
            clip: None,
        }
    }
}

/// Drawing state shared by both formats, and the SVG being written.
struct Gdi {
    dc: Dc,
    saved: Vec<Dc>,
    objects: Vec<Option<Obj>>,
    out: String,
    /// Path being built between BeginPath and EndPath (device-space SVG path data).
    path: Option<String>,
    /// The path EndPath finished, until something uses it.
    ready: Option<String>,
    /// `<clipPath>`s written so far.
    clips: usize,
    /// Whether what's drawn now is inside a clipped `<g>`.
    clipped: bool,
    /// The raster operation shapes are drawn with (`SetROP2`), and where in `out` the parts of a
    /// masked picture begin (see [`Gdi::set_rop`]).
    rop: u32,
    masked: Vec<usize>,
    /// Device units per logical unit for mapping modes other than text/anisotropic.
    dev_per_mm: f64,
}

fn rgb(c: u32) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        c & 0xFF,
        (c >> 8) & 0xFF,
        (c >> 16) & 0xFF
    )
}

fn xml_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 0x20 => {}
            c => o.push(c),
        }
    }
    o
}

impl Gdi {
    fn new(dev_per_mm: f64) -> Gdi {
        Gdi {
            dc: Dc::default(),
            saved: Vec::new(),
            objects: Vec::new(),
            out: String::new(),
            path: None,
            ready: None,
            clips: 0,
            clipped: false,
            rop: R2_COPYPEN,
            masked: Vec::new(),
            dev_per_mm,
        }
    }

    /// Logical (page) → device mapping from the window and viewport.
    fn page_to_device(&self) -> M {
        let d = &self.dc;
        let (sx, sy) = match d.map_mode {
            // MM_TEXT.
            1 => (1.0, 1.0),
            // MM_LOMETRIC, MM_HIMETRIC, MM_LOENGLISH, MM_HIENGLISH, MM_TWIPS (y up).
            2 => (0.1 * self.dev_per_mm, -0.1 * self.dev_per_mm),
            3 => (0.01 * self.dev_per_mm, -0.01 * self.dev_per_mm),
            4 => (0.254 * self.dev_per_mm, -0.254 * self.dev_per_mm),
            5 => (0.0254 * self.dev_per_mm, -0.0254 * self.dev_per_mm),
            6 => (
                25.4 / 1440.0 * self.dev_per_mm,
                -25.4 / 1440.0 * self.dev_per_mm,
            ),
            _ => {
                let sx = if d.win_ext.0 != 0.0 {
                    d.vp_ext.0 / d.win_ext.0
                } else {
                    1.0
                };
                let sy = if d.win_ext.1 != 0.0 {
                    d.vp_ext.1 / d.win_ext.1
                } else {
                    1.0
                };
                if d.map_mode == 7 {
                    // Isotropic: the smaller scale both ways, keeping signs.
                    let s = sx.abs().min(sy.abs());
                    (s * sx.signum(), s * sy.signum())
                } else {
                    (sx, sy)
                }
            }
        };
        [
            sx,
            0.0,
            0.0,
            sy,
            d.vp_org.0 - d.win_org.0 * sx,
            d.vp_org.1 - d.win_org.1 * sy,
        ]
    }

    fn m(&self) -> M {
        mul(&self.dc.world, &self.page_to_device())
    }

    fn pt(&self, x: f64, y: f64) -> (f64, f64) {
        apply(&self.m(), x, y)
    }

    /// Device units per logical unit (for pen widths and font sizes).
    fn scale(&self) -> f64 {
        let m = self.m();
        (m[0] * m[3] - m[1] * m[2]).abs().sqrt().max(1e-9)
    }

    fn select(&mut self, i: usize) {
        match self.objects.get(i).cloned().flatten() {
            Some(Obj::Pen(p)) => self.dc.pen = p,
            Some(Obj::Brush(b)) => self.dc.brush = b,
            Some(Obj::Font(f)) => self.dc.font = f,
            _ => {}
        }
    }

    fn select_stock(&mut self, n: u32) {
        match n {
            0 => {
                self.dc.brush = Brush {
                    style: 0,
                    color: 0xFFFFFF,
                }
            }
            1 => {
                self.dc.brush = Brush {
                    style: 0,
                    color: 0xC0C0C0,
                }
            }
            2 => {
                self.dc.brush = Brush {
                    style: 0,
                    color: 0x808080,
                }
            }
            3 => {
                self.dc.brush = Brush {
                    style: 0,
                    color: 0x404040,
                }
            }
            4 => self.dc.brush = Brush { style: 0, color: 0 },
            5 => self.dc.brush = Brush { style: 1, color: 0 },
            6 => {
                self.dc.pen = Pen {
                    style: 0,
                    width: 0.0,
                    color: 0xFFFFFF,
                }
            }
            7 => {
                self.dc.pen = Pen {
                    style: 0,
                    width: 0.0,
                    color: 0,
                }
            }
            8 => {
                self.dc.pen = Pen {
                    style: 5,
                    width: 0.0,
                    color: 0,
                }
            }
            _ => {}
        }
    }

    /// Puts `o` in the lowest free slot (WMF) and returns its index.
    fn add_lowest(&mut self, o: Obj) {
        match self.objects.iter().position(Option::is_none) {
            Some(i) => self.objects[i] = Some(o),
            None => self.objects.push(Some(o)),
        }
    }

    fn put(&mut self, i: usize, o: Obj) {
        if i > 100_000 {
            return;
        }
        if self.objects.len() <= i {
            self.objects.resize(i + 1, None);
        }
        self.objects[i] = Some(o);
    }

    fn stroke_attrs(&self) -> String {
        let p = self.dc.pen;
        let style = p.style & 0xF;
        if style == 5 {
            return " stroke=\"none\"".into();
        }
        // Geometric pens are in logical units; cosmetic and zero-width ones are a device pixel.
        let geometric = p.style & 0x0001_0000 != 0 || p.width > 1.0;
        let w = if geometric {
            p.width * self.scale()
        } else {
            1.0
        }
        .max(0.5);
        let mut s = format!(" stroke=\"{}\" stroke-width=\"{w:.4}\"", rgb(p.color));
        let dash = match style {
            1 => Some([3.0, 1.0]),
            2 => Some([1.0, 1.0]),
            3 => Some([3.0, 1.0]),
            4 => Some([3.0, 1.0]),
            _ => None,
        };
        if let Some(d) = dash {
            write!(
                s,
                " stroke-dasharray=\"{:.3} {:.3}\"",
                d[0] * w * 2.0,
                d[1] * w * 2.0
            )
            .ok();
        }
        let join = match p.style & 0xF000 {
            0x1000 => "bevel",
            0x2000 => "miter",
            _ => "round",
        };
        let cap = match p.style & 0x0F00 {
            0x0100 => "square",
            0x0200 => "butt",
            _ => "round",
        };
        write!(s, " stroke-linejoin=\"{join}\" stroke-linecap=\"{cap}\"").ok();
        s
    }

    fn fill_attrs(&self) -> String {
        let b = self.dc.brush;
        if b.style == 1 {
            return " fill=\"none\"".into();
        }
        format!(
            " fill=\"{}\" fill-rule=\"{}\"",
            rgb(b.color),
            if self.dc.fill_rule_winding {
                "nonzero"
            } else {
                "evenodd"
            }
        )
    }

    fn emit_path(&mut self, d: &str, fill: bool, stroke: bool) {
        if d.is_empty() {
            return;
        }
        let f = if fill {
            self.fill_attrs()
        } else {
            " fill=\"none\"".into()
        };
        let s = if stroke {
            self.stroke_attrs()
        } else {
            String::new()
        };
        writeln!(self.out, "<path d=\"{d}\"{f}{s}/>").ok();
    }

    fn poly_d(&self, pts: &[(f64, f64)], close: bool) -> String {
        let mut d = String::new();
        for (i, &(x, y)) in pts.iter().enumerate() {
            let (x, y) = self.pt(x, y);
            write!(d, "{}{x:.2} {y:.2} ", if i == 0 { "M" } else { "L" }).ok();
        }
        if close && !pts.is_empty() {
            d.push('Z');
        }
        d
    }

    fn polygon(&mut self, pts: &[(f64, f64)]) {
        let d = self.poly_d(pts, true);
        if let Some(p) = &mut self.path {
            p.push_str(&d);
            return;
        }
        self.emit_path(&d, true, true);
    }

    fn polypolygon(&mut self, polys: &[Vec<(f64, f64)>]) {
        let d: String = polys.iter().map(|p| self.poly_d(p, true)).collect();
        if let Some(p) = &mut self.path {
            p.push_str(&d);
            return;
        }
        self.emit_path(&d, true, true);
    }

    fn polyline(&mut self, pts: &[(f64, f64)]) {
        let d = self.poly_d(pts, false);
        if let Some(p) = &mut self.path {
            p.push_str(&d);
            return;
        }
        self.emit_path(&d, false, true);
    }

    /// Lines (or beziers) from the current position through `pts`.
    fn to(&mut self, pts: &[(f64, f64)], bezier: bool) {
        let Some(&last) = pts.last() else { return };
        let (sx, sy) = self.pt(self.dc.pos.0, self.dc.pos.1);
        let mut seg = String::new();
        if bezier {
            for c in pts.chunks(3) {
                if c.len() < 3 {
                    break;
                }
                let a = self.pt(c[0].0, c[0].1);
                let b = self.pt(c[1].0, c[1].1);
                let e = self.pt(c[2].0, c[2].1);
                write!(
                    seg,
                    "C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} ",
                    a.0, a.1, b.0, b.1, e.0, e.1
                )
                .ok();
            }
        } else {
            for &(x, y) in pts {
                let (x, y) = self.pt(x, y);
                write!(seg, "L{x:.2} {y:.2} ").ok();
            }
        }
        self.dc.pos = last;
        match &mut self.path {
            Some(p) => {
                if p.is_empty() {
                    write!(p, "M{sx:.2} {sy:.2} ").ok();
                }
                p.push_str(&seg);
            }
            None => self.emit_path(&format!("M{sx:.2} {sy:.2} {seg}"), false, true),
        }
    }

    fn move_to(&mut self, x: f64, y: f64) {
        self.dc.pos = (x, y);
        let (dx, dy) = self.pt(x, y);
        if let Some(p) = &mut self.path {
            write!(p, "M{dx:.2} {dy:.2} ").ok();
        }
    }

    /// A bezier from its first point (PolyBezier).
    fn bezier(&mut self, pts: &[(f64, f64)]) {
        let Some(&first) = pts.first() else { return };
        let (x, y) = self.pt(first.0, first.1);
        self.dc.pos = first;
        match &mut self.path {
            Some(p) => {
                write!(p, "M{x:.2} {y:.2} ").ok();
                self.to(&pts[1..], true);
            }
            None => {
                self.path = Some(format!("M{x:.2} {y:.2} "));
                self.to(&pts[1..], true);
                let d = self.path.take().unwrap_or_default();
                self.emit_path(&d, false, true);
            }
        }
    }

    fn rect(&mut self, l: f64, t: f64, r: f64, b: f64, rx: f64, ry: f64) {
        if rx > 0.0 && ry > 0.0 {
            return self.round_box([l.min(r), t.min(b), l.max(r), t.max(b)], rx / 2.0, ry / 2.0);
        }
        self.polygon(&[(l, t), (r, t), (r, b), (l, b)]);
    }

    fn ellipse(&mut self, l: f64, t: f64, r: f64, b: f64) {
        self.round_box([l.min(r), t.min(b), l.max(r), t.max(b)], f64::MAX, f64::MAX);
    }

    /// A box whose corners are quarter ellipses of radii `rx`, `ry` (at most half the box), as
    /// curves so it can join a path and take any transform.
    fn round_box(&mut self, [l, t, r, b]: Box4, rx: f64, ry: f64) {
        let (rx, ry) = (rx.min((r - l) / 2.0), ry.min((b - t) / 2.0));
        let mut d = String::new();
        // Clockwise from the right end of the bottom edge's corner; each corner by its centre
        // and the directions the curve starts and ends in.
        for (cx, cy, (ax, ay), (bx, by)) in [
            (r - rx, b - ry, (1.0, 0.0), (0.0, 1.0)),
            (l + rx, b - ry, (0.0, 1.0), (-1.0, 0.0)),
            (l + rx, t + ry, (-1.0, 0.0), (0.0, -1.0)),
            (r - rx, t + ry, (0.0, -1.0), (1.0, 0.0)),
        ] {
            let k = 0.552_284_75;
            let p = |x: f64, y: f64| self.pt(cx + x * rx, cy + y * ry);
            let (s, c1, c2, e) = (p(ax, ay), p(ax + bx * k, ay + by * k), p(bx + ax * k, by + ay * k), p(bx, by));
            write!(
                d,
                "{}{:.2} {:.2} C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} ",
                if d.is_empty() { "M" } else { "L" },
                s.0, s.1, c1.0, c1.1, c2.0, c2.1, e.0, e.1
            )
            .ok();
        }
        d.push('Z');
        match &mut self.path {
            Some(p) => p.push_str(&d),
            None => self.emit_path(&d, true, true),
        }
    }

    /// Fills logical rectangles with the brush, as FillRgn and PaintRgn do.
    fn fill_rects(&mut self, rects: &[Box4]) {
        let d: String = rects.iter().map(|&[l, t, r, b]| self.poly_d(&[(l, t), (r, t), (r, b), (l, b)], true)).collect();
        self.emit_path(&d, true, false);
    }

    /// SetROP2. A picture drawn by exclusive or, a black shape over it and the same picture again
    /// leave the picture inside the shape and what was there before around it: how programs clip a
    /// gradient to a shape.
    fn set_rop(&mut self, rop: u32) {
        if rop == std::mem::replace(&mut self.rop, rop) {
            return;
        }
        match (rop, self.masked.len()) {
            (R2_XORPEN, 0 | 2) | (R2_COPYPEN, 1) => self.masked.push(self.out.len()),
            (R2_COPYPEN, 3) => {
                let at = std::mem::take(&mut self.masked);
                self.mask(at[0], at[1], at[2]);
            }
            _ => self.masked.clear(),
        }
    }

    /// Clips the picture written from `again` on to the black shapes from `mask` on, in place of
    /// the same picture from `first` on.
    fn mask(&mut self, first: usize, mask: usize, again: usize) {
        let picture = &self.out[again..];
        let drawn = |part: &str| part.lines().filter(|l| !l.starts_with("<clipPath") && !l.starts_with("<g")).map(str::to_owned).collect::<Vec<_>>();
        let balanced = picture.matches("<g ").count() == picture.matches("</g>").count();
        if !balanced || drawn(picture) != drawn(&self.out[first..mask]) {
            return;
        }
        let shapes: Option<String> = self.out[mask..again]
            .lines()
            .map(|l| {
                let (d, rest) = l.strip_prefix("<path d=\"")?.split_once('"')?;
                let rule = rest.strip_prefix(" fill=\"#000000\" fill-rule=\"")?.split('"').next()?;
                Some(format!("<path d=\"{d}\" clip-rule=\"{rule}\"/>"))
            })
            .collect();
        let Some(shapes) = shapes.filter(|s| !s.is_empty()) else { return };
        let picture = picture.to_owned();
        self.out.truncate(first);
        let id = self.clip_path(&shapes, None);
        write!(self.out, "<g clip-path=\"url(#c{id})\">\n{picture}</g>\n").ok();
    }

    /// Clips what's drawn from here on.
    fn set_clip(&mut self, clip: Option<Clip>) {
        if self.clipped {
            self.out.push_str("</g>\n");
        }
        self.clipped = clip.is_some();
        let id = match &clip {
            None => None,
            Some(Clip::Path(id)) => Some(*id),
            Some(Clip::Rects(r)) => Some(self.clip_path(&format!("<path d=\"{}\"/>", rects_d(r)), None)),
        };
        if let Some(id) = id {
            writeln!(self.out, "<g clip-path=\"url(#c{id})\">").ok();
        }
        self.dc.clip = clip;
    }

    /// Writes a `<clipPath>` of `shapes`, inside the clip path `within`, and returns its number.
    fn clip_path(&mut self, shapes: &str, within: Option<usize>) -> usize {
        self.clips += 1;
        let within = within.map_or(String::new(), |w| format!(" clip-path=\"url(#c{w})\""));
        writeln!(self.out, "<clipPath id=\"c{}\"{within}>{shapes}</clipPath>", self.clips).ok();
        self.clips
    }

    /// Joins rectangles in device space to the clip region.
    fn clip_rects(&mut self, new: Vec<Box4>, mode: u32) {
        if let Some(Clip::Path(_)) = self.dc.clip
            && mode != RGN_COPY
        {
            return self.clip_shape(&rects_d(&new), "nonzero", mode);
        }
        // A region's rectangles are disjoint already, but don't trust the file.
        let new = new.iter().fold(Vec::new(), |mut all, &r| {
            all.extend(subtract(&[r], &all));
            all
        });
        let old = match &self.dc.clip {
            Some(Clip::Rects(r)) => r.clone(),
            _ => vec![EVERYWHERE],
        };
        let rects = match mode {
            RGN_AND => old.iter().flat_map(|&a| new.iter().filter_map(move |&b| intersect(a, b))).collect(),
            RGN_OR => [subtract(&old, &new), new].concat(),
            RGN_XOR => [subtract(&old, &new), subtract(&new, &old)].concat(),
            RGN_DIFF => subtract(&old, &new),
            RGN_COPY => new,
            _ => return,
        };
        self.set_clip(Some(Clip::Rects(rects)));
    }

    /// Joins a device-space path to the clip region.
    fn clip_shape(&mut self, d: &str, rule: &str, mode: u32) {
        let all = rects_d(&[EVERYWHERE]);
        let shape = format!("<path d=\"{d}\" clip-rule=\"{rule}\"/>");
        let outside = format!("<path d=\"{all}{d}\" clip-rule=\"evenodd\"/>");
        // The old region, and what's outside it when that's known.
        let (old, not_old) = match self.dc.clip.clone() {
            None => (None, None),
            Some(Clip::Path(id)) => (Some(id), None),
            Some(Clip::Rects(r)) => {
                let old = self.clip_path(&format!("<path d=\"{}\"/>", rects_d(&r)), None);
                let not = (mode == RGN_XOR).then(|| self.clip_path(&format!("<path d=\"{}\"/>", rects_d(&subtract(&[EVERYWHERE], &r))), None));
                (Some(old), not)
            }
        };
        // `shape` or `outside`, only where the region `id` is.
        let within = |path: &str, id: usize| path.replace("/>", &format!(" clip-path=\"url(#c{id})\"/>"));
        let id = match (mode, old) {
            (RGN_AND, _) => self.clip_path(&shape, old),
            (RGN_DIFF, _) | (RGN_XOR, None) => self.clip_path(&outside, old),
            (RGN_COPY, _) => self.clip_path(&shape, None),
            (RGN_OR, None) => return,
            // (Joined from parts that don't overlap: resvg clears where such parts do.)
            (RGN_OR, Some(o)) => self.clip_path(&(shape + &within(&outside, o)), None),
            // After another path clip, only the old region's part is known.
            (RGN_XOR, Some(o)) => {
                let new = not_old.map_or(String::new(), |n| within(&shape, n));
                self.clip_path(&(new + &within(&outside, o)), None)
            }
            _ => return,
        };
        self.set_clip(Some(Clip::Path(id)));
    }

    /// IntersectClipRect or ExcludeClipRect with a logical box.
    fn clip_box(&mut self, l: f64, t: f64, r: f64, b: f64, mode: u32) {
        let m = self.m();
        if m[1] == 0.0 && m[2] == 0.0 {
            let ((x0, y0), (x1, y1)) = (self.pt(l, t), self.pt(r, b));
            self.clip_rects(vec![[x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]], mode);
        } else {
            let d = self.poly_d(&[(l, t), (r, t), (r, b), (l, b)], true);
            self.clip_shape(&d, "nonzero", mode);
        }
    }

    /// OffsetClipRgn by logical units.
    fn offset_clip(&mut self, dx: f64, dy: f64) {
        if let Some(Clip::Rects(r)) = &self.dc.clip {
            let (o, p) = (self.pt(0.0, 0.0), self.pt(dx, dy));
            let (x, y) = (p.0 - o.0, p.1 - o.1);
            let moved = r.iter().map(|b| [b[0] + x, b[1] + y, b[2] + x, b[3] + y]).collect();
            self.set_clip(Some(Clip::Rects(moved)));
        }
    }

    /// RestoreDC, `n` levels back.
    fn restore(&mut self, n: usize) {
        self.saved.truncate((self.saved.len() + 1).saturating_sub(n));
        if let Some(d) = self.saved.pop() {
            let (had, clip) = (self.dc.clip.is_some(), d.clip.clone());
            self.dc = d;
            if had || clip.is_some() {
                self.set_clip(clip);
            }
        }
    }

    /// Arc, chord (`kind` 1) or pie (2) of the ellipse in `box`, counter-clockwise from the
    /// radial through `s` to the one through `e`.
    fn arc(&mut self, bx: [f64; 4], s: (f64, f64), e: (f64, f64), kind: u8) {
        let (cx, cy) = ((bx[0] + bx[2]) / 2.0, (bx[1] + bx[3]) / 2.0);
        let (rx, ry) = ((bx[2] - bx[0]).abs() / 2.0, (bx[3] - bx[1]).abs() / 2.0);
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let a0 = ((s.1 - cy) / ry).atan2((s.0 - cx) / rx);
        let mut a1 = ((e.1 - cy) / ry).atan2((e.0 - cx) / rx);
        // Counter-clockwise on screen (y down) is decreasing angle.
        while a1 >= a0 {
            a1 -= std::f64::consts::TAU;
        }
        let n = (((a0 - a1) / (std::f64::consts::PI / 16.0)).ceil() as usize).max(2);
        let pts: Vec<(f64, f64)> = (0..=n)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f64 / n as f64;
                (cx + rx * a.cos(), cy + ry * a.sin())
            })
            .collect();
        match kind {
            0 => self.polyline(&pts),
            1 => self.polygon(&pts),
            _ => {
                let mut p = vec![(cx, cy)];
                p.extend(pts);
                self.polygon(&p);
            }
        }
    }

    /// Text at logical `(x, y)`. GDI keeps glyphs upright whatever the mapping, so text is
    /// placed in device space, scaled but never mirrored.
    fn text(&mut self, x: f64, y: f64, s: &str, dx: &[f64]) {
        if s.trim().is_empty() {
            return;
        }
        let f = self.dc.font.clone();
        let s: String = s.chars().map(|c| symbol_to_unicode(&f.face, c).unwrap_or(c)).collect();
        let m = self.m();
        let (sx, sy) = (
            (m[0] * m[0] + m[1] * m[1]).sqrt(),
            (m[2] * m[2] + m[3] * m[3]).sqrt(),
        );
        let em = if f.height == 0.0 {
            12.0
        } else if f.height < 0.0 {
            -f.height
        } else {
            gdi_fonts::em_of_cell(&f.face, f.weight >= 600, f.italic, f.height).unwrap_or(f.height * 0.83)
        };
        let size = em * sy;
        let align = self.dc.text_align;
        let anchor = match align & 6 {
            6 => "middle",
            2 => "end",
            _ => "start",
        };
        // Letters hang from the font's ascent in whole units (measured in Word).
        let tall = gdi_fonts::heights(&f.face, f.weight >= 600, f.italic, em);
        let down = match (&tall, align & 24) {
            (None, _) | (_, 24) => 0.0,
            (Some(t), 8) => (t.ascent - t.height) * sy,
            (Some(t), _) => t.ascent * sy,
        };
        let baseline = match align & 24 {
            _ if tall.is_some() => "",
            24 => "",
            8 => " dominant-baseline=\"text-after-edge\"",
            _ => " dominant-baseline=\"text-before-edge\"",
        };
        let (lx, ly) = if align & 1 != 0 { self.dc.pos } else { (x, y) };
        let (px, py) = self.pt(lx, ly);
        // Per-character positions when the record gives advances (device-space x of each).
        let n = s.chars().count();
        let dir = if m[0] < 0.0 { -1.0 } else { 1.0 };
        let xs = if !dx.is_empty() && dx.len() >= n && anchor == "start" {
            let mut acc = px;
            let mut v = Vec::with_capacity(n);
            for d in dx.iter().take(n) {
                v.push(format!("{acc:.2}"));
                acc += d * sx * dir;
            }
            v.join(" ")
        } else {
            format!("{px:.2}")
        };
        let rot = if f.escapement != 0.0 {
            format!(
                " transform=\"rotate({:.2} {px:.2} {py:.2})\"",
                -f.escapement / 10.0
            )
        } else {
            String::new()
        };
        let deco = match (f.underline, f.strike) {
            (true, true) => " text-decoration=\"underline line-through\"",
            (true, false) => " text-decoration=\"underline\"",
            (false, true) => " text-decoration=\"line-through\"",
            _ => "",
        };
        writeln!(
            self.out,
            "<text x=\"{xs}\" y=\"{:.2}\" font-family=\"{}\" font-size=\"{size:.2}\" font-weight=\"{}\"{} fill=\"{}\" text-anchor=\"{anchor}\"{baseline}{deco}{rot} xml:space=\"preserve\">{}</text>",
            py + down,
            xml_escape(&f.families()),
            (f.weight.clamp(100, 900) / 100) * 100,
            if f.italic { " font-style=\"italic\"" } else { "" },
            rgb(self.dc.text_color),
            xml_escape(&s)
        )
        .ok();
        if align & 1 != 0 {
            self.dc.pos.0 += dx.iter().sum::<f64>();
        }
    }

    /// Fills a logical box, without an outline.
    fn fill_box(&mut self, l: f64, t: f64, r: f64, b: f64, brush: Brush) {
        let dc = (self.dc.pen, self.dc.brush);
        self.dc.pen.style = 5;
        self.dc.brush = brush;
        self.rect(l, t, r, b, 0.0, 0.0);
        (self.dc.pen, self.dc.brush) = dc;
    }

    /// A DIB, or its part `src` (left, top, width, height), drawn into the logical box.
    fn bitmap(&mut self, bmi: &[u8], bits: &[u8], [x, y, w, h]: [f64; 4], src: Option<[i32; 4]>, op: Blit) {
        let Some(png) = blit_png(bmi, bits, src, op) else {
            return;
        };
        let m = self.m();
        writeln!(
            self.out,
            "<image x=\"{x:.2}\" y=\"{y:.2}\" width=\"{:.2}\" height=\"{:.2}\" preserveAspectRatio=\"none\" transform=\"matrix({:.6} {:.6} {:.6} {:.6} {:.3} {:.3}){}\" href=\"data:image/png;base64,{}\"/>",
            w.abs(),
            h.abs(),
            m[0],
            m[1],
            m[2],
            m[3],
            m[4],
            m[5],
            // Negative sizes mirror.
            match (w < 0.0, h < 0.0) {
                (false, false) => String::new(),
                (fx, fy) => format!(" translate({:.2} {:.2}) scale({} {}) translate({:.2} {:.2})", x, y, if fx { -1 } else { 1 }, if fy { -1 } else { 1 }, -x, -y),
            },
            base64(&png)
        )
        .ok();
    }

    /// The SVG document: `view` is the picture's box in device space, `size` its natural size in
    /// CSS pixels (96 per inch).
    fn finish(mut self, view: (f64, f64, f64, f64), size: (f64, f64)) -> String {
        let (x, y, w, h) = view;
        let w = w.max(1.0);
        let h = h.max(1.0);
        self.set_clip(None);
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"{x:.2} {y:.2} {w:.2} {h:.2}\" width=\"{:.1}\" height=\"{:.1}\" preserveAspectRatio=\"none\">\n{}</svg>",
            size.0.max(1.0),
            size.1.max(1.0),
            self.out
        )
    }
}

fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        o.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    o
}

fn png(img: &image::DynamicImage) -> Option<Vec<u8>> {
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// The PNG that has `op`'s effect when drawn over the picture.
fn blit_png(bmi: &[u8], bits: &[u8], src: Option<[i32; 4]>, op: Blit) -> Option<Vec<u8>> {
    let mut img = dib_image(bmi, bits)?;
    if op != Blit::Copy {
        let mut px = img.into_rgba8();
        let (w, h) = px.dimensions();
        let alpha32 = u16_at(bmi, 14) == 32;
        let bottom_up = i32_at(bmi, 8) > 0;
        for (x, y, p) in px.enumerate_pixels_mut() {
            match op {
                Blit::And if p.0[..3] == [255; 3] => p.0[3] = 0,
                Blit::Or if p.0[..3] == [0; 3] => p.0[3] = 0,
                Blit::Alpha(fade) => {
                    let row = if bottom_up { h - 1 - y } else { y };
                    let a = if alpha32 { *bits.get((row as usize * w as usize + x as usize) * 4 + 3)? } else { 255 };
                    for c in &mut p.0[..3] {
                        *c = (*c as u32 * 255 / (a as u32).max(1)).min(255) as u8;
                    }
                    p.0[3] = (a as u32 * fade as u32 / 255) as u8;
                }
                _ => {}
            }
        }
        img = px.into();
    }
    if let Some([x, y, w, h]) = src.filter(|s| s[0] >= 0 && s[1] >= 0 && s[2] > 0 && s[3] > 0) {
        img = img.crop_imm(x as u32, y as u32, w as u32, h as u32);
    }
    png(&img)
}

/// A DIB: header and optional palette in `bmi`, pixels in `bits`.
fn dib_image(bmi: &[u8], bits: &[u8]) -> Option<image::DynamicImage> {
    let mut dib = bmi.to_vec();
    dib.extend_from_slice(bits);
    let hs = u32_at(&dib, 0) as usize;
    let (bitc, used, compression) = if hs == 12 {
        (u16_at(&dib, 10) as u32, 0, 0)
    } else {
        (u16_at(&dib, 14) as u32, u32_at(&dib, 32), u32_at(&dib, 16))
    };
    let colors = if used > 0 {
        used as usize
    } else if bitc <= 8 {
        1 << bitc
    } else {
        0
    };
    let masks = if hs == 40 && compression == 3 { 12 } else { 0 };
    let off = 14
        + bmi
            .len()
            .max(hs + colors * if hs == 12 { 3 } else { 4 } + masks);
    let mut file = Vec::with_capacity(dib.len() + 14);
    file.extend_from_slice(b"BM");
    file.extend_from_slice(&((dib.len() + 14) as u32).to_le_bytes());
    file.extend_from_slice(&[0; 4]);
    file.extend_from_slice(&(off as u32).to_le_bytes());
    file.extend_from_slice(&dib);
    image::load_from_memory_with_format(&file, image::ImageFormat::Bmp).ok()
}

// ---- WMF ----------------------------------------------------------------------------------

fn wmf(b: &[u8]) -> Option<String> {
    let mut o = 0;
    let mut bbox: Option<(f64, f64, f64, f64)> = None;
    let mut inch = 1440.0;
    if u32_at(b, 0) == 0x9AC6_CDD7 {
        let (l, t, r, bt) = (
            i16_at(b, 6) as f64,
            i16_at(b, 8) as f64,
            i16_at(b, 10) as f64,
            i16_at(b, 12) as f64,
        );
        bbox = Some((l, t, r, bt));
        inch = (u16_at(b, 14) as f64).max(1.0);
        o = 22;
    }
    let header_words = u16_at(b, o + 2) as usize;
    o += header_words * 2;
    let mut g = Gdi::new(96.0 / 25.4);
    // WMF logical units map straight through the window unless a viewport says otherwise.
    g.dc.map_mode = 8;
    let mut win_set = false;
    if let Some((l, t, r, bt)) = bbox {
        g.dc.win_org = (l, t);
        g.dc.win_ext = (r - l, bt - t);
        g.dc.vp_ext = ((r - l).abs(), (bt - t).abs());
    }
    let mut records = 0;
    while o + 6 <= b.len() && records < 200_000 {
        records += 1;
        let size = u32_at(b, o) as usize * 2;
        let func = u16_at(b, o + 4);
        if size < 6 || o + size > b.len() {
            break;
        }
        let p = &b[o + 6..o + size];
        let s = |i: usize| i16_at(p, i * 2) as f64;
        match func {
            0x0000 => break,
            0x020B => g.dc.win_org = (s(1), s(0)),
            0x020C => {
                g.dc.win_ext = (s(1), s(0));
                if !win_set {
                    g.dc.vp_ext = (s(1).abs(), s(0).abs());
                }
                win_set = true;
            }
            0x020D => g.dc.vp_org = (s(1), s(0)),
            0x020E => g.dc.vp_ext = (s(1), s(0)),
            0x0103 => {}
            0x0201 => g.dc.back_color = u32_at(p, 0),
            0x0209 => g.dc.text_color = u32_at(p, 0),
            0x012E => g.dc.text_align = u16_at(p, 0) as u32,
            0x0104 => g.set_rop(u16_at(p, 0) as u32),
            0x0106 => g.dc.fill_rule_winding = u16_at(p, 0) == 2,
            0x001E => g.saved.push(g.dc.clone()),
            0x0127 => {
                let n = (i16_at(p, 0) as i32).unsigned_abs().max(1) as usize;
                g.restore(n);
            }
            0x02FA => g.add_lowest(Obj::Pen(Pen {
                style: u16_at(p, 0) as u32,
                width: s(1),
                color: u32_at(p, 6),
            })),
            0x02FC => g.add_lowest(Obj::Brush(Brush {
                style: u16_at(p, 0) as u32,
                color: u32_at(p, 2),
            })),
            0x02FB => {
                let face: String = p
                    .get(18..50)
                    .unwrap_or(&[])
                    .iter()
                    .take_while(|&&c| c != 0)
                    .map(|&c| c as char)
                    .collect();
                g.add_lowest(Obj::Font(Font {
                    height: s(0),
                    weight: i16_at(p, 8) as i32,
                    italic: p.get(10).is_some_and(|&v| v != 0),
                    underline: p.get(11).is_some_and(|&v| v != 0),
                    strike: p.get(12).is_some_and(|&v| v != 0),
                    escapement: s(2),
                    face: if face.is_empty() {
                        "Arial".into()
                    } else {
                        face
                    },
                    family: p.get(17).copied().unwrap_or(0),
                }));
            }
            0x06FF => {
                // CreateRegion: scan lines, each with its count of x coordinates, top, bottom,
                // pairs of left and right, and the count again.
                let mut rects = Vec::new();
                let mut k = 11;
                for _ in 0..u16_at(p, 10) {
                    let n = u16_at(p, k * 2) as usize;
                    for i in 0..n / 2 {
                        rects.push([s(k + 3 + i * 2), s(k + 1), s(k + 4 + i * 2), s(k + 2)]);
                    }
                    k += n + 4;
                }
                g.add_lowest(Obj::Region(rects));
            }
            0x00F7 | 0x01F9 | 0x0142 => {
                // Palettes, pattern brushes: still take a slot. Pattern brushes paint grey.
                g.add_lowest(if func == 0x0142 || func == 0x01F9 {
                    Obj::Brush(Brush {
                        style: 0,
                        color: 0x808080,
                    })
                } else {
                    Obj::Other
                });
            }
            0x012D => g.select(u16_at(p, 0) as usize),
            0x01F0 => {
                let i = u16_at(p, 0) as usize;
                if i < g.objects.len() {
                    g.objects[i] = None;
                }
            }
            0x0415 => g.clip_box(s(3), s(2), s(1), s(0), RGN_DIFF),
            0x0416 => g.clip_box(s(3), s(2), s(1), s(0), RGN_AND),
            0x0220 => g.offset_clip(s(1), s(0)),
            // SelectClipRgn: no region clears the clip. Its units are the placeable box's.
            0x012C if u16_at(p, 0) == 0 => g.set_clip(None),
            0x012C => {
                if let Some(Obj::Region(rects)) = g.objects.get(u16_at(p, 0) as usize).cloned().flatten() {
                    let (org, ext) = (g.dc.win_org, g.dc.win_ext);
                    let (l, t, r, b) = bbox.unwrap_or((org.0, org.1, org.0 + ext.0, org.1 + ext.1));
                    let m = g.page_to_device();
                    let at = |x: f64, y: f64| apply(&m, org.0 + (x - l) / (r - l) * ext.0, org.1 + (y - t) / (b - t) * ext.1);
                    let rects = rects.iter().map(|q| {
                        let ((x0, y0), (x1, y1)) = (at(q[0], q[1]), at(q[2], q[3]));
                        [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]
                    });
                    let rects = rects.collect();
                    g.clip_rects(rects, RGN_COPY);
                }
            }
            // PaintRgn, and FillRgn with its own brush.
            0x012B | 0x0228 => {
                if let Some(Obj::Region(rects)) = g.objects.get(u16_at(p, 0) as usize).cloned().flatten() {
                    let brush = g.dc.brush;
                    if func == 0x0228 {
                        g.select(u16_at(p, 2) as usize);
                    }
                    g.fill_rects(&rects);
                    g.dc.brush = brush;
                }
            }
            0x0214 => g.move_to(s(1), s(0)),
            0x0213 => g.to(&[(s(1), s(0))], false),
            0x0324 | 0x0325 => {
                let n = u16_at(p, 0) as usize;
                let pts: Vec<(f64, f64)> = (0..n).map(|i| (s(1 + i * 2), s(2 + i * 2))).collect();
                if func == 0x0324 {
                    g.polygon(&pts);
                } else {
                    g.polyline(&pts);
                }
            }
            0x0538 => {
                let n = u16_at(p, 0) as usize;
                let counts: Vec<usize> = (0..n).map(|i| u16_at(p, 2 + i * 2) as usize).collect();
                let mut k = 1 + n;
                let mut polys = Vec::new();
                for c in counts {
                    polys.push((0..c).map(|i| (s(k + i * 2), s(k + i * 2 + 1))).collect());
                    k += c * 2;
                }
                g.polypolygon(&polys);
            }
            0x041B => g.rect(s(3), s(2), s(1), s(0), 0.0, 0.0),
            0x061C => g.rect(s(5), s(4), s(3), s(2), s(1), s(0)),
            0x0418 => g.ellipse(s(3), s(2), s(1), s(0)),
            0x0817 | 0x0830 | 0x081A => {
                let kind = match func {
                    0x0817 => 0,
                    0x0830 => 1,
                    _ => 2,
                };
                g.arc([s(7), s(6), s(5), s(4)], (s(3), s(2)), (s(1), s(0)), kind);
            }
            0x0521 => {
                let n = u16_at(p, 0) as usize;
                let txt = decode_ansi(p.get(2..2 + n).unwrap_or(&[]));
                let k = 2 + n.div_ceil(2) * 2;
                g.text(i16_at(p, k + 2) as f64, i16_at(p, k) as f64, &txt, &[]);
            }
            0x0A32 => {
                let y = s(0);
                let x = s(1);
                let n = u16_at(p, 4) as usize;
                let opts = u16_at(p, 6);
                let mut k = 8;
                if opts & 0x0006 != 0 {
                    if opts & 0x0002 != 0 {
                        g.fill_box(s(4), s(5), s(6), s(7), Brush { style: 0, color: g.dc.back_color });
                    }
                    k += 8;
                }
                let txt = decode_ansi(p.get(k..k + n).unwrap_or(&[]));
                let k2 = k + n.div_ceil(2) * 2;
                let dx: Vec<f64> = if p.len() >= k2 + n * 2 {
                    (0..n).map(|i| i16_at(p, k2 + i * 2) as f64).collect()
                } else {
                    Vec::new()
                };
                g.text(x, y, &txt, &dx);
            }
            0x061D => {
                // PatBlt: rop, height, width, y, x.
                if u32_at(p, 0) != ROP_NOP && g.dc.brush.style != 1 {
                    g.fill_box(s(5), s(4), s(5) + s(3), s(4) + s(2), g.dc.brush);
                }
            }
            // StretchDIB: rop, usage, srcH, srcW, ySrc, xSrc, destH, destW, yDest, xDest, DIB.
            // DIBStretchBlt: the same without usage. DIBBitBlt: rop, ySrc, xSrc, height, width,
            // yDest, xDest, DIB.
            0x0F43 | 0x0B41 | 0x0940 => {
                let k = match func {
                    0x0F43 => 7,
                    0x0B41 => 6,
                    _ => 4,
                };
                let dest = [s(k + 3), s(k + 2), s(k + 1), s(k)];
                let (bmi, bits) = split_dib(p.get(k * 2 + 8..).unwrap_or(&[]));
                if !bmi.is_empty() {
                    g.bitmap(bmi, bits, dest, None, Blit::from_rop(u32_at(p, 0)));
                }
            }
            _ => {}
        }
        o += size;
    }
    // The picture is the window (or the placeable box) in device space.
    let (l, t, r, bt) = match bbox {
        Some(bb) if !win_set => bb,
        _ => (
            g.dc.win_org.0,
            g.dc.win_org.1,
            g.dc.win_org.0 + g.dc.win_ext.0,
            g.dc.win_org.1 + g.dc.win_ext.1,
        ),
    };
    let m = g.page_to_device();
    let (x0, y0) = apply(&m, l, t);
    let (x1, y1) = apply(&m, r, bt);
    // Natural size from the placeable header's units per inch.
    let natural = match bbox {
        Some((bl, bt2, br, bb)) => (
            (br - bl).abs() / inch * 96.0,
            (bb - bt2).abs() / inch * 96.0,
        ),
        None => (
            (x1 - x0).abs() / 1440.0 * 96.0,
            (y1 - y0).abs() / 1440.0 * 96.0,
        ),
    };
    Some(g.finish(
        (x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs()),
        natural,
    ))
}

fn split_dib(dib: &[u8]) -> (&[u8], &[u8]) {
    let hs = u32_at(dib, 0) as usize;
    if hs < 12 || hs > dib.len() {
        return (&[], &[]);
    }
    let (bitc, used, compression) = if hs == 12 {
        (u16_at(dib, 10) as u32, 0, 0)
    } else {
        (u16_at(dib, 14) as u32, u32_at(dib, 32), u32_at(dib, 16))
    };
    let colors = if used > 0 {
        used as usize
    } else if bitc <= 8 {
        1 << bitc
    } else {
        0
    };
    let masks = if hs == 40 && compression == 3 { 12 } else { 0 };
    let n = (hs + colors * if hs == 12 { 3 } else { 4 } + masks).min(dib.len());
    (&dib[..n], &dib[n..])
}

fn decode_ansi(b: &[u8]) -> String {
    encoding_rs::WINDOWS_1252
        .decode_without_bom_handling(b)
        .0
        .into_owned()
}

// ---- EMF ----------------------------------------------------------------------------------

fn emf(b: &[u8]) -> Option<String> {
    let bounds = (
        i32_at(b, 8) as f64,
        i32_at(b, 12) as f64,
        i32_at(b, 16) as f64,
        i32_at(b, 20) as f64,
    );
    let frame = (
        i32_at(b, 24) as f64,
        i32_at(b, 28) as f64,
        i32_at(b, 32) as f64,
        i32_at(b, 36) as f64,
    );
    let dev = (i32_at(b, 72) as f64, i32_at(b, 76) as f64);
    let mm = (i32_at(b, 80) as f64, i32_at(b, 84) as f64);
    let px_per_mm = if mm.0 > 0.0 && dev.0 > 0.0 {
        dev.0 / mm.0
    } else {
        96.0 / 25.4
    };
    let px_per_mm_y = if mm.1 > 0.0 && dev.1 > 0.0 {
        dev.1 / mm.1
    } else {
        px_per_mm
    };
    let mut g = Gdi::new(px_per_mm);
    let mut o = 0;
    let mut records = 0;
    while o + 8 <= b.len() && records < 500_000 {
        records += 1;
        let ty = u32_at(b, o);
        let size = u32_at(b, o + 4) as usize;
        if size < 8 || o + size > b.len() {
            break;
        }
        let r = &b[o..o + size];
        let p = &r[8..];
        let l = |i: usize| i32_at(p, i * 4) as f64;
        let pts32 = |at: usize, n: usize| -> Vec<(f64, f64)> {
            (0..n)
                .map(|i| {
                    (
                        i32_at(p, at + i * 8) as f64,
                        i32_at(p, at + i * 8 + 4) as f64,
                    )
                })
                .collect()
        };
        let pts16 = |at: usize, n: usize| -> Vec<(f64, f64)> {
            (0..n)
                .map(|i| {
                    (
                        i16_at(p, at + i * 4) as f64,
                        i16_at(p, at + i * 4 + 2) as f64,
                    )
                })
                .collect()
        };
        match ty {
            14 => break,
            2 | 3 | 4 | 5 | 6 => {
                let n = (u32_at(p, 16) as usize).min(p.len());
                let pts = pts32(20, n.min(p.len() / 8));
                match ty {
                    2 => g.bezier(&pts),
                    3 => g.polygon(&pts),
                    4 => g.polyline(&pts),
                    5 => g.to(&pts, true),
                    _ => g.to(&pts, false),
                }
            }
            85..=89 => {
                let n = (u32_at(p, 16) as usize).min(p.len());
                let pts = pts16(20, n.min(p.len() / 4));
                match ty {
                    85 => g.bezier(&pts),
                    86 => g.polygon(&pts),
                    87 => g.polyline(&pts),
                    88 => g.to(&pts, true),
                    _ => g.to(&pts, false),
                }
            }
            7 | 8 | 90 | 91 => {
                let npolys = (u32_at(p, 16) as usize).min(p.len());
                let total = (u32_at(p, 20) as usize).min(p.len());
                if npolys > 100_000 {
                    o += size;
                    continue;
                }
                let counts: Vec<usize> = (0..npolys)
                    .map(|i| u32_at(p, 24 + i * 4) as usize)
                    .collect();
                let at = 24 + npolys * 4;
                let all = if ty >= 90 {
                    pts16(at, total.min(p.len() / 4))
                } else {
                    pts32(at, total.min(p.len() / 8))
                };
                let mut k = 0;
                let mut polys = Vec::new();
                for c in counts {
                    polys.push(all.get(k..(k + c).min(all.len())).unwrap_or(&[]).to_vec());
                    k += c;
                }
                if ty == 8 || ty == 91 {
                    g.polypolygon(&polys);
                } else {
                    for poly in polys {
                        g.polyline(&poly);
                    }
                }
            }
            9 => g.dc.win_ext = (l(0), l(1)),
            10 => g.dc.win_org = (l(0), l(1)),
            11 => g.dc.vp_ext = (l(0), l(1)),
            12 => g.dc.vp_org = (l(0), l(1)),
            17 => g.dc.map_mode = u32_at(p, 0),
            20 => g.set_rop(u32_at(p, 0)),
            19 => g.dc.fill_rule_winding = u32_at(p, 0) == 2,
            22 => g.dc.text_align = u32_at(p, 0),
            24 => g.dc.text_color = u32_at(p, 0),
            25 => g.dc.back_color = u32_at(p, 0),
            27 => g.move_to(l(0), l(1)),
            33 => g.saved.push(g.dc.clone()),
            34 => {
                let n = i32_at(p, 0);
                let k = if n < 0 { n.unsigned_abs() as usize } else { 1 };
                g.restore(k);
            }
            35 => {
                g.dc.world = [
                    f32_at(p, 0),
                    f32_at(p, 4),
                    f32_at(p, 8),
                    f32_at(p, 12),
                    f32_at(p, 16),
                    f32_at(p, 20),
                ]
                .map(|v| v as f64)
            }
            36 => {
                let x = [
                    f32_at(p, 0),
                    f32_at(p, 4),
                    f32_at(p, 8),
                    f32_at(p, 12),
                    f32_at(p, 16),
                    f32_at(p, 20),
                ]
                .map(|v| v as f64);
                g.dc.world = match u32_at(p, 24) {
                    1 => ID,
                    2 => mul(&x, &g.dc.world),
                    3 => mul(&g.dc.world, &x),
                    4 => x,
                    _ => g.dc.world,
                };
            }
            37 => {
                let i = u32_at(p, 0);
                if i & 0x8000_0000 != 0 {
                    g.select_stock(i & 0x7FFF_FFFF);
                } else {
                    g.select(i as usize);
                }
            }
            38 => {
                let i = u32_at(p, 0) as usize;
                g.put(
                    i,
                    Obj::Pen(Pen {
                        style: u32_at(p, 4),
                        width: i32_at(p, 8) as f64,
                        color: u32_at(p, 16),
                    }),
                );
            }
            95 => {
                let i = u32_at(p, 0) as usize;
                let style = u32_at(p, 20);
                let brush_style = u32_at(p, 28);
                g.put(
                    i,
                    Obj::Pen(Pen {
                        style: if brush_style == 1 { 5 } else { style },
                        width: u32_at(p, 24) as f64,
                        color: u32_at(p, 32),
                    }),
                );
            }
            39 => {
                let i = u32_at(p, 0) as usize;
                g.put(
                    i,
                    Obj::Brush(Brush {
                        style: u32_at(p, 4),
                        color: u32_at(p, 8),
                    }),
                );
            }
            93 | 94 => {
                // Pattern brushes: grey.
                g.put(
                    u32_at(p, 0) as usize,
                    Obj::Brush(Brush {
                        style: 0,
                        color: 0x808080,
                    }),
                );
            }
            82 => {
                let i = u32_at(p, 0) as usize;
                let lf = p.get(4..).unwrap_or(&[]);
                let face: String = char::decode_utf16(
                    (0..32)
                        .map(|k| u16_at(lf, 28 + k * 2))
                        .take_while(|&c| c != 0),
                )
                .filter_map(Result::ok)
                .collect();
                g.put(
                    i,
                    Obj::Font(Font {
                        height: i32_at(lf, 0) as f64,
                        weight: i32_at(lf, 16),
                        italic: lf.get(20).is_some_and(|&v| v != 0),
                        underline: lf.get(21).is_some_and(|&v| v != 0),
                        strike: lf.get(22).is_some_and(|&v| v != 0),
                        escapement: i32_at(lf, 8) as f64,
                        face: if face.is_empty() {
                            "Arial".into()
                        } else {
                            face
                        },
                        family: lf.get(27).copied().unwrap_or(0),
                    }),
                );
            }
            40 => {
                let i = u32_at(p, 0) as usize;
                if i < g.objects.len() {
                    g.objects[i] = None;
                }
            }
            42 => g.ellipse(l(0), l(1), l(2), l(3)),
            43 => g.rect(l(0), l(1), l(2), l(3), 0.0, 0.0),
            44 => g.rect(l(0), l(1), l(2), l(3), l(4), l(5)),
            45 | 46 | 47 => {
                let kind = match ty {
                    45 => 0,
                    46 => 1,
                    _ => 2,
                };
                g.arc([l(0), l(1), l(2), l(3)], (l(4), l(5)), (l(6), l(7)), kind);
            }
            54 => g.to(&[(l(0), l(1))], false),
            59 => (g.path, g.ready) = (Some(String::new()), None),
            60 => g.ready = g.path.take(),
            61 => {
                if let Some(pd) = &mut g.path {
                    pd.push_str("Z ");
                }
            }
            62..=64 => {
                let d = g.ready.take().unwrap_or_default();
                g.emit_path(&d, ty != 64, ty != 62);
            }
            67 => {
                if let Some(d) = g.ready.take() {
                    let rule = if g.dc.fill_rule_winding { "nonzero" } else { "evenodd" };
                    g.clip_shape(&d, rule, u32_at(p, 0));
                }
            }
            68 => (g.path, g.ready) = (None, None),
            26 => g.offset_clip(l(0), l(1)),
            29 => g.clip_box(l(0), l(1), l(2), l(3), RGN_DIFF),
            30 => g.clip_box(l(0), l(1), l(2), l(3), RGN_AND),
            // ExtSelectClipRgn: copying no region clears the clip.
            75 if u32_at(p, 0) == 0 => {
                if u32_at(p, 4) == RGN_COPY {
                    g.set_clip(None);
                }
            }
            75 => g.clip_rects(rgn_data(p.get(8..).unwrap_or(&[])), u32_at(p, 4)),
            // FillRgn with its own brush, and PaintRgn.
            71 | 74 => {
                let brush = g.dc.brush;
                if ty == 71 {
                    g.select(u32_at(p, 20) as usize);
                }
                g.fill_rects(&rgn_data(p.get(if ty == 71 { 24 } else { 20 }..).unwrap_or(&[])));
                g.dc.brush = brush;
            }
            83 | 84 => {
                // ExtTextOut: bounds, graphics mode, scales, then EmrText.
                let t = p.get(28..).unwrap_or(&[]);
                let (x, y) = (i32_at(t, 0) as f64, i32_at(t, 4) as f64);
                // (Damaged files have any count.)
                let n = (u32_at(t, 8) as usize).min(r.len());
                let off = u32_at(t, 12) as usize;
                if u32_at(t, 16) & 0x0002 != 0 {
                    let e = |i: usize| i32_at(t, 20 + i * 4) as f64;
                    g.fill_box(e(0), e(1), e(2), e(3), Brush { style: 0, color: g.dc.back_color });
                }
                let off_dx = u32_at(t, 36) as usize;
                let s = if ty == 84 {
                    char::decode_utf16((0..n).map(|k| u16_at(r, off + k * 2)))
                        .map(|c| c.unwrap_or('\u{FFFD}'))
                        .collect::<String>()
                } else {
                    decode_ansi(r.get(off..off + n).unwrap_or(&[]))
                };
                let dx: Vec<f64> = if off_dx > 0 && off_dx + n * 4 <= r.len() {
                    (0..n).map(|k| i32_at(r, off_dx + k * 4) as f64).collect()
                } else {
                    Vec::new()
                };
                g.text(x, y, &s, &dx);
            }
            81 => {
                // StretchDIBits.
                let (xd, yd) = (l(4), l(5));
                let off_bmi = u32_at(p, 40) as usize;
                let cb_bmi = u32_at(p, 44) as usize;
                let off_bits = u32_at(p, 48) as usize;
                let cb_bits = u32_at(p, 52) as usize;
                let (cxd, cyd) = (i32_at(p, 64) as f64, i32_at(p, 68) as f64);
                if let (Some(bmi), Some(bits)) = (
                    r.get(off_bmi..off_bmi + cb_bmi),
                    r.get(off_bits..off_bits + cb_bits),
                ) {
                    g.bitmap(bmi, bits, [xd, yd, cxd, cyd], None, Blit::from_rop(u32_at(p, 60)));
                }
            }
            76 | 77 | 114 => {
                // BitBlt / StretchBlt / AlphaBlend.
                let (xd, yd, cxd, cyd) = (l(4), l(5), l(6), l(7));
                let rop = u32_at(p, 32);
                let off_bmi = u32_at(p, 76) as usize;
                let cb_bmi = u32_at(p, 80) as usize;
                let off_bits = u32_at(p, 84) as usize;
                let cb_bits = u32_at(p, 88) as usize;
                if cb_bmi > 0 {
                    // The blend's opacity is the third byte of its function.
                    let op = if ty == 114 { Blit::Alpha((rop >> 16) as u8) } else { Blit::from_rop(rop) };
                    let src = (ty != 76).then(|| [36, 40, 92, 96].map(|o| i32_at(p, o)));
                    if let (Some(bmi), Some(bits)) = (
                        r.get(off_bmi..off_bmi + cb_bmi),
                        r.get(off_bits..off_bits + cb_bits),
                    ) {
                        g.bitmap(bmi, bits, [xd, yd, cxd, cyd], src, op);
                    }
                } else if rop != ROP_NOP && g.dc.brush.style != 1 {
                    // A pattern blit fills with the brush.
                    g.fill_box(xd, yd, xd + cxd, yd + cyd, g.dc.brush);
                }
            }
            _ => {}
        }
        o += size;
    }
    // The picture's extent: the frame (0.01 mm) in device pixels, else the bounds.
    let (view, natural) = if frame.2 > frame.0 && frame.3 > frame.1 {
        let k = px_per_mm / 100.0;
        let ky = px_per_mm_y / 100.0;
        let mm = ((frame.2 - frame.0) / 100.0, (frame.3 - frame.1) / 100.0);
        (
            (
                frame.0 * k,
                frame.1 * ky,
                (frame.2 - frame.0) * k,
                (frame.3 - frame.1) * ky,
            ),
            (mm.0 / 25.4 * 96.0, mm.1 / 25.4 * 96.0),
        )
    } else {
        let v = (
            bounds.0,
            bounds.1,
            bounds.2 - bounds.0 + 1.0,
            bounds.3 - bounds.1 + 1.0,
        );
        (v, (v.2, v.3))
    };
    Some(g.finish(view, natural))
}

/// System fonts for text in pictures, loaded once.
fn fontdb() -> std::sync::Arc<resvg::usvg::fontdb::Database> {
    static DB: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> =
        std::sync::OnceLock::new();
    DB.get_or_init(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_system_fonts();
        for f in BUNDLED {
            db.load_font_source(resvg::usvg::fontdb::Source::Binary(std::sync::Arc::new(*f)));
        }
        db.set_serif_family("Liberation Serif");
        db.set_sans_serif_family("Liberation Sans");
        std::sync::Arc::new(db)
    })
    .clone()
}

/// Renders SVG bytes to straight-alpha RGBA at `scale` times their natural size, at most
/// `max_side` pixels on the long side. Returns (width, height, pixels).
pub fn rasterize(svg: &[u8], scale: f32, max_side: u32) -> Option<(u32, u32, Vec<u8>)> {
    use resvg::{tiny_skia, usvg};
    let opt = usvg::Options {
        fontdb: fontdb(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_data(svg, &opt).ok()?;
    let size = tree.size();
    let long = size.width().max(size.height()).max(1.0);
    let k = (scale).min(max_side as f32 / long).max(0.01);
    let (w, h) = (
        ((size.width() * k).ceil() as u32).max(1),
        ((size.height() * k).ceil() as u32).max(1),
    );
    let mut pm = tiny_skia::Pixmap::new(w, h)?;
    // Coordinates of damaged files can make it panic.
    let scale = tiny_skia::Transform::from_scale(k, k);
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| resvg::render(&tree, scale, &mut pm.as_mut()))).ok()?;
    let mut px = pm.take();
    for c in px.chunks_exact_mut(4) {
        let a = c[3] as u32;
        if a > 0 && a < 255 {
            for v in &mut c[..3] {
                *v = ((*v as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Some((w, h, px))
}

/// A TIFF whose samples are indices into its colour map, which the decoder doesn't read.
struct IndexedTiff {
    /// As a gray one, each byte of the rows a sample.
    gray: Vec<u8>,
    width: u32,
    bits: usize,
    colors: Vec<[u8; 3]>,
}

fn indexed_tiff(data: &[u8]) -> Option<IndexedTiff> {
    let big = match data.get(..4)? {
        b"MM\0*" => true,
        b"II*\0" => false,
        _ => return None,
    };
    let int = |at: usize, n: usize| -> Option<usize> {
        let bytes = data.get(at..at.checked_add(n)?)?.iter();
        let add = |v: usize, b: &u8| v << 8 | *b as usize;
        Some(if big { bytes.fold(0, add) } else { bytes.rev().fold(0, add) })
    };
    let first = int(4, 4)?;
    let tag = |id: usize| (0..int(first, 2)?).map(|k| first + 2 + k * 12).find(|&at| int(at, 2) == Some(id));
    // A value is two bytes long or four.
    let size = |at: usize| int(at + 2, 2).map(|kind| if kind == 3 { 2 } else { 4 });
    let value = |at: usize| int(at + 8, size(at)?);
    let (wide, deep, kind, map) = (tag(256)?, tag(258)?, tag(262)?, tag(320)?);
    let (width, bits) = (value(wide)?, value(deep)?);
    if value(kind)? != 3 || !matches!(bits, 1 | 2 | 4 | 8) {
        return None;
    }
    let (n, at) = (1 << bits, int(map + 8, 4)?);
    let level = |k: usize| int(at + k * 2, 2).map(|v| (v >> 8) as u8);
    let colors = (0..n).map(|i| Some([level(i)?, level(n + i)?, level(2 * n + i)?])).collect::<Option<_>>()?;
    let mut gray = data.to_vec();
    for (at, v) in [(wide, (width * bits).div_ceil(8)), (deep, 8), (kind, 1)] {
        let (at, n) = (at + 8, size(at)?);
        gray[at..at + n].copy_from_slice(&if big { (v as u32).to_be_bytes()[4 - n..].to_vec() } else { (v as u32).to_le_bytes()[..n].to_vec() });
    }
    Some(IndexedTiff { gray, width: width as u32, bits, colors })
}

impl IndexedTiff {
    fn pixels(&self) -> Option<(u32, u32, Vec<u8>)> {
        let img = image::load_from_memory(&self.gray).ok()?.into_luma8();
        let row = |bytes: &[u8]| -> Vec<u8> {
            let index = |x: usize| {
                let at = x * self.bits;
                bytes[at / 8] as usize >> (8 - self.bits - at % 8) & ((1 << self.bits) - 1)
            };
            (0..self.width as usize).flat_map(|x| { let [r, g, b] = self.colors[index(x)]; [r, g, b, 255] }).collect()
        };
        let pixels = img.as_raw().chunks((img.width() as usize).max(1)).flat_map(row).collect();
        Some((self.width, img.height(), pixels))
    }
}

/// A raster picture's size in pixels, from its header.
pub fn raster_size(data: &[u8]) -> Option<(u32, u32)> {
    let size = |data: &[u8]| image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().ok()?.into_dimensions().ok();
    match indexed_tiff(data) {
        Some(t) => Some((t.width, size(&t.gray)?.1)),
        None => size(data),
    }
}

/// The size a picture has at its own resolution, in points; 96 dots per inch when it has none.
pub fn natural_size(data: &[u8]) -> Option<(f32, f32)> {
    let (w, h) = raster_size(data)?;
    let word = |at: usize| data.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as f32);
    let dpi = if data.starts_with(b"\x89PNG") {
        // `pHYs`: pixels per metre.
        data.windows(4).take(4096).position(|w| w == b"pHYs").and_then(|i| {
            let n = |at: usize| data.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f32 * 0.0254);
            (data.get(i + 12) == Some(&1)).then_some((n(i + 4)?, n(i + 8)?))
        })
    } else if data.get(6..11) == Some(b"JFIF\0") {
        match data.get(13) {
            Some(1) => word(14).zip(word(16)),
            Some(2) => word(14).zip(word(16)).map(|(x, y)| (x * 2.54, y * 2.54)),
            _ => None,
        }
    } else {
        None
    };
    let (dx, dy) = dpi.filter(|d| d.0 >= 1.0 && d.1 >= 1.0).unwrap_or((96.0, 96.0));
    Some((w as f32 * 72.0 / dx, h as f32 * 72.0 / dy))
}

/// Decodes a raster image the image crate reads here (BMP, PNG) to straight RGBA.
pub fn decode_raster(data: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if let Some(t) = indexed_tiff(data) {
        return t.pixels();
    }
    let img = image::load_from_memory(data).ok()?.into_rgba8();
    Some((img.width(), img.height(), img.into_raw()))
}

/// An image's pixels for formats the image decoders can't read (metafiles, SVG text): the
/// picture rasterized at `scale` times its natural size.
pub fn raster_fallback(data: &[u8], scale: f32, max_side: u32) -> Option<(u32, u32, Vec<u8>)> {
    if is_metafile(data) {
        let svg = to_svg(data)?;
        return rasterize(svg.as_bytes(), scale, max_side);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wmf_rectangle() {
        // Placeable header, META_HEADER, SetWindowOrg/Ext, CreateBrush, Select, Rectangle, EOF.
        let mut b = Vec::new();
        b.extend_from_slice(&0x9AC6_CDD7u32.to_le_bytes());
        b.extend_from_slice(&0u16.to_le_bytes());
        for v in [0i16, 0, 100, 50] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&1440u16.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&0u16.to_le_bytes());
        b.extend_from_slice(&[1, 0, 9, 0, 0, 3, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
        let rec = |b: &mut Vec<u8>, f: u16, params: &[i16]| {
            b.extend_from_slice(&((3 + params.len()) as u32).to_le_bytes());
            b.extend_from_slice(&f.to_le_bytes());
            for p in params {
                b.extend_from_slice(&p.to_le_bytes());
            }
        };
        rec(&mut b, 0x020B, &[0, 0]);
        rec(&mut b, 0x020C, &[50, 100]);
        rec(&mut b, 0x02FC, &[0, 0x00FF, 0, 0]);
        rec(&mut b, 0x012D, &[0]);
        rec(&mut b, 0x041B, &[40, 90, 10, 10]);
        rec(&mut b, 0x0000, &[]);
        let svg = to_svg(&b).expect("svg");
        assert!(svg.contains("viewBox=\"0.00 0.00 100.00 50.00\""), "{svg}");
        assert!(svg.contains("fill=\"#ff0000\""), "{svg}");
        assert!(svg.contains("M10.00 10.00 L90.00 10.00"), "{svg}");
    }
}

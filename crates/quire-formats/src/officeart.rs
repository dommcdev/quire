//! OfficeArt (Escher) records as legacy Word stores pictures: the BLIP store, shape property
//! tables, and the BLIP records holding the image bytes (MS-ODRAW).

use std::io::Read;
use std::sync::Arc;

use quire_model::{LinePen, PenEnd, ArrowEnd, ArrowSize, Geom, LineDash};

/// One OfficeArt record: version, instance, type and body.
#[derive(Clone, Copy)]
pub struct Rec<'a> {
    pub ver: u16,
    pub inst: u16,
    pub ty: u16,
    pub body: &'a [u8],
    /// Total size including the 8-byte header.
    pub size: usize,
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    if o + 2 <= b.len() { u16::from_le_bytes([b[o], b[o + 1]]) } else { 0 }
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    if o + 4 <= b.len() { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) } else { 0 }
}

/// The record starting at `b[0]`, if its header fits.
pub fn rec(b: &[u8]) -> Option<Rec<'_>> {
    if b.len() < 8 {
        return None;
    }
    let vi = u16_at(b, 0);
    let ty = u16_at(b, 2);
    let len = u32_at(b, 4) as usize;
    let end = 8usize.saturating_add(len).min(b.len());
    Some(Rec { ver: vi & 0xF, inst: vi >> 4, ty, body: &b[8..end], size: 8 + len })
}

/// The records laid end to end in `b`.
pub fn records(mut b: &[u8]) -> Vec<Rec<'_>> {
    let mut out = Vec::new();
    while let Some(r) = rec(b) {
        if !(0xF000..=0xFFFF).contains(&r.ty) {
            break;
        }
        out.push(r);
        if r.size > b.len() {
            break;
        }
        b = &b[r.size..];
    }
    out
}

/// Whether a record is a container (version 0xF) whose body holds more records.
pub fn is_container(r: &Rec) -> bool {
    r.ver == 0xF
}

/// Picture bytes in a format we can show or keep, with its file extension and MIME type.
#[derive(Clone, Debug)]
pub struct Blip {
    pub data: Vec<u8>,
    pub ext: &'static str,
    pub mime: &'static str,
}

/// Decodes a BLIP record (`OfficeArtBlip*`) into its image file bytes.
pub fn blip(r: &Rec) -> Option<Blip> {
    // Odd instances carry a second 16-byte UID.
    let uids = if r.inst & 1 == 1 { 32 } else { 16 };
    let b = r.body;
    match r.ty {
        // EMF, WMF, PICT: a 34-byte metafile header, then data, usually deflated.
        0xF01A..=0xF01C => {
            let h = b.get(uids..uids + 34)?;
            let cb_size = u32_at(h, 0) as usize;
            let cb_save = u32_at(h, 28) as usize;
            let compressed = h[32] == 0;
            let raw = b.get(uids + 34..(uids + 34 + cb_save).min(b.len()))?;
            let data = if compressed {
                let mut out = Vec::with_capacity(cb_size);
                flate2::read::ZlibDecoder::new(raw).read_to_end(&mut out).ok()?;
                out
            } else {
                raw.to_vec()
            };
            let (ext, mime) = match r.ty {
                0xF01A => ("emf", "image/x-emf"),
                0xF01B => ("wmf", "image/x-wmf"),
                _ => ("pict", "image/x-pict"),
            };
            // WMF BLIPs lack the placeable header; add one so other programs can open them.
            let data = if r.ty == 0xF01B && u32_at(&data, 0) != 0x9AC6_CDD7 { placeable_wmf(&data, h) } else { data };
            Some(Blip { data, ext, mime })
        }
        // JPEG, PNG, DIB, TIFF, CMYK JPEG: one tag byte, then the file.
        0xF01D | 0xF01E | 0xF01F | 0xF029 | 0xF02A => {
            let data = b.get(uids + 1..)?;
            let (ext, mime) = match r.ty {
                0xF01D | 0xF02A => ("jpeg", "image/jpeg"),
                0xF01E => ("png", "image/png"),
                0xF01F => ("bmp", "image/bmp"),
                _ => ("tiff", "image/tiff"),
            };
            let data = if r.ty == 0xF01F { dib_to_bmp(data)? } else { data.to_vec() };
            Some(Blip { data, ext, mime })
        }
        _ => None,
    }
}

/// A DIB (BITMAPINFOHEADER onward) as a .bmp file.
fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    let hs = u32_at(dib, 0) as usize;
    if hs < 12 || dib.len() < hs {
        return None;
    }
    let (bits, used, compression) = if hs == 12 { (u16_at(dib, 10) as u32, 0, 0) } else { (u16_at(dib, 14) as u32, u32_at(dib, 32), u32_at(dib, 16)) };
    let entry = if hs == 12 { 3 } else { 4 };
    let colors = if used > 0 { used } else if bits <= 8 { 1 << bits } else { 0 };
    let masks = if hs == 40 && (compression == 3 || compression == 6) { if compression == 6 { 16 } else { 12 } } else { 0 };
    let off = 14 + hs + colors as usize * entry + masks;
    let mut out = Vec::with_capacity(dib.len() + 14);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((dib.len() + 14) as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(off as u32).to_le_bytes());
    out.extend_from_slice(dib);
    Some(out)
}

/// Prepends an Aldus placeable header to a bare WMF, from the BLIP's bounds.
fn placeable_wmf(data: &[u8], h: &[u8]) -> Vec<u8> {
    placeable(data, [4, 8, 12, 16].map(|o| u32_at(h, o) as i16))
}

/// A bare WMF with a placeable header with these bounds (left, top, right and bottom, in twips).
pub fn placeable(data: &[u8], [l, t, r, b]: [i16; 4]) -> Vec<u8> {
    let mut hdr = Vec::with_capacity(22);
    hdr.extend_from_slice(&0x9AC6_CDD7u32.to_le_bytes());
    hdr.extend_from_slice(&0u16.to_le_bytes());
    for v in [l, t, r, b] {
        hdr.extend_from_slice(&v.to_le_bytes());
    }
    hdr.extend_from_slice(&1440u16.to_le_bytes());
    hdr.extend_from_slice(&0u32.to_le_bytes());
    let mut sum = 0u16;
    for k in 0..10 {
        sum ^= u16_at(&hdr, k * 2);
    }
    hdr.extend_from_slice(&sum.to_le_bytes());
    hdr.extend_from_slice(data);
    hdr
}

/// The BLIP inside an `OfficeArtFBSE` record body, if it's embedded there.
pub fn fbse_blip(r: &Rec) -> Option<Blip> {
    let cb_name = *r.body.get(33)? as usize;
    let at = 36 + cb_name;
    let inner = rec(r.body.get(at..)?)?;
    blip(&inner)
}

/// Where an FBSE's BLIP lives when it isn't embedded: (offset in the delay stream, size).
pub fn fbse_delay(r: &Rec) -> (usize, usize) {
    (u32_at(r.body, 28) as usize, u32_at(r.body, 20) as usize)
}

/// The first decodable BLIP found walking `b`'s records (into containers and FBSEs).
pub fn first_blip(b: &[u8]) -> Option<Blip> {
    for r in records(b) {
        if let Some(x) = blip(&r) {
            return Some(x);
        }
        if r.ty == 0xF007
            && let Some(x) = fbse_blip(&r)
        {
            return Some(x);
        }
        if is_container(&r)
            && let Some(x) = first_blip(r.body)
        {
            return Some(x);
        }
    }
    None
}

/// Shape properties from an `OfficeArtFOPT` body: (property id, value) of the fixed part.
pub fn fopt(r: &Rec) -> Vec<(u16, u32)> {
    let n = (r.inst as usize).min(r.body.len() / 6);
    (0..n).map(|i| (u16_at(r.body, i * 6) & 0x3FFF, u32_at(r.body, i * 6 + 2))).collect()
}

/// A shape found in a drawing: its id, the BLIP store index of its picture (1-based), and for
/// text boxes the story link and paint.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub spid: u32,
    /// Stacking order in the binary Word drawing, independent of anchor order.
    pub drawing_order: u32,
    /// FSPGR defines the coordinate system used by the members' ChildAnchor records.
    pub group_bounds: Option<[i32; 4]>,
    pub child_anchor: Option<[i32; 4]>,
    pub children: Vec<Shape>,
    pub pib: Option<u32>,
    pub adjust: quire_model::ImageAdjust,
    /// Crop fractions (left, top, right, bottom), 16.16 fixed point.
    pub crop: [i32; 4],
    /// Shape type (`FSP` instance: 1 rectangle, 202 text box, …).
    pub kind: u16,
    /// `lTxid`: the text box story link (index in the high word).
    pub txid: Option<u32>,
    /// Fill and line colours (`COLORREF`, `0x00BBGGRR`), `None` when off; line width in EMUs.
    pub fill: Option<u32>,
    pub line: Option<u32>,
    pub line_w: u32,
    /// Opacity of the fill (16.16 fixed point).
    pub fill_opacity: u32,
    pub dash: LineDash,
    /// `lineJoinStyle` (bevelled, mitred or round) and `lineEndCapStyle` (round, square or flat).
    pub join: Option<u32>,
    pub cap: Option<u32>,
    /// An offset shadow: its colour (`COLORREF`), opacity (16.16) and offset in EMUs, if it's on.
    pub shadow: Option<(u32, u32, i32, i32)>,
    pub head_end: ArrowEnd,
    pub tail_end: ArrowEnd,
    pub head_size: ArrowSize,
    pub tail_size: ArrowSize,
    /// Clockwise rotation in degrees, and mirroring after it (see [`Shape::turn`]).
    pub rot: f32,
    pub flip_h: bool,
    pub flip_v: bool,
    /// `fBackground` (`0x0400`) in `OfficeArtFSP`: the document page-background shape.
    pub background: bool,
    pub hidden: bool,
    pub layout_in_cell: Option<bool>,
    /// The shape's adjust handles, where they're not at their defaults.
    pub adj: [Option<i32>; 8],
    /// A freeform's outline: path width and height, and SVG path data.
    pub path: Option<(f32, f32, String)>,
    /// Text insets (left, top, right, bottom) in EMUs.
    pub insets: [u32; 4],
    /// `anchorText`: 0 top, 1 middle, 2 bottom (3-5 the same, centred).
    pub text_anchor: u32,
    /// Lines don't wrap at the box's sides (`WrapText`), and its height fits them (`fFitShapeToText`).
    pub no_wrap: bool,
    pub fit_to_text: bool,
    /// Word 2000+ placement over the `FSPA` box (tertiary options): `posh`/`posv` alignment
    /// (1 left/top, 2 centre, 3 right/bottom, 4 inside, 5 outside; 0 = absolute) and what it's
    /// relative to (`posrelh`: 0 margin, 1 page, 2 column, 3 character; `posrelv`: 0 margin,
    /// 1 page, 2 paragraph, 3 line).
    pub posh: Option<u32>,
    pub posrelh: Option<u32>,
    /// It stands in the line of text, whatever place its anchor gives it (`fPseudoInline`).
    pub inline: bool,
    pub posv: Option<u32>,
    pub posrelv: Option<u32>,
    /// A horizontal rule, if it's one.
    pub rule: Option<Rule>,
    pub art: WordArt,
    /// Distances text keeps (`dxWrapDistLeft`, `dyWrapDistTop`, `dxWrapDistRight`,
    /// `dyWrapDistBottom`) in EMUs, where set.
    pub wrap_dist: [Option<i32>; 4],
    /// The outline text wraps tightly around (`pWrapPolygonVertices`), in 21600ths of its box.
    pub wrap_polygon: Option<Vec<(i32, i32)>>,
}

impl Shape {
    /// The clockwise rotation in degrees of the shape as mirrored: the file mirrors what's turned
    /// (measured in Word).
    pub fn turn(&self) -> f32 {
        if self.flip_h != self.flip_v { (-self.rot).rem_euclid(360.0) } else { self.rot }
    }
}

/// The text of a WordArt shape (136-175) and how it's drawn.
#[derive(Clone, Debug, Default)]
pub struct WordArt {
    pub text: String,
    pub font: String,
    /// `gtextSize` and `gtextSpacing` (16.16 points, and times the letters' width).
    pub size: Option<u32>,
    pub spacing: Option<u32>,
    /// `gtextAlign`: 0 stretched, 1 centred, 2 left, 3 right, 4 letters and 5 words justified.
    pub align: Option<u32>,
    /// The geometry text booleans: a value in the low half counts where its high half's bit is set.
    pub flags: u32,
    /// The fill's type (7: a gradient by its angle; others don't matter), its other colour, angle
    /// (16.16 degrees) and focus (percent), and the picture filling it.
    pub fill_type: u32,
    pub fill_back: Option<u32>,
    pub fill_angle: i32,
    pub fill_focus: i32,
    pub fill_picture: bool,
    /// How a perspective shadow is stretched and slanted (x to x, y to x, x to y, y to y) and the
    /// point that stays put, from the middle in shares of the size (16.16 fixed).
    pub shadow: Option<([i32; 4], [i32; 2])>,
}

/// A horizontal rule's options.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// Its share of the column's width in thousandths (`pctHR`), 0 if it has a width of its own.
    pub share: u32,
    /// 0 left, 1 centred, 2 right (`alignHR`).
    pub align: u32,
    /// Its own height and width in twips (`dxHeightHR`, `dxWidthHR`).
    pub height: u32,
    pub width: u32,
    pub standard: bool,
    pub no_shade: bool,
}

impl Shape {
    /// The ends and corners of its outline. Rectangles and ovals have corners of their own
    /// (measured in Word for VML).
    pub fn pen(&self) -> LinePen {
        let cap = match self.cap {
            Some(0) => PenEnd::Round,
            Some(1) => PenEnd::Sharp,
            _ => PenEnd::Flat,
        };
        let join = match (self.kind, self.join) {
            (1 | 202, _) => PenEnd::Sharp,
            (3, _) => PenEnd::Round,
            (_, Some(0)) => PenEnd::Flat,
            (_, Some(1)) => PenEnd::Sharp,
            (_, Some(_)) => PenEnd::Round,
            // Round shapes, lines, freeforms and WordArt have round corners, as their VML types do.
            (0 | 2 | 19 | 20 | 32..=40 | 136..=175, _) => PenEnd::Round,
            _ => PenEnd::Sharp,
        };
        LinePen { cap, join, old: true }
    }
}

/// `MSOLINEDASHING`.
fn dash(v: u32) -> LineDash {
    match v {
        1 => LineDash::SysDash,
        2 => LineDash::SysDot,
        3 => LineDash::SysDashDot,
        4 => LineDash::SysDashDotDot,
        5 => LineDash::Dot,
        6 => LineDash::Dash,
        7 => LineDash::LongDash,
        8 => LineDash::DashDot,
        9 => LineDash::LongDashDot,
        10 => LineDash::LongDashDotDot,
        _ => LineDash::Solid,
    }
}

/// `MSOLINEEND`.
fn arrow(v: u32) -> ArrowEnd {
    match v {
        1 => ArrowEnd::Triangle,
        2 => ArrowEnd::Stealth,
        3 => ArrowEnd::Diamond,
        4 => ArrowEnd::Oval,
        5 => ArrowEnd::Open,
        _ => ArrowEnd::None,
    }
}

/// The data of the arrays and strings (complex properties) among a table's: (property id, bytes).
fn complex<'a>(r: &Rec<'a>) -> Vec<(u16, &'a [u8])> {
    let props = fopt(r);
    // They follow the fixed part, in the order of their properties; their value is their size.
    let mut at = props.len() * 6;
    let mut out = Vec::new();
    for (i, &(id, v)) in props.iter().enumerate() {
        if u16_at(r.body, i * 6) & 0x8000 != 0 {
            out.push((id, r.body.get(at..at.saturating_add(v as usize)).unwrap_or(&[])));
            at = at.saturating_add(v as usize);
        }
    }
    out
}

/// The points of an `IMsoArray`: count, allocated count, element size (0xFFF0: two 16-bit numbers).
fn points(b: &[u8]) -> Vec<(i32, i32)> {
    let point = |i: usize| {
        if u16_at(b, 4) == 8 {
            (u32_at(b, 6 + i * 8) as i32, u32_at(b, 10 + i * 8) as i32)
        } else {
            (u16_at(b, 6 + i * 4) as i16 as i32, u16_at(b, 8 + i * 4) as i16 as i32)
        }
    };
    (0..u16_at(b, 0) as usize).map(point).collect()
}

/// A freeform's outline from its `pVertices` and `pSegmentInfo` arrays, within its
/// `geoLeft`/`geoTop`/`geoRight`/`geoBottom` box.
fn freeform(r: &Rec) -> Option<(f32, f32, String)> {
    let props = fopt(r);
    let arrays = complex(r);
    let array = |id: u16| arrays.iter().rfind(|a| a.0 == id).map(|a| a.1);
    let (verts, segs) = (array(0x0145)?, array(0x0146)?);
    let geo = |id: u16, dflt: i32| props.iter().find(|p| p.0 == id).map_or(dflt, |p| p.1 as i32) as f32;
    let (l, t) = (geo(0x0140, 0), geo(0x0141, 0));
    let (w, h) = (geo(0x0142, 21600) - l, geo(0x0143, 21600) - t);
    let mut pts = points(verts).into_iter().map(|(x, y)| (x as f32 - l, y as f32 - t));
    let mut d = String::new();
    for i in 0..u16_at(segs, 0) as usize {
        let s = u16_at(segs, 6 + i * 2);
        let n = s & 0x1FFF;
        match s >> 13 {
            0 => {
                for _ in 0..n.max(1) {
                    let (x, y) = pts.next()?;
                    d.push_str(&format!("L{x} {y} "));
                }
            }
            1 => {
                for _ in 0..n.max(1) {
                    let (a, b, c) = (pts.next()?, pts.next()?, pts.next()?);
                    d.push_str(&format!("C{} {} {} {} {} {} ", a.0, a.1, b.0, b.1, c.0, c.1));
                }
            }
            2 => {
                let (x, y) = pts.next()?;
                d.push_str(&format!("M{x} {y} "));
            }
            3 => d.push_str("Z "),
            _ => {}
        }
    }
    (!d.is_empty() && w > 0.0 && h > 0.0).then_some((w, h, d))
}

/// The DrawingML preset for a shape type (`MSOSPT`, VML's `o:spt`); a rectangle if there's none.
pub fn preset_name(kind: u16) -> &'static str {
    match kind {
        2 => "roundRect",
        3 => "ellipse",
        4 => "diamond",
        5 => "triangle",
        6 => "rtTriangle",
        7 => "parallelogram",
        8 => "trapezoid",
        9 => "hexagon",
        10 => "octagon",
        11 => "plus",
        12 => "star5",
        13 => "rightArrow",
        15 => "homePlate",
        16 => "cube",
        20 | 32 => "line",
        21 => "plaque",
        22 => "can",
        23 => "donut",
        33 => "bentConnector2",
        34 => "bentConnector3",
        35 => "bentConnector4",
        36 => "bentConnector5",
        37 => "curvedConnector2",
        38 => "curvedConnector3",
        39 => "curvedConnector4",
        40 => "curvedConnector5",
        41 => "callout1",
        42 => "callout2",
        43 => "callout3",
        44 => "accentCallout1",
        45 => "accentCallout2",
        46 => "accentCallout3",
        47 => "borderCallout1",
        48 => "borderCallout2",
        49 => "borderCallout3",
        50 => "accentBorderCallout1",
        51 => "accentBorderCallout2",
        52 => "accentBorderCallout3",
        55 => "chevron",
        56 => "pentagon",
        61 => "wedgeRectCallout",
        62 => "wedgeRoundRectCallout",
        63 => "wedgeEllipseCallout",
        66 => "leftArrow",
        67 => "downArrow",
        68 => "upArrow",
        69 => "leftRightArrow",
        70 => "upDownArrow",
        74 => "heart",
        84 => "bevel",
        85 => "leftBracket",
        86 => "rightBracket",
        87 => "leftBrace",
        88 => "rightBrace",
        96 => "smileyFace",
        109 => "flowChartProcess",
        110 => "flowChartDecision",
        111 => "flowChartInputOutput",
        112 => "flowChartPredefinedProcess",
        114 => "flowChartDocument",
        116 => "flowChartTerminator",
        120 => "flowChartConnector",
        176 => "flowChartAlternateProcess",
        183 => "sun",
        184 => "moon",
        185 => "bracketPair",
        186 => "bracePair",
        187 => "star4",
        _ => "rect",
    }
}

/// A shape's geometry in a `w` by `h` box. Its adjust handles are in 21600ths of the box;
/// DrawingML's are in 100000ths, in another order or measured from elsewhere for some shapes.
pub fn geom(s: &Shape, w: f32, h: f32) -> Geom {
    if let (0, Some((pw, ph, d))) = (s.kind, &s.path) {
        return Geom::Paths(vec![(*pw, *ph, d.as_str().into(), true, true)]);
    }
    let adj = |i: usize, dflt: i32| s.adj[i].unwrap_or(dflt) as f32 / 21600.0;
    let short = w.min(h).max(1.0);
    let vals: Vec<f32> = match s.kind {
        2 => vec![adj(0, 3600)],
        5 => vec![adj(0, 10800)],
        9 => vec![adj(0, 5400) * w / short],
        // Arrows: where the head starts along the arrow, and the shaft's edge across it.
        13 => vec![1.0 - 2.0 * adj(1, 5400), (1.0 - adj(0, 16200)) * w / short],
        66 => vec![1.0 - 2.0 * adj(1, 5400), adj(0, 5400) * w / short],
        67 => vec![1.0 - 2.0 * adj(1, 5400), (1.0 - adj(0, 16200)) * h / short],
        68 => vec![1.0 - 2.0 * adj(1, 5400), adj(0, 5400) * h / short],
        // Line callouts: the line's points as (x, y) from the far end; DrawingML has (y, x) from
        // the near end.
        41..=52 => {
            let dflt: &[i32] = match (s.kind - 41) % 3 {
                0 => &[-8280, 24300, -1800, 4050],
                1 => &[-10080, 24300, -3600, 4050, -1800, 4050],
                _ => &[23400, 24400, 25200, 21600, 25200, 4050, 23400, 4050],
            };
            dflt.iter().enumerate().rev().map(|(i, &d)| adj(i, d)).collect()
        }
        // Speech bubbles: the tip, from the middle.
        61..=63 => vec![adj(0, 1350) - 0.5, adj(1, 25920) - 0.5],
        _ => Vec::new(),
    };
    let one = vals.len() == 1;
    let name = |i: usize| -> Arc<str> { if one { "adj".into() } else { format!("adj{}", i + 1).into() } };
    Geom::Preset(preset_name(s.kind).into(), vals.iter().enumerate().map(|(i, v)| (name(i), (v * 100_000.0).round() as i64)).collect())
}

/// Leaf shapes in paint order. Compose nested child anchors in the parent's FSPA
/// before rounding to twips. A rotated or mirrored group needs a different transform.
pub fn group_members<'a>(group: &'a Shape, outer: [f64; 4], out: &mut Vec<(&'a Shape, [f64; 4])>) {
    let Some(bounds) = group.group_bounds else { return };
    if group.hidden || group.rot != 0.0 || group.flip_h || group.flip_v {
        return;
    }
    for child in &group.children {
        let Some(anchor) = child.child_anchor else { continue };
        let rect = std::array::from_fn(|i| {
            let a = i % 2;
            let fraction = (anchor[i] as f64 - bounds[a] as f64) / (bounds[a + 2] as f64 - bounds[a] as f64);
            outer[a] + fraction * (outer[a + 2] - outer[a])
        });
        if child.children.is_empty() {
            out.push((child, rect));
        } else {
            group_members(child, rect, out);
        }
    }
}

/// All shapes in a drawing container. The patriarch's members have their own FSPAs;
/// only a real group with a coordinate system owns its child shapes.
pub fn shapes(b: &[u8], out: &mut Vec<Shape>) {
    for r in records(b) {
        match r.ty {
            0xF004 => {
                let mut s = Shape { line_w: 9525, fill_opacity: 0x10000, insets: [91440, 45720, 91440, 45720], ..Default::default() };
                let (mut fill, mut line) = (0x00FF_FFFFu32, 0u32);
                let (mut filled, mut lined) = (true, true);
                let (mut rule, mut is_rule) = (Rule { share: 1000, align: 0, height: 0, width: 0, standard: false, no_shade: false }, false);
                let (mut shadow, mut shadowed, mut shadow_kind) = ((0x0080_8080, 0x10000, 25400, 25400), false, 0);
                let (mut cast, mut cast_from) = ([0x10000, 0, 0, 0x10000], [0; 2]);
                for c in records(r.body) {
                    match c.ty {
                        0xF009 | 0xF00F if c.body.len() >= 16 => {
                            let rect = [0, 4, 8, 12].map(|i| u32_at(c.body, i) as i32);
                            if c.ty == 0xF009 {
                                s.group_bounds = Some(rect);
                            } else {
                                s.child_anchor = Some(rect);
                            }
                        }
                        0xF00A => {
                            s.spid = u32_at(c.body, 0);
                            s.kind = c.inst;
                            // Picture frames have no line unless they say so.
                            lined = s.kind != 75;
                            let flags = u32_at(c.body, 4);
                            if flags & 4 != 0 { // fPatriarch: the drawing root
                                s.group_bounds = None;
                            }
                            s.flip_h = flags & 0x40 != 0;
                            s.flip_v = flags & 0x80 != 0;
                            s.background = flags & 0x0400 != 0;
                        }
                        0xF00B | 0xF121 | 0xF122 => {
                            if c.ty == 0xF00B {
                                s.path = freeform(&c);
                            }
                            for (id, data) in complex(&c) {
                                let text = || {
                                    let units: Vec<u16> = data.as_chunks().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect();
                                    String::from_utf16_lossy(&units)
                                };
                                match id {
                                    0x00C0 => s.art.text = text(),
                                    0x00C5 => s.art.font = text(),
                                    // (A shape without a height or width has none to speak of.)
                                    0x0383 => {
                                        let pts = points(data);
                                        s.wrap_polygon = pts.iter().all(|p| p.0.unsigned_abs().max(p.1.unsigned_abs()) < 1 << 24).then_some(pts);
                                    }
                                    _ => {}
                                }
                            }
                            for (id, v) in fopt(&c) {
                                match id {
                                    0x0004 => s.rot = (v as i32 as f32 / 65536.0).rem_euclid(360.0),
                                    0x0147..=0x014E => s.adj[(id - 0x0147) as usize] = Some(v as i32),
                                    0x0085 => s.no_wrap = v == 2,
                                    0x0087 => s.text_anchor = v,
                                    0x00BF if v & 0x0002_0000 != 0 => s.fit_to_text = v & 0x02 != 0,
                                    0x00C2 => s.art.align = Some(v),
                                    0x00C3 => s.art.size = Some(v),
                                    0x00C4 => s.art.spacing = Some(v),
                                    0x00FF => s.art.flags = v,
                                    0x0180 => s.art.fill_type = v,
                                    0x0183 => s.art.fill_back = Some(v),
                                    0x0186 => s.art.fill_picture = v != 0,
                                    0x018B => s.art.fill_angle = v as i32,
                                    0x018C => s.art.fill_focus = v as i32,
                                    0x0182 => s.fill_opacity = v,
                                    0x01CE => s.dash = dash(v),
                                    0x01D6 => s.join = Some(v),
                                    0x01D7 => s.cap = Some(v),
                                    0x01D0 => s.head_end = arrow(v),
                                    0x01D1 => s.tail_end = arrow(v),
                                    0x01D2 => s.head_size.width = v.min(2) as u8,
                                    0x01D3 => s.head_size.len = v.min(2) as u8,
                                    0x01D4 => s.tail_size.width = v.min(2) as u8,
                                    0x01D5 => s.tail_size.len = v.min(2) as u8,
                                    0x03BF => {
                                        if v & 0x0002_0000 != 0 {
                                            s.hidden = v & 0x02 != 0;
                                        }
                                        is_rule = v & 0x0800_0800 == 0x0800_0800;
                                        rule.no_shade = v & 0x1000_1000 == 0x1000_1000;
                                        rule.standard = v & 0x2000_2000 == 0x2000_2000;
                                        if v & 0x8000_0000 != 0 {
                                            s.layout_in_cell = Some(v & 0x8000 != 0);
                                        }
                                    }
                                    0x053F if v & 0x0001_0000 != 0 => s.inline = v & 1 != 0,
                                    0x0393 => rule.share = v,
                                    0x0394 => rule.align = v,
                                    0x0395 => rule.height = v,
                                    0x0396 => rule.width = v,
                                    0x0104 => s.pib = Some(v),
                                    // OfficeArt pictureContrast is a 16.16 gain, neutral at 1.
                                    // ImageAdjust expresses gains above 1 as 1/(1-contrast).
                                    0x0108 => {
                                        let gain = v as f32 / 65536.0;
                                        s.adjust.contrast = if gain > 1.0 { 1.0 - 1.0 / gain } else { gain - 1.0 };
                                    }
                                    // pictureBrightness is a signed offset from mid-grey, ±0.5.
                                    0x0109 => s.adjust.bright = (v as i32 as f32 / 32768.0).clamp(-1.0, 1.0),
                                    // Recoloured in greys: fPictureGray, where its "use" bit is set.
                                    0x013F if v & 0x0004_0000 != 0 => s.adjust.gray = v & 0x04 != 0,
                                    0x0100 => s.crop[1] = v as i32,
                                    0x0101 => s.crop[3] = v as i32,
                                    0x0102 => s.crop[0] = v as i32,
                                    0x0103 => s.crop[2] = v as i32,
                                    0x0080 => s.txid = Some(v),
                                    0x0081..=0x0084 => s.insets[(id - 0x0081) as usize] = v,
                                    0x0181 => fill = v,
                                    0x01C0 => line = v,
                                    0x01CB => s.line_w = v,
                                    0x0200 => shadow_kind = v,
                                    0x0201 => shadow.0 = v,
                                    0x0204 => shadow.1 = v,
                                    0x0205 => shadow.2 = v as i32,
                                    0x0206 => shadow.3 = v as i32,
                                    0x0209..=0x020C => cast[(id - 0x0209) as usize] = v as i32,
                                    0x0210 | 0x0211 => cast_from[(id - 0x0210) as usize] = v as i32,
                                    0x023F if v & 0x0002_0000 != 0 => shadowed = v & 0x02 != 0,
                                    0x0384..=0x0387 => s.wrap_dist[(id - 0x0384) as usize] = Some(v as i32),
                                    0x038F => s.posh = Some(v),
                                    0x0390 => s.posrelh = Some(v),
                                    0x0391 => s.posv = Some(v),
                                    0x0392 => s.posrelv = Some(v),
                                    // fillStyle / lineStyle booleans: a value counts where its "use" bit is set.
                                    0x01BF if v & 0x0010_0000 != 0 => filled = v & 0x10 != 0,
                                    0x01FF if v & 0x0008_0000 != 0 => lined = v & 0x08 != 0,
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                }
                s.fill = filled.then_some(fill);
                s.line = lined.then_some(line);
                s.art.shadow = (shadow_kind == 2 && !s.art.text.is_empty()).then_some((cast, cast_from));
                s.shadow = (shadowed && (shadow_kind == 0 || s.art.shadow.is_some())).then_some(shadow);
                s.rule = is_rule.then_some(rule);
                out.push(s);
            }
            0xF002 => shapes(r.body, out),
            0xF003 => {
                let start = out.len();
                shapes(r.body, out);
                if let Some([l, t, r, b]) = out.get(start).and_then(|s| s.group_bounds)
                    && r > l && b > t
                {
                    let children = out.split_off(start + 1);
                    out[start].children = children;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record: version, instance, type, body.
    fn record(ver: u16, inst: u16, ty: u16, body: &[u8]) -> Vec<u8> {
        let mut b = (inst << 4 | ver).to_le_bytes().to_vec();
        b.extend(ty.to_le_bytes());
        b.extend((body.len() as u32).to_le_bytes());
        b.extend(body);
        b
    }

    fn shape(kind: u16, flags: u32, props: &[(u16, u32)], arrays: &[u8]) -> Shape {
        let mut fsp = 1026u32.to_le_bytes().to_vec();
        fsp.extend(flags.to_le_bytes());
        let mut opt: Vec<u8> = props.iter().flat_map(|(id, v)| [&id.to_le_bytes()[..], &v.to_le_bytes()].concat()).collect();
        opt.extend(arrays);
        let body = [record(2, kind, 0xF00A, &fsp), record(3, props.len() as u16, 0xF00B, &opt)].concat();
        let mut out = Vec::new();
        shapes(&record(0xF, 0, 0xF004, &body), &mut out);
        out.remove(0)
    }

    fn preset(g: Geom) -> (String, Vec<i64>) {
        let Geom::Preset(n, adj) = g else { panic!("a preset") };
        (n.to_string(), adj.iter().map(|a| a.1).collect())
    }

    #[test]
    fn shapes_keep_geometry_rotation_flips_and_dashes() {
        let s = shape(6, 0xA40, &[(0x0004, 240 << 16), (0x01CE, 10), (0x01D1, 1)], &[]);
        assert_eq!((s.rot, s.flip_h, s.flip_v), (240.0, true, false));
        assert_eq!((s.dash, s.tail_end), (LineDash::LongDashDotDot, ArrowEnd::Triangle));
        assert_eq!(preset(geom(&s, 170.0, 85.0)), ("rtTriangle".into(), vec![]));
    }

    #[test]
    fn callout_lines_and_arrow_heads_convert_their_handles() {
        // Word draws a 204 by 36.75pt callout's line from 6pt left of its box to 75.75pt left.
        let s = shape(47, 0xA00, &[(0x0147, -8021i32 as u32), (0x0148, 17633), (0x0149, -635i32 as u32), (0x014A, 5290)], &[]);
        assert_eq!(preset(geom(&s, 204.0, 36.75)), ("borderCallout1".into(), vec![24491, -2940, 81634, -37134]));
        // The head takes a quarter of the arrow's length, whatever its height.
        assert_eq!(preset(geom(&shape(13, 0xA00, &[], &[]), 100.0, 20.0)), ("rightArrow".into(), vec![50000, 125000]));
    }

    #[test]
    fn freeform_outlines_become_paths() {
        let array = |size: u16, vals: &[u16]| -> Vec<u8> {
            let n = if size == 0xFFF0 { vals.len() / 2 } else { vals.len() } as u16;
            [n, n, size].iter().chain(vals).flat_map(|v| v.to_le_bytes()).collect()
        };
        let verts = array(0xFFF0, &[10, 0, 110, 0, 110, 50]);
        let segs = array(2, &[0x4000, 0x0002, 0x6001, 0x8000]);
        let props = [(0x0140, 10), (0x0142, 110), (0x0143, 50), (0xC145, verts.len() as u32), (0xC146, segs.len() as u32)];
        let s = shape(0, 0xA00, &props, &[verts, segs].concat());
        assert_eq!(s.path, Some((100.0, 50.0, "M0 0 L100 0 L100 50 Z ".into())));
    }
}

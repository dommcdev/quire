//! OfficeArt (Escher) records as legacy Word stores pictures: the BLIP store, shape property
//! tables, and the BLIP records holding the image bytes (MS-ODRAW).

use std::io::Read;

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
    let l = u32_at(h, 4) as i16;
    let t = u32_at(h, 8) as i16;
    let r = u32_at(h, 12) as i16;
    let b = u32_at(h, 16) as i16;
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
#[derive(Clone, Copy, Debug, Default)]
pub struct Shape {
    pub spid: u32,
    pub pib: Option<u32>,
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
    /// Text insets (left, top, right, bottom) in EMUs.
    pub insets: [u32; 4],
    /// Word 2000+ placement over the `FSPA` box (tertiary options): `posh`/`posv` alignment
    /// (1 left/top, 2 centre, 3 right/bottom, 4 inside, 5 outside; 0 = absolute) and what it's
    /// relative to (`posrelh`: 0 margin, 1 page, 2 column, 3 character; `posrelv`: 0 margin,
    /// 1 page, 2 paragraph, 3 line).
    pub posh: Option<u32>,
    pub posrelh: Option<u32>,
    pub posv: Option<u32>,
    pub posrelv: Option<u32>,
}

/// All shapes in a drawing container (recursing into groups).
pub fn shapes(b: &[u8], out: &mut Vec<Shape>) {
    for r in records(b) {
        match r.ty {
            0xF004 => {
                let mut s = Shape { line_w: 9525, insets: [91440, 45720, 91440, 45720], ..Default::default() };
                let (mut fill, mut line) = (0x00FF_FFFFu32, 0u32);
                let (mut filled, mut lined) = (true, true);
                for c in records(r.body) {
                    match c.ty {
                        0xF00A => {
                            s.spid = u32_at(c.body, 0);
                            s.kind = c.inst;
                        }
                        0xF00B | 0xF121 | 0xF122 => {
                            for (id, v) in fopt(&c) {
                                match id {
                                    0x0104 => s.pib = Some(v),
                                    0x0100 => s.crop[1] = v as i32,
                                    0x0101 => s.crop[3] = v as i32,
                                    0x0102 => s.crop[0] = v as i32,
                                    0x0103 => s.crop[2] = v as i32,
                                    0x0080 => s.txid = Some(v),
                                    0x0081..=0x0084 => s.insets[(id - 0x0081) as usize] = v,
                                    0x0181 => fill = v,
                                    0x01C0 => line = v,
                                    0x01CB => s.line_w = v,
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
                out.push(s);
            }
            0xF002 | 0xF003 => shapes(r.body, out),
            _ => {}
        }
    }
}

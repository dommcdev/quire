//! Raster encodings used only by PDF export.

use std::io::Cursor;

use krilla::image::{ImageColorspace, WordLossless};
use libjpeg_turbo_rs::{compress, probe, ColorSpace, Decoder, PixelFormat, Subsampling};
use png::{BitDepth, ColorType, Transformations};

/// Word expands palette PNGs and GIFs to `/DeviceRGB` when `width * height <= 265`
/// and keeps `/Indexed /DeviceRGB` from `266` pixels upward (`r3_p6a`..`r3_p6k`).
const TINY_INDEXED_MAX_PIXELS: u64 = 265;

/// Word switches from 2-tap point bilinear (`<= 419`) to separable Fant area
/// averaging (`>= 420`) on the source picture's largest dimension
/// (`r2x_thr418..421` probes).
pub(super) const LARGE_REGIME_MIN: u32 = 420;

include!("cmyk_lut.rs");

/// Word's CMYK-to-RGB conversion of one pixel: quadrilinear interpolation
/// over the measured table in `cmyk_lut.rs`.
fn cmyk_to_rgb(cmyk: [u8; 4]) -> [u8; 3] {
    let axis = |v: u8| -> (usize, f32) {
        let v = f32::from(v);
        let p = if v <= 64.0 {
            v / 64.0
        } else if v <= 128.0 {
            1.0 + (v - 64.0) / 64.0
        } else if v <= 192.0 {
            2.0 + (v - 128.0) / 64.0
        } else {
            3.0 + (v - 192.0) / 63.0
        };
        let lo = (p as usize).min(3);
        (lo, p - lo as f32)
    };
    let axes = cmyk.map(axis);
    let mut out = [0f32; 3];
    for corner in 0..16usize {
        let mut weight = 1.0f32;
        let mut index = 0usize;
        for (ch, &(lo, frac)) in axes.iter().enumerate() {
            let high = (corner >> ch) & 1 == 1;
            weight *= if high { frac } else { 1.0 - frac };
            index = index * 5 + lo + usize::from(high);
        }
        for c in 0..3 {
            out[c] += weight * f32::from(CMYK_RGB[index][c]);
        }
    }
    out.map(|v| v.round().clamp(0.0, 255.0) as u8)
}

/// Decode a CMYK/YCCK JPEG to RGB with Word's conversion, or `None` if it
/// is not one. Word converts CMYK pictures to `/DeviceRGB` and shrinks
/// them by the plain rule, where Quire used to pass them through.
fn jpeg_cmyk_rgb(source: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let decoder = Decoder::new(source).ok()?;
    if !matches!(decoder.jpeg_color_space(), ColorSpace::Cmyk | ColorSpace::Ycck) {
        return None;
    }
    let image = decoder.with_output_format(PixelFormat::Cmyk).decode_image().ok()?;
    if image.precision != 8 || !image.warnings.is_empty() {
        return None;
    }
    let mut rgb = Vec::with_capacity(image.width * image.height * 3);
    for px in image.data.chunks_exact(4) {
        // The decoder returns Adobe's inverted samples (255 is no ink).
        rgb.extend_from_slice(&cmyk_to_rgb([255 - px[0], 255 - px[1], 255 - px[2], 255 - px[3]]));
    }
    Some((rgb, image.width as u32, image.height as u32))
}

/// Source pixel slice kept for an `a:srcRect` crop (`r3_p7_*` Word probes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct CropRect {
    pub x0: u32,
    pub y0: u32,
    pub w: u32,
    pub h: u32,
}

impl CropRect {
    pub(super) fn size(self) -> (u32, u32) {
        (self.w, self.h)
    }

    pub(super) fn is_full(self, src: (u32, u32)) -> bool {
        self.x0 == 0 && self.y0 == 0 && self.w == src.0 && self.h == src.1
    }

    pub(super) fn hash_tag(self) -> u64 {
        (u64::from(self.x0) << 48)
            | (u64::from(self.y0) << 32)
            | (u64::from(self.w) << 16)
            | u64::from(self.h)
    }
}

/// Word's P7 crop rounding on one axis (`a`, `b` are start/end crop fractions):
/// `start = round_half_up(max(a, 0) * N)` and
/// `visible = round_half_up(N * (1 - max(a, 0) - max(b, 0)))`.
/// Recovers exact DrawingML `1/100_000` integers so half-pixel ties match Word
/// (`lo/ooxmlexport__tdf107020.docx`, `web/23d7a0d6ece9.docx`).
fn crop_axis(n: u32, a: f32, b: f32) -> Option<(u32, u32)> {
    if n == 0 {
        return None;
    }
    let la = f64::from(a).max(0.0);
    let rb = f64::from(b).max(0.0);
    let to_unit = |v: f64| -> Option<u64> {
        let scaled = v * 100_000.0;
        let rounded = scaled.round();
        ((scaled - rounded).abs() < 1e-3 && rounded >= 0.0).then_some(rounded as u64)
    };
    let (start, vis) = if let (Some(lu), Some(ru)) = (to_unit(la), to_unit(rb)) {
        let kept_u = 100_000u64.checked_sub(lu.saturating_add(ru))?;
        let start = ((lu * u64::from(n) + 50_000) / 100_000) as u32;
        let vis = ((kept_u * u64::from(n) + 50_000) / 100_000) as u32;
        (start, vis)
    } else {
        let span = 1.0 - la - rb;
        if span <= 0.0 {
            return None;
        }
        let start = (la * f64::from(n) + 0.5).floor() as u32;
        let vis = (span * f64::from(n) + 0.5).floor() as u32;
        (start, vis)
    };
    let vis = vis.min(n);
    if vis == 0 {
        return None;
    }
    let start = start.min(n - vis);
    Some((start, vis))
}

/// Source pixel rectangle kept by Word for `crop = [l, t, r, b]`.
pub(super) fn crop_rect(src: (u32, u32), crop: [f32; 4]) -> Option<CropRect> {
    let (x0, w) = crop_axis(src.0, crop[0], crop[2])?;
    let (y0, h) = crop_axis(src.1, crop[1], crop[3])?;
    Some(CropRect { x0, y0, w, h })
}

/// Slice a tightly packed byte-per-pixel buffer with `bpp` bytes per pixel.
fn slice_bytes(src: &[u8], src_w: usize, rect: CropRect, bpp: usize) -> Vec<u8> {
    let cw = rect.w as usize;
    let ch = rect.h as usize;
    let x0 = rect.x0 as usize;
    let y0 = rect.y0 as usize;
    let mut out = Vec::with_capacity(cw * ch * bpp);
    for y in y0..y0 + ch {
        let start = (y * src_w + x0) * bpp;
        out.extend_from_slice(&src[start..start + cw * bpp]);
    }
    out
}

/// Slice an MSB-first packed 1-bit or 4-bit scanline buffer (PNG/PDF row padding).
fn slice_packed_bits(src: &[u8], src_w: usize, rect: CropRect, bpc: u8) -> Vec<u8> {
    if bpc == 8 {
        return slice_bytes(src, src_w, rect, 1);
    }
    let cw = rect.w as usize;
    let ch = rect.h as usize;
    let x0 = rect.x0 as usize;
    let y0 = rect.y0 as usize;
    let bpc_usize = usize::from(bpc);
    let src_stride = (src_w * bpc_usize).div_ceil(8);
    let dst_stride = (cw * bpc_usize).div_ceil(8);
    let per_byte = 8 / bpc_usize;
    let mask = (1u8 << bpc) - 1;
    let mut out = vec![0u8; ch * dst_stride];
    for dy in 0..ch {
        let srow = &src[(y0 + dy) * src_stride..(y0 + dy + 1) * src_stride];
        let drow = &mut out[dy * dst_stride..(dy + 1) * dst_stride];
        for dx in 0..cw {
            let sx = x0 + dx;
            let sshift = 8 - bpc_usize * ((sx % per_byte) + 1);
            let val = (srow[sx / per_byte] >> sshift) & mask;
            let dshift = 8 - bpc_usize * ((dx % per_byte) + 1);
            drow[dx / per_byte] |= val << dshift;
        }
    }
    out
}

/// Word's P7 crop+downsampling target dimension on one axis.
/// Uses integer `vis` for inward crops (`a >= 0, b >= 0`) and continuous
/// `V = src * (1 - a - b)` whenever either side is outward (`a < 0 || b < 0`).
fn crop_target_axis(src: u32, vis: u32, a: f32, b: f32, twips: u32) -> u32 {
    if src == 0 || vis == 0 || twips == 0 {
        return vis;
    }
    let af = f64::from(a);
    let bf = f64::from(b);
    let v_frac = 1.0 - af - bf;
    if v_frac <= 0.0 {
        return vis;
    }
    let c_frac = 1.0 - af.max(0.0) - bf.max(0.0);
    let s_px = if af < 0.0 || bf < 0.0 {
        f64::from(src) * v_frac
    } else {
        f64::from(vis)
    };
    if 1440.0 * s_px < 275.0 * f64::from(twips) {
        return vis;
    }
    let target = if af < 0.0 || bf < 0.0 {
        ((5.0 * f64::from(twips) * (c_frac / v_frac) - 1.0) / 36.0)
            .floor()
            .max(1.0) as u32
    } else {
        ((u64::from(twips) * 5).saturating_sub(1) / 36).max(1) as u32
    };
    target.min(vis)
}

/// Target `(w, h)` for a cropped raster drawn in a `(w_pt, h_pt)` frame.
pub(super) fn crop_target_size(
    src: (u32, u32),
    rect: CropRect,
    crop: [f32; 4],
    w_pt: f32,
    h_pt: f32,
) -> (u32, u32) {
    let tw_x = (f64::from(w_pt) * 20.0).round().max(1.0) as u32;
    let tw_y = (f64::from(h_pt) * 20.0).round().max(1.0) as u32;
    (
        crop_target_axis(src.0, rect.w, crop[0], crop[2], tw_x),
        crop_target_axis(src.1, rect.h, crop[1], crop[3], tw_y),
    )
}

/// Two-pass crop+downsampling plan measured in Word (`cds_*`, `fdo78659`, `57e757ddb608`):
/// 1. Pass 1 Fant box-resamples the full source `(src_w, src_h)` to
///    `full = (round(src_w * dst_w / vis_w), round(src_h * dst_h / vis_h))`.
/// 2. Pass 2 extracts `[dx, dx + span_x] x [dy, dy + span_y]` into `(dst_w, dst_h)`
///    with `dx = x0 * dst_w / vis_w` (clamped at `full - dx`), using an exact slice
///    when integer-aligned and 2D 1/2048-grid bilinear interpolation otherwise.
fn fant_crop_resize<const C: usize>(
    src: &[u8],
    src_dim: (u32, u32),
    rect: CropRect,
    dst: (u32, u32),
) -> Vec<u8> {
    if rect.w.max(rect.h) < LARGE_REGIME_MIN {
        // Small cropped pictures use the point-bilinear kernel on the slice.
        let sliced = slice_bytes(src, src_dim.0 as usize, rect, C);
        return bilinear_resize::<C>(&sliced, rect.w, rect.h, dst.0, dst.1);
    }
    let full_w = if dst.0 < rect.w {
        ((u64::from(src_dim.0) * u64::from(dst.0) * 2 + u64::from(rect.w))
            / (2 * u64::from(rect.w)))
            .max(1) as u32
    } else {
        src_dim.0
    };
    let full_h = if dst.1 < rect.h {
        ((u64::from(src_dim.1) * u64::from(dst.1) * 2 + u64::from(rect.h))
            / (2 * u64::from(rect.h)))
            .max(1) as u32
    } else {
        src_dim.1
    };
    let full = fant_box_resize::<C>(src, src_dim.0, src_dim.1, full_w, full_h);

    let dx = if dst.0 < rect.w {
        f64::from(rect.x0) * f64::from(dst.0) / f64::from(rect.w)
    } else {
        f64::from(rect.x0)
    };
    let dy = if dst.1 < rect.h {
        f64::from(rect.y0) * f64::from(dst.1) / f64::from(rect.h)
    } else {
        f64::from(rect.y0)
    };
    let span_x = f64::from(dst.0).min((f64::from(full_w) - dx).max(0.0));
    let span_y = f64::from(dst.1).min((f64::from(full_h) - dy).max(0.0));

    let exact_x = (dx - dx.round()).abs() < 1e-9 && (span_x - f64::from(dst.0)).abs() < 1e-9;
    let exact_y = (dy - dy.round()).abs() < 1e-9 && (span_y - f64::from(dst.1)).abs() < 1e-9;
    if exact_x && exact_y {
        let sx = (dx.round() as u32).min(full_w.saturating_sub(dst.0));
        let sy = (dy.round() as u32).min(full_h.saturating_sub(dst.1));
        if sx == 0 && sy == 0 && dst == (full_w, full_h) {
            return full;
        }
        return slice_bytes(
            &full,
            full_w as usize,
            CropRect {
                x0: sx,
                y0: sy,
                w: dst.0,
                h: dst.1,
            },
            C,
        );
    }

    let fw = full_w as usize;
    let fh = full_h as usize;
    let dw = dst.0 as usize;
    let dh = dst.1 as usize;
    let step_x = span_x / f64::from(dst.0);
    let step_y = span_y / f64::from(dst.1);

    let mut x_taps = Vec::with_capacity(dw);
    for i in 0..dw {
        let u = (dx + i as f64 * step_x).clamp(0.0, (fw - 1) as f64);
        let k0 = u.floor() as usize;
        let k1 = (k0 + 1).min(fw - 1);
        let w1 = ((u - k0 as f64) * 2048.0).round() as i64;
        x_taps.push((k0, k1, 2048 - w1, w1));
    }

    let mut out = vec![0u8; dw * dh * C];
    for j in 0..dh {
        let v = (dy + j as f64 * step_y).clamp(0.0, (fh - 1) as f64);
        let ky0 = v.floor() as usize;
        let ky1 = (ky0 + 1).min(fh - 1);
        let wy1 = ((v - ky0 as f64) * 2048.0).round() as i64;
        let wy0 = 2048 - wy1;
        let r0 = &full[ky0 * fw * C..(ky0 + 1) * fw * C];
        let r1 = &full[ky1 * fw * C..(ky1 + 1) * fw * C];
        let drow = &mut out[j * dw * C..(j + 1) * dw * C];
        for (i, &(kx0, kx1, wx0, wx1)) in x_taps.iter().enumerate() {
            let p00 = &r0[kx0 * C..kx0 * C + C];
            let p01 = &r0[kx1 * C..kx1 * C + C];
            let p10 = &r1[kx0 * C..kx0 * C + C];
            let p11 = &r1[kx1 * C..kx1 * C + C];
            let dp = &mut drow[i * C..i * C + C];
            for c in 0..C {
                let top = i64::from(p00[c]) * wx0 + i64::from(p01[c]) * wx1;
                let bot = i64::from(p10[c]) * wx0 + i64::from(p11[c]) * wx1;
                dp[c] = ((top * wy0 + bot * wy1 + (1 << 21)) >> 22).clamp(0, 255) as u8;
            }
        }
    }
    out
}

/// What can be read of a JPEG that ends early or has errors. Without it, the whole picture would be
/// squeezed into the frame of its crop.
fn damaged_jpeg(source: &[u8], format: PixelFormat) -> Option<(Vec<u8>, usize, usize)> {
    let (w, h, rgba) = quire_formats::metafile::decode_raster(source)?;
    let channels = if format == PixelFormat::Grayscale { 1 } else { 3 };
    Some((rgba.chunks_exact(4).flat_map(|p| &p[..channels]).copied().collect(), w as usize, h as usize))
}

/// Decode a JPEG, downsample+crop with Word's 2-pass Fant rule, and re-encode baseline Q75.
pub(super) fn jpeg_cropped_resized(
    source: &[u8],
    rect: CropRect,
    dst: (u32, u32),
) -> Option<Vec<u8>> {
    let decoder = Decoder::new(source).ok()?;
    if decoder.exif_orientation().is_some_and(|o| o != 1) {
        return None;
    }
    if let Some((rgb, w, h)) = jpeg_cmyk_rgb(source) {
        let out = fant_crop_resize::<3>(&rgb, (w, h), rect, dst);
        return compress(&out, dst.0 as usize, dst.1 as usize, PixelFormat::Rgb, 75, Subsampling::S420).ok();
    }
    let (format, subsampling, channels) = match decoder.jpeg_color_space() {
        ColorSpace::Grayscale => (PixelFormat::Grayscale, Subsampling::S444, 1),
        ColorSpace::Rgb | ColorSpace::YCbCr => (PixelFormat::Rgb, Subsampling::S420, 3),
        _ => return None,
    };
    let (data, width, height) = match decoder.with_output_format(format).decode_image() {
        Ok(image) if image.precision == 8 => (image.data, image.width, image.height),
        _ => damaged_jpeg(source, format)?,
    };
    let src_dim = (width as u32, height as u32);
    let out = if channels == 1 {
        fant_crop_resize::<1>(&data, src_dim, rect, dst)
    } else {
        fant_crop_resize::<3>(&data, src_dim, rect, dst)
    };
    compress(&out, dst.0 as usize, dst.1 as usize, format, 75, subsampling).ok()
}

/// Decode a PNG, downsample+crop with Word's 2-pass Fant rule, and return a `WordLossless`.
pub(super) fn png_cropped_resized(
    source: &[u8],
    rect: CropRect,
    dst: (u32, u32),
) -> Result<WordLossless, String> {
    let mut decoder = png::Decoder::new(Cursor::new(source));
    decoder.set_transformations(Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let data = &buf[..frame.buffer_size()];
    let src_dim = (frame.width, frame.height);

    let (color, alpha) = match frame.color_type {
        ColorType::Rgb => (fant_crop_resize::<3>(data, src_dim, rect, dst), None),
        ColorType::Grayscale => {
            let mut rgb = Vec::with_capacity(data.len() * 3);
            for &g in data {
                rgb.extend_from_slice(&[g, g, g]);
            }
            (fant_crop_resize::<3>(&rgb, src_dim, rect, dst), None)
        }
        ColorType::Rgba | ColorType::GrayscaleAlpha => {
            let comps = if frame.color_type == ColorType::Rgba { 4 } else { 2 };
            let px_count = (src_dim.0 as usize) * (src_dim.1 as usize);
            let has_trans = data.chunks_exact(comps).any(|p| p[comps - 1] != 255);
            if !has_trans {
                let mut rgb = Vec::with_capacity(px_count * 3);
                for p in data.chunks_exact(comps) {
                    if comps == 2 {
                        rgb.extend_from_slice(&[p[0], p[0], p[0]]);
                    } else {
                        rgb.extend_from_slice(&[p[0], p[1], p[2]]);
                    }
                }
                (fant_crop_resize::<3>(&rgb, src_dim, rect, dst), None)
            } else {
                let mut pm_rgb = Vec::with_capacity(px_count * 3);
                let mut src_alpha = Vec::with_capacity(px_count);
                for p in data.chunks_exact(comps) {
                    let a = u16::from(p[comps - 1]);
                    let c = if comps == 2 { [p[0]; 3] } else { [p[0], p[1], p[2]] };
                    pm_rgb.extend(c.map(|v| ((u16::from(v) * a + 127) / 255) as u8));
                    src_alpha.push(p[comps - 1]);
                }
                let mut q = fant_crop_resize::<3>(&pm_rgb, src_dim, rect, dst);
                let smask = fant_crop_resize::<1>(&src_alpha, src_dim, rect, dst);
                if smask.iter().all(|&a| a == 255) {
                    (q, None)
                } else {
                    for (rgb, &a) in q.chunks_exact_mut(3).zip(&smask) {
                        if a == 0 {
                            rgb.fill(0);
                        } else {
                            let a32 = u32::from(a);
                            let inv_a = (255u32 << 16) / a32;
                            for c in rgb.iter_mut() {
                                let u = ((u32::from(*c) * inv_a) >> 16).min(255);
                                *c = (u * a32 / 255) as u8;
                            }
                        }
                    }
                    (q, Some(smask))
                }
            }
        }
        other => return Err(format!("unsupported png color type: {other:?}")),
    };
    let black_matte = alpha.is_some();
    Ok(WordLossless {
        color,
        bpc: 8,
        palette: None,
        alpha,
        alpha_bpc: 8,
        black_matte,
    })
}

/// Word's per-axis downsampling trigger and target pixel count.
/// Triggers iff source resolution is at least 275 ppi (`1440 * src >= 275 * tw`),
/// targeting `max(1, (5 * tw - 1) / 36)` without upscaling (`p4a`, `r2x_eq288`, `r2x_gt289`).
pub(super) fn target_axis(src: u32, twips: u32) -> u32 {
    if src == 0 || twips == 0 || u64::from(src) * 1440 < u64::from(twips) * 275 {
        return src;
    }
    let target = ((u64::from(twips) * 5).saturating_sub(1) / 36).max(1) as u32;
    target.min(src)
}

/// Target `(w, h)` for a picture drawn at `(w_pt, h_pt)` points.
pub(super) fn target_size(src: (u32, u32), w_pt: f32, h_pt: f32) -> (u32, u32) {
    let tw_x = (f64::from(w_pt) * 20.0).round().max(1.0) as u32;
    let tw_y = (f64::from(h_pt) * 20.0).round().max(1.0) as u32;
    (target_axis(src.0, tw_x), target_axis(src.1, tw_y))
}

/// Fast header-only dimensions for PNG, JPEG, GIF and BMP rasters.
pub(super) fn probe_raster_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.starts_with(b"\x89PNG") {
        if bytes.len() >= 24 && &bytes[12..16] == b"IHDR" {
            let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
            let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
            if w > 0 && h > 0 {
                return Some((w, h));
            }
        }
        return None;
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let info = probe(bytes).ok()?;
        if info.width > 0 && info.height > 0 {
            return Some((info.width as u32, info.height as u32));
        }
        return None;
    }
    if bytes.starts_with(b"GIF8") && bytes.len() >= 10 {
        let w = u32::from(u16::from_le_bytes(bytes[6..8].try_into().ok()?));
        let h = u32::from(u16::from_le_bytes(bytes[8..10].try_into().ok()?));
        if w > 0 && h > 0 {
            return Some((w, h));
        }
        return None;
    }
    if bytes.starts_with(b"BM") && bytes.len() >= 26 {
        let w = i32::from_le_bytes(bytes[18..22].try_into().ok()?).unsigned_abs();
        let h = i32::from_le_bytes(bytes[22..26].try_into().ok()?).unsigned_abs();
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }
    None
}

/// Header check for JPEG downsampling: skips non-8-bit and EXIF-rotated
/// JPEGs. CMYK/YCCK convert to RGB (see `cmyk_to_rgb`) and shrink by the
/// plain rule, as Word does.
pub(super) fn jpeg_resample_info(source: &[u8]) -> Option<((u32, u32), ImageColorspace)> {
    let info = probe(source).ok()?;
    if info.precision != 8 || info.exif_orientation.is_some_and(|o| o != 1) {
        return None;
    }
    let cs = match info.color_space {
        ColorSpace::Grayscale => ImageColorspace::Luma,
        ColorSpace::Rgb | ColorSpace::YCbCr | ColorSpace::Cmyk | ColorSpace::Ycck => {
            ImageColorspace::Rgb
        }
        _ => return None,
    };
    Some(((info.width as u32, info.height as u32), cs))
}

/// Header check for PNG downsampling: accepts non-animated 8-bit/palette PNGs
/// (excluding 16-bit, and 1-bit ones, which Word keeps at full size: all eleven
/// drawn at 300 to 400 dpi. One drawn at 850 dpi becomes
/// about 600 dpi; that isn't built).
pub(super) fn png_resample_info(source: &[u8]) -> Option<((u32, u32), bool)> {
    let mut decoder = png::Decoder::new(Cursor::new(source));
    decoder.set_transformations(Transformations::EXPAND);
    let reader = decoder.read_info().ok()?;
    let info = reader.info();
    if info.animation_control.is_some()
        || info.bit_depth == BitDepth::Sixteen
        || info.bit_depth == BitDepth::One
    {
        return None;
    }
    let (out_ct, out_bd) = reader.output_color_type();
    if out_bd != BitDepth::Eight {
        return None;
    }
    let has_alpha = matches!(out_ct, ColorType::Rgba | ColorType::GrayscaleAlpha);
    Some(((info.width, info.height), has_alpha))
}

/// Source size of a picture Word shrinks when it carries colour adjustments,
/// or `None` to keep it at full size. Only the formats the plain path shrinks
/// are measured here (a 512x512 JPEG fill drawn 122.9 pt wide is 341x341 in
/// Word's PDF), and palette PNGs are not: a 2244x300 palette PNG drawn 538 pt
/// wide stays 2244x300 in Word's PDF, where the plain rule would shrink it to
/// 1495x199. That also keeps CMYK JPEGs, 1-bit PNGs and GIF/BMP pictures at
/// full size when adjusted, as the plain path does.
/// A black-and-white palette (either order), which Word prints as
/// `/DeviceGray` 1 bpc rather than `/Indexed` (12 such pictures in Word's
/// stored PDFs, and flat prints at 200 and 850 dpi; a red/blue palette
/// stays `/Indexed`).
fn black_white_palette(palette: &[u8]) -> bool {
    palette == [255, 255, 255, 0, 0, 0] || palette == [0, 0, 0, 255, 255, 255]
}

/// Header check for a 1-bit PNG (greyscale or palette, no `tRNS`): its size
/// and whether Word prints it as grey rather than indexed.
pub(super) fn onebit_png_info(source: &[u8]) -> Option<((u32, u32), bool)> {
    let mut decoder = png::Decoder::new(Cursor::new(source));
    decoder.set_transformations(Transformations::IDENTITY);
    let reader = decoder.read_info().ok()?;
    let info = reader.info();
    if info.width == 0
        || info.height == 0
        || info.animation_control.is_some()
        || info.bit_depth != BitDepth::One
        || info.trns.is_some()
    {
        return None;
    }
    match info.color_type {
        ColorType::Grayscale => Some(((info.width, info.height), true)),
        ColorType::Indexed => {
            let palette = info.palette.as_deref()?;
            (palette.len() == 6).then_some(((info.width, info.height), black_white_palette(palette)))
        }
        _ => None,
    }
}

/// Target size for a very dense 1-bit picture, or `None` to keep it whole.
/// Word keeps 1-bit pictures at full size below 750 dpi on each axis; an
/// axis at 750 dpi or more shrinks to about 600 dpi, by one scale for the
/// whole picture: `floor(src * 600 / max(dpi_x, dpi_y))` on each dense
/// axis, the other axis whole (measured in Word: 745 dpi whole, 750 dpi
/// shrunk, 1661x1017 at about 850 dpi to 1181x726, and axes at 850/400,
/// 400/850, 850/700 and 700/850 dpi shrinking only on the dense axis).
pub(super) fn dense_onebit_target(src: (u32, u32), w_pt: f32, h_pt: f32) -> Option<(u32, u32)> {
    let tw_x = (f64::from(w_pt) * 20.0).round().max(1.0);
    let tw_y = (f64::from(h_pt) * 20.0).round().max(1.0);
    let dpi_x = f64::from(src.0) * 1440.0 / tw_x;
    let dpi_y = f64::from(src.1) * 1440.0 / tw_y;
    if dpi_x < 750.0 && dpi_y < 750.0 {
        return None;
    }
    let scale = 600.0 / dpi_x.max(dpi_y);
    let axis = |src: u32, dpi: f64| {
        if dpi >= 750.0 {
            ((f64::from(src) * scale) + 1e-9).floor().max(1.0) as u32
        } else {
            src
        }
    };
    Some((axis(src.0, dpi_x), axis(src.1, dpi_y)))
}

/// Pack 0/1 values MSB-first, rows padded to a byte boundary.
fn pack_bits(values: &[u8], w: u32, h: u32) -> Vec<u8> {
    let stride = (w as usize).div_ceil(8);
    let mut out = vec![0u8; stride * h as usize];
    for y in 0..h as usize {
        for x in 0..w as usize {
            if values[y * w as usize + x] != 0 {
                out[y * stride + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    out
}

/// Shrink a dense 1-bit PNG to `dst`: Word area-averages it with the large
/// regime's Fant kernel on 0/255 and thresholds at 128, staying 1-bit
/// (exact on all twelve shrunk pictures in a Word print, 800x200 to
/// 1600x256 at 760-1000 dpi). A colour palette stays `/Indexed` on the
/// thresholded index; black-and-white becomes `/DeviceGray`.
pub(super) fn png_onebit_resized(source: &[u8], dst: (u32, u32)) -> Result<WordLossless, String> {
    let mut decoder = png::Decoder::new(Cursor::new(source));
    decoder.set_transformations(Transformations::IDENTITY);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    let (w, h) = (info.width, info.height);
    let palette = info.palette.as_deref().map(<[u8]>::to_vec);
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let raw = &buf[..frame.buffer_size()];
    let stride = (w as usize).div_ceil(8);
    let mut values = Vec::with_capacity(w as usize * h as usize);
    for y in 0..h as usize {
        for x in 0..w as usize {
            let bit = (raw[y * stride + x / 8] >> (7 - x % 8)) & 1;
            values.push(bit * 255);
        }
    }
    let grey = fant_box_resize::<1>(&values, w, h, dst.0, dst.1);
    let bits: Vec<u8> = grey.iter().map(|&v| u8::from(v >= 128)).collect();
    let (color, palette) = match palette {
        Some(palette) if !black_white_palette(&palette) => (pack_bits(&bits, dst.0, dst.1), Some(palette)),
        Some(palette) => {
            // Grey bit 1 is white, whichever index that is.
            let invert = u8::from(palette[..3] == [255, 255, 255]);
            let bits: Vec<u8> = bits.iter().map(|&b| b ^ invert).collect();
            (pack_bits(&bits, dst.0, dst.1), None)
        }
        None => (pack_bits(&bits, dst.0, dst.1), None),
    };
    Ok(WordLossless {
        color,
        bpc: 1,
        palette,
        alpha: None,
        alpha_bpc: 8,
        black_matte: false,
    })
}

pub(super) fn adjusted_shrink_size(source: &[u8]) -> Option<(u32, u32)> {
    if source.starts_with(&[0xFF, 0xD8]) {
        // Adjusted CMYK pictures are not measured; keep them full size.
        if probe(source).is_ok_and(|i| matches!(i.color_space, ColorSpace::Cmyk | ColorSpace::Ycck)) {
            return None;
        }
        return jpeg_resample_info(source).map(|(size, _)| size);
    }
    if source.starts_with(b"\x89PNG") {
        let decoder = png::Decoder::new(Cursor::new(source));
        let reader = decoder.read_info().ok()?;
        if reader.info().color_type == ColorType::Indexed {
            return None;
        }
        return png_resample_info(source).map(|(size, _)| size);
    }
    None
}

pub(super) fn jpeg(source: &[u8]) -> Option<Vec<u8>> {
    let decoder = Decoder::new(source).ok()?;
    // EXIF rotations have not been measured.
    if decoder
        .exif_orientation()
        .is_some_and(|orientation| orientation != 1)
    {
        return None;
    }
    if let Some((rgb, w, h)) = jpeg_cmyk_rgb(source) {
        return compress(&rgb, w as usize, h as usize, PixelFormat::Rgb, 75, Subsampling::S420).ok();
    }
    let (format, subsampling) = match decoder.jpeg_color_space() {
        ColorSpace::Grayscale => (PixelFormat::Grayscale, Subsampling::S444),
        ColorSpace::Rgb | ColorSpace::YCbCr => (PixelFormat::Rgb, Subsampling::S420),
        _ => return None,
    };
    // Word's unresampled JPEGs match libjpeg's accurate integer IDCT and
    // fancy chroma upsampling, then baseline quality 75, even on odd sizes.
    // See the e1 and r3_p6c Word PDF probes.
    let image = decoder.with_output_format(format).decode_image().ok()?;
    if image.precision != 8 || !image.warnings.is_empty() {
        return None;
    }
    compress(
        &image.data,
        image.width,
        image.height,
        format,
        75,
        subsampling,
    )
    .ok()
}

/// Word's exact large-regime (`max(w, h) >= 420`) 1D Fant area-averaging pass.
/// Fixed-point 16.16 `step = (n << 16) / d` and `inv = (d << 16) / n`,
/// rounded half-up (`((acc * inv) + (1 << 31)) >> 32`).
/// Verified bit-exact (0 diffs across >11M samples) on `p5large2`, `r2x_fl`,
/// `r2x_lg_jpg`, and real Word PDFs.
fn fant_box_horizontal<const C: usize>(src: &[u8], src_w: usize, h: usize, dst_w: usize) -> Vec<u8> {
    if src_w == dst_w {
        return src.to_vec();
    }
    let step = ((src_w as u64) << 16) / dst_w as u64;
    let inv = ((dst_w as u64) << 16) / src_w as u64;
    let mut out = vec![0u8; dst_w * h * C];

    // Precompute source span (k0, f0, k1, f1) once per destination column.
    let mut spans = Vec::with_capacity(dst_w);
    for i in 0..dst_w {
        let u0 = i as u64 * step;
        let u1 = u0 + step;
        spans.push((
            ((u0 >> 16) as usize).min(src_w - 1),
            u0 & 0xFFFF,
            ((u1 >> 16) as usize).min(src_w),
            u1 & 0xFFFF,
            (u0 >> 16) == (u1 >> 16),
        ));
    }

    for y in 0..h {
        let srow = &src[y * src_w * C..(y + 1) * src_w * C];
        let drow = &mut out[y * dst_w * C..(y + 1) * dst_w * C];
        for (i, &(k0, f0, k1, f1, same)) in spans.iter().enumerate() {
            let mut acc = [0u64; C];
            if same {
                let p = &srow[k0 * C..k0 * C + C];
                for c in 0..C {
                    acc[c] = u64::from(p[c]) * step;
                }
            } else {
                let w0 = 65536 - f0;
                let p0 = &srow[k0 * C..k0 * C + C];
                for c in 0..C {
                    acc[c] = u64::from(p0[c]) * w0;
                }
                for k in (k0 + 1)..k1 {
                    let pk = &srow[k * C..k * C + C];
                    for c in 0..C {
                        acc[c] += u64::from(pk[c]) << 16;
                    }
                }
                if f1 > 0 && k1 < src_w {
                    let p1 = &srow[k1 * C..k1 * C + C];
                    for c in 0..C {
                        acc[c] += u64::from(p1[c]) * f1;
                    }
                }
            }
            let dp = &mut drow[i * C..i * C + C];
            for c in 0..C {
                dp[c] = (((acc[c] * inv) + (1u64 << 31)) >> 32).min(255) as u8;
            }
        }
    }
    out
}

fn fant_box_vertical<const C: usize>(src: &[u8], w: usize, src_h: usize, dst_h: usize) -> Vec<u8> {
    if src_h == dst_h {
        return src.to_vec();
    }
    let step = ((src_h as u64) << 16) / dst_h as u64;
    let inv = ((dst_h as u64) << 16) / src_h as u64;
    let row_len = w * C;
    let mut out = vec![0u8; dst_h * row_len];
    let mut acc = vec![0u64; row_len];

    for i in 0..dst_h {
        let u0 = i as u64 * step;
        let u1 = u0 + step;
        let k0 = ((u0 >> 16) as usize).min(src_h - 1);
        let k1 = ((u1 >> 16) as usize).min(src_h);
        let f0 = u0 & 0xFFFF;
        let f1 = u1 & 0xFFFF;

        if (u0 >> 16) == (u1 >> 16) {
            let srow = &src[k0 * row_len..(k0 + 1) * row_len];
            for (a, &p) in acc.iter_mut().zip(srow) {
                *a = u64::from(p) * step;
            }
        } else {
            let w0 = 65536 - f0;
            let srow = &src[k0 * row_len..(k0 + 1) * row_len];
            for (a, &p) in acc.iter_mut().zip(srow) {
                *a = u64::from(p) * w0;
            }
            for k in (k0 + 1)..k1 {
                let srow = &src[k * row_len..(k + 1) * row_len];
                for (a, &p) in acc.iter_mut().zip(srow) {
                    *a += u64::from(p) << 16;
                }
            }
            if f1 > 0 && k1 < src_h {
                let srow = &src[k1 * row_len..(k1 + 1) * row_len];
                for (a, &p) in acc.iter_mut().zip(srow) {
                    *a += u64::from(p) * f1;
                }
            }
        }
        let drow = &mut out[i * row_len..(i + 1) * row_len];
        for (d, &a) in drow.iter_mut().zip(&acc) {
            *d = (((a * inv) + (1u64 << 31)) >> 32).min(255) as u8;
        }
    }
    out
}

/// Separable horizontal-then-vertical 8-bit Fant box downsample.
pub(super) fn fant_box_resize<const C: usize>(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
) -> Vec<u8> {
    let horiz = fant_box_horizontal::<C>(src, src_w as usize, src_h as usize, dst_w as usize);
    fant_box_vertical::<C>(&horiz, dst_w as usize, src_h as usize, dst_h as usize)
}

/// Word's small-regime (`max(w, h) <= 419`) 2-tap point-bilinear downsample.
/// The weights sit on a 1/2048 grid; the exact coordinate warp is still
/// unknown (within a few 1/2048 px), so sample at pixel centres. Dimensions
/// are Word's: 200x142 drawn 37.2 pt wide shrinks to 103x73, 236x283 drawn
/// 61 pt wide to 169x203, 193x164 drawn 49.5 pt wide to 137x116.
fn bilinear_resize<const C: usize>(src: &[u8], src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Vec<u8> {
    if src_w == dst_w && src_h == dst_h {
        return src.to_vec();
    }
    let (sw, sh, dw, dh) = (src_w as usize, src_h as usize, dst_w as usize, dst_h as usize);
    let taps = |n: usize, d: usize| -> Vec<(usize, usize, i64, i64)> {
        (0..d)
            .map(|i| {
                let u = ((i as f64 + 0.5) * n as f64 / d as f64 - 0.5).clamp(0.0, (n - 1) as f64);
                let k0 = u.floor() as usize;
                let k1 = (k0 + 1).min(n - 1);
                let w1 = ((u - k0 as f64) * 2048.0).round() as i64;
                (k0, k1, 2048 - w1, w1)
            })
            .collect()
    };
    let (xt, yt) = (taps(sw, dw), taps(sh, dh));
    let mut out = vec![0u8; dw * dh * C];
    for (j, &(ky0, ky1, wy0, wy1)) in yt.iter().enumerate() {
        for (i, &(kx0, kx1, wx0, wx1)) in xt.iter().enumerate() {
            for c in 0..C {
                let p = |x: usize, y: usize| i64::from(src[(y * sw + x) * C + c]);
                let top = p(kx0, ky0) * wx0 + p(kx1, ky0) * wx1;
                let bot = p(kx0, ky1) * wx0 + p(kx1, ky1) * wx1;
                out[(j * dw + i) * C + c] = ((top * wy0 + bot * wy1 + (1 << 21)) >> 22).clamp(0, 255) as u8;
            }
        }
    }
    out
}

/// Downsample with the kernel for the source's regime: point bilinear at
/// most 419 px on the longest side, Fant area averaging from 420 up.
fn word_resize<const C: usize>(src: &[u8], src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Vec<u8> {
    if src_w.max(src_h) < LARGE_REGIME_MIN {
        bilinear_resize::<C>(src, src_w, src_h, dst_w, dst_h)
    } else {
        fant_box_resize::<C>(src, src_w, src_h, dst_w, dst_h)
    }
}

/// Downsample decoded RGBA pixels with Word's kernel for their size, in the
/// premultiplied space Word resamples in (`r2x_fl` chain): half-up
/// premultiply, resample colour and alpha apart, unpremultiply in 16.16.
pub(super) fn resize_rgba(px: &[u8], src: (u32, u32), dst: (u32, u32)) -> Vec<u8> {
    let mut pm = Vec::with_capacity(px.len() / 4 * 3);
    let mut alpha = Vec::with_capacity(px.len() / 4);
    for p in px.chunks_exact(4) {
        let a = u16::from(p[3]);
        pm.extend([p[0], p[1], p[2]].map(|v| ((u16::from(v) * a + 127) / 255) as u8));
        alpha.push(p[3]);
    }
    let rgb = word_resize::<3>(&pm, src.0, src.1, dst.0, dst.1);
    let alpha = word_resize::<1>(&alpha, src.0, src.1, dst.0, dst.1);
    let mut out = Vec::with_capacity(alpha.len() * 4);
    for (rgb, &a) in rgb.chunks_exact(3).zip(&alpha) {
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let inv_a = (255u32 << 16) / u32::from(a);
            out.extend(rgb.iter().map(|&c| ((u32::from(c) * inv_a) >> 16).min(255) as u8));
            out.push(a);
        }
    }
    out
}

/// Decode a JPEG, downsample with Word's kernel for its size, and
/// re-encode baseline quality 75 (4:2:0 for RGB, grayscale for L).
pub(super) fn jpeg_resized(source: &[u8], dst: (u32, u32)) -> Option<Vec<u8>> {
    let decoder = Decoder::new(source).ok()?;
    if decoder.exif_orientation().is_some_and(|o| o != 1) {
        return None;
    }
    if let Some((rgb, w, h)) = jpeg_cmyk_rgb(source) {
        let resized = word_resize::<3>(&rgb, w, h, dst.0, dst.1);
        return compress(&resized, dst.0 as usize, dst.1 as usize, PixelFormat::Rgb, 75, Subsampling::S420).ok();
    }
    let (format, subsampling, channels) = match decoder.jpeg_color_space() {
        ColorSpace::Grayscale => (PixelFormat::Grayscale, Subsampling::S444, 1),
        ColorSpace::Rgb | ColorSpace::YCbCr => (PixelFormat::Rgb, Subsampling::S420, 3),
        _ => return None,
    };
    let image = decoder.with_output_format(format).decode_image().ok()?;
    if image.precision != 8 || !image.warnings.is_empty() {
        return None;
    }
    let resized = if channels == 1 {
        word_resize::<1>(&image.data, image.width as u32, image.height as u32, dst.0, dst.1)
    } else {
        word_resize::<3>(&image.data, image.width as u32, image.height as u32, dst.0, dst.1)
    };
    compress(&resized, dst.0 as usize, dst.1 as usize, format, 75, subsampling).ok()
}

/// Decode a JPEG, slice to `rect`, and re-encode baseline quality 75
/// (`lo/ooxmlexport__ImageCrop.docx`, `web/23d7a0d6ece9.docx`).
pub(super) fn jpeg_cropped(source: &[u8], rect: CropRect) -> Option<Vec<u8>> {
    let decoder = Decoder::new(source).ok()?;
    if decoder.exif_orientation().is_some_and(|o| o != 1) {
        return None;
    }
    if let Some((rgb, w, _)) = jpeg_cmyk_rgb(source) {
        let sliced = slice_bytes(&rgb, w as usize, rect, 3);
        return compress(&sliced, rect.w as usize, rect.h as usize, PixelFormat::Rgb, 75, Subsampling::S420).ok();
    }
    let (format, subsampling, bpp) = match decoder.jpeg_color_space() {
        ColorSpace::Grayscale => (PixelFormat::Grayscale, Subsampling::S444, 1),
        ColorSpace::Rgb | ColorSpace::YCbCr => (PixelFormat::Rgb, Subsampling::S420, 3),
        _ => return None,
    };
    let (data, width, _) = match decoder.with_output_format(format).decode_image() {
        Ok(image) if image.precision == 8 => (image.data, image.width, image.height),
        _ => damaged_jpeg(source, format)?,
    };
    let sliced = slice_bytes(&data, width, rect, bpp);
    compress(&sliced, rect.w as usize, rect.h as usize, format, 75, subsampling).ok()
}

/// Decode a PNG, downsample with Word's kernel for its size, and return
/// a `WordLossless` ready for PDF export (black-matte floor-premultiplied when
/// alpha is present).
///
/// Word's resampled RGBA chain (`r2x_fl`, `r2x_aconst`, real Word PDFs):
/// 1. Half-up premultiply `p = (rgb * a + 127) / 255`.
/// 2. Resample `p` and `a` independently with H-then-V Fant box filter.
/// 3. Unpremultiply with 16.16 reciprocal `u = min(255, (q * ((255 << 16) / a)) >> 16)`.
/// 4. Floor-premultiply for PDF `/Matte [0 0 0]`: `main = (u * a) / 255`.
pub(super) fn png_resized(source: &[u8], dst: (u32, u32)) -> Result<WordLossless, String> {
    let (color, alpha) = png_resized_samples(source, dst)?;
    let black_matte = alpha.is_some();
    Ok(WordLossless {
        color,
        bpc: 8,
        palette: None,
        alpha,
        alpha_bpc: 8,
        black_matte,
    })
}

fn png_resized_samples(source: &[u8], dst: (u32, u32)) -> Result<(Vec<u8>, Option<Vec<u8>>), String> {
    let mut decoder = png::Decoder::new(Cursor::new(source));
    decoder.set_transformations(Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let data = &buf[..frame.buffer_size()];
    let (src_w, src_h) = (frame.width, frame.height);

    match frame.color_type {
        ColorType::Rgb => {
            Ok((word_resize::<3>(data, src_w, src_h, dst.0, dst.1), None))
        }
        ColorType::Grayscale => {
            let mut rgb = Vec::with_capacity(data.len() * 3);
            for &g in data {
                rgb.extend_from_slice(&[g, g, g]);
            }
            Ok((word_resize::<3>(&rgb, src_w, src_h, dst.0, dst.1), None))
        }
        ColorType::Rgba | ColorType::GrayscaleAlpha => {
            let comps = if frame.color_type == ColorType::Rgba { 4 } else { 2 };
            let px_count = (src_w as usize) * (src_h as usize);
            let has_trans = data.chunks_exact(comps).any(|p| p[comps - 1] != 255);
            if !has_trans {
                let mut rgb = Vec::with_capacity(px_count * 3);
                for p in data.chunks_exact(comps) {
                    if comps == 2 {
                        rgb.extend_from_slice(&[p[0], p[0], p[0]]);
                    } else {
                        rgb.extend_from_slice(&[p[0], p[1], p[2]]);
                    }
                }
                return Ok((word_resize::<3>(&rgb, src_w, src_h, dst.0, dst.1), None));
            }
            let mut pm_rgb = Vec::with_capacity(px_count * 3);
            let mut src_alpha = Vec::with_capacity(px_count);
            for p in data.chunks_exact(comps) {
                let a = u16::from(p[comps - 1]);
                let c = if comps == 2 { [p[0]; 3] } else { [p[0], p[1], p[2]] };
                pm_rgb.extend(c.map(|v| ((u16::from(v) * a + 127) / 255) as u8));
                src_alpha.push(p[comps - 1]);
            }
            let mut q = word_resize::<3>(&pm_rgb, src_w, src_h, dst.0, dst.1);
            let smask = word_resize::<1>(&src_alpha, src_w, src_h, dst.0, dst.1);
            if smask.iter().all(|&a| a == 255) {
                return Ok((q, None));
            }
            for (rgb, &a) in q.chunks_exact_mut(3).zip(&smask) {
                if a == 0 {
                    rgb.fill(0);
                } else {
                    let a32 = u32::from(a);
                    let inv_a = (255u32 << 16) / a32;
                    for c in rgb.iter_mut() {
                        let u = ((u32::from(*c) * inv_a) >> 16).min(255);
                        *c = (u * a32 / 255) as u8;
                    }
                }
            }
            Ok((q, Some(smask)))
        }
        other => Err(format!("unsupported png color type: {other:?}")),
    }
}

/// Header check for Word's lossless PNG colour-space, palette, and 1-bit rules.
/// Rejects 16-bit and animated PNGs so they stay on krilla's fallback decoder.
pub(super) fn png_lossless_info(source: &[u8]) -> Option<((u32, u32), ImageColorspace, bool)> {
    let mut decoder = png::Decoder::new(Cursor::new(source));
    decoder.set_transformations(Transformations::IDENTITY);
    let reader = decoder.read_info().ok()?;
    let info = reader.info();
    if info.width == 0
        || info.height == 0
        || info.animation_control.is_some()
        || info.bit_depth == BitDepth::Sixteen
    {
        return None;
    }
    let has_trns = info.trns.is_some();
    if info.color_type == ColorType::Grayscale && info.bit_depth == BitDepth::One && !has_trns {
        return Some(((info.width, info.height), ImageColorspace::Luma, false));
    }
    if info.color_type == ColorType::Indexed
        && info.bit_depth == BitDepth::One
        && !has_trns
        && info.palette.as_deref().is_some_and(black_white_palette)
        && u64::from(info.width) * u64::from(info.height) > TINY_INDEXED_MAX_PIXELS
    {
        return Some(((info.width, info.height), ImageColorspace::Luma, false));
    }
    let has_alpha = matches!(info.color_type, ColorType::Rgba | ColorType::GrayscaleAlpha) || has_trns;
    Some(((info.width, info.height), ImageColorspace::Rgb, has_alpha))
}

/// Convert raw RGBA8 pixels to Word's floor-premultiplied RGB + optional
/// 8-bit `/Matte [0 0 0]` `/SMask`.
pub(super) fn rgba_black_matte(rgba: &[u8]) -> Result<WordLossless, String> {
    let px_count = rgba.len() / 4;
    let mut rgb = Vec::with_capacity(px_count * 3);
    let mut alpha = Vec::with_capacity(px_count);
    for p in rgba.chunks_exact(4) {
        let a = p[3];
        rgb.push((u16::from(p[0]) * u16::from(a) / 255) as u8);
        rgb.push((u16::from(p[1]) * u16::from(a) / 255) as u8);
        rgb.push((u16::from(p[2]) * u16::from(a) / 255) as u8);
        alpha.push(a);
    }
    let alpha = alpha.iter().any(|&a| a != 255).then_some(alpha);
    let black_matte = alpha.is_some();
    Ok(WordLossless {
        color: rgb,
        bpc: 8,
        palette: None,
        alpha,
        alpha_bpc: 8,
        black_matte,
    })
}

/// Decode a non-resampled (optionally cropped) PNG following Word's confirmed P3/P6/P7 rules:
/// - 1-bit opaque greyscale stays `/DeviceGray` 1 bpc MSB-first packed bits.
/// - Palette PNGs without `tRNS` (`w * h > 265`, bit depth 1/4/8) stay `/Indexed /DeviceRGB`.
/// - 2-bit palettes, tiny palettes (`<= 265 px`), and 8-bit `L` expand to `/DeviceRGB` 8 bpc.
/// - RGBA, LA, and `tRNS` PNGs floor-premultiply RGB with an 8-bit `/Matte [0 0 0]` `/SMask`
///   (omitted if all alpha == 255). ICC/gAMA/sRGB profiles are ignored.
pub(super) fn png_lossless(source: &[u8], crop: Option<CropRect>) -> Result<WordLossless, String> {
    let mut probe_dec = png::Decoder::new(Cursor::new(source));
    probe_dec.set_transformations(Transformations::IDENTITY);
    let mut reader = probe_dec.read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    let (w, h) = (info.width, info.height);
    let raw_ct = info.color_type;
    let raw_bd = info.bit_depth;
    let has_trns = info.trns.is_some();
    let out_dim = crop.map_or((w, h), CropRect::size);
    let pixels = u64::from(out_dim.0) * u64::from(out_dim.1);

    if raw_ct == ColorType::Grayscale && raw_bd == BitDepth::One && !has_trns {
        let mut buf = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
        let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
        let raw = &buf[..frame.buffer_size()];
        let color = match crop {
            Some(r) if !r.is_full((w, h)) => slice_packed_bits(raw, w as usize, r, 1),
            _ => raw.to_vec(),
        };
        return Ok(WordLossless {
            color,
            bpc: 1,
            palette: None,
            alpha: None,
            alpha_bpc: 8,
            black_matte: false,
        });
    }

    if raw_ct == ColorType::Indexed
        && raw_bd == BitDepth::One
        && !has_trns
        && pixels > TINY_INDEXED_MAX_PIXELS
        && info.palette.as_deref().is_some_and(black_white_palette)
    {
        // Word prints a black-and-white palette as grey, bit 1 white.
        let invert = info.palette.as_deref().is_some_and(|p| p[..3] == [255, 255, 255]);
        let mut buf = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
        let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
        let raw = &buf[..frame.buffer_size()];
        let mut color = match crop {
            Some(r) if !r.is_full((w, h)) => slice_packed_bits(raw, w as usize, r, 1),
            _ => raw.to_vec(),
        };
        if invert {
            color.iter_mut().for_each(|b| *b = !*b);
            let stride = (out_dim.0 as usize).div_ceil(8);
            let used = out_dim.0 % 8;
            if used != 0 {
                for row in color.chunks_exact_mut(stride) {
                    row[stride - 1] &= 0xFFu8 << (8 - used);
                }
            }
        }
        return Ok(WordLossless {
            color,
            bpc: 1,
            palette: None,
            alpha: None,
            alpha_bpc: 8,
            black_matte: false,
        });
    }

    if raw_ct == ColorType::Indexed
        && !has_trns
        && pixels > TINY_INDEXED_MAX_PIXELS
        && matches!(raw_bd, BitDepth::One | BitDepth::Four | BitDepth::Eight)
        && let Some(plte) = info.palette.as_deref()
        && plte.len() >= 3
        && plte.len() % 3 == 0
        && plte.len() <= 768
    {
        let palette = plte.to_vec();
        let bpc = raw_bd as u8;
        let mut buf = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
        let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
        let raw = &buf[..frame.buffer_size()];
        let color = match crop {
            Some(r) if !r.is_full((w, h)) => slice_packed_bits(raw, w as usize, r, bpc),
            _ => raw.to_vec(),
        };
        return Ok(WordLossless {
            color,
            bpc,
            palette: Some(palette),
            alpha: None,
            alpha_bpc: 8,
            black_matte: false,
        });
    }

    let mut exp_dec = png::Decoder::new(Cursor::new(source));
    exp_dec.set_transformations(Transformations::EXPAND);
    let mut reader = exp_dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let data = &buf[..frame.buffer_size()];
    let sliced = |bpp: usize| -> Vec<u8> {
        match crop {
            Some(r) if !r.is_full((w, h)) => slice_bytes(data, w as usize, r, bpp),
            _ => data.to_vec(),
        }
    };

    match frame.color_type {
        ColorType::Rgb => Ok(WordLossless {
            color: sliced(3),
            bpc: 8,
            palette: None,
            alpha: None,
            alpha_bpc: 8,
            black_matte: false,
        }),
        ColorType::Grayscale => {
            let gray = sliced(1);
            let mut rgb = Vec::with_capacity(gray.len() * 3);
            for &g in &gray {
                rgb.extend_from_slice(&[g, g, g]);
            }
            Ok(WordLossless {
                color: rgb,
                bpc: 8,
                palette: None,
                alpha: None,
                alpha_bpc: 8,
                black_matte: false,
            })
        }
        ColorType::Rgba | ColorType::GrayscaleAlpha => {
            let comps = if frame.color_type == ColorType::Rgba { 4 } else { 2 };
            let src = sliced(comps);
            let px_count = src.len() / comps;
            let mut rgb = Vec::with_capacity(px_count * 3);
            let mut alpha = Vec::with_capacity(px_count);
            for p in src.chunks_exact(comps) {
                let a = p[comps - 1];
                let c = if comps == 2 { [p[0]; 3] } else { [p[0], p[1], p[2]] };
                rgb.extend(c.map(|v| (u16::from(v) * u16::from(a) / 255) as u8));
                alpha.push(a);
            }
            let alpha = alpha.iter().any(|&a| a != 255).then_some(alpha);
            let black_matte = alpha.is_some();
            Ok(WordLossless {
                color: rgb,
                bpc: 8,
                palette: None,
                alpha,
                alpha_bpc: 8,
                black_matte,
            })
        }
        other => Err(format!("unsupported png color type: {other:?}")),
    }
}

/// Header check for Word's single-frame GIF rules.
pub(super) fn gif_lossless_info(source: &[u8]) -> Option<((u32, u32), bool)> {
    let decoder = gif::DecodeOptions::new().read_info(source).ok()?;
    let (w, h) = (u32::from(decoder.width()), u32::from(decoder.height()));
    if w == 0 || h == 0 {
        return None;
    }
    Some(((w, h), true))
}

/// Decode a single-frame (optionally cropped) GIF following Word's confirmed P3/P6/P7 rules:
/// - `w * h > 265`: `/Indexed /DeviceRGB` 8 bpc, palette padded to `>= 4` entries;
///   when `tRNS` is present, transparent entry becomes `FFFFFF` and a 1-bit `/DeviceGray`
///   `/SMask` (MSB-first packed rows, no `/Matte`) is emitted even if unused.
/// - `w * h <= 265`: expanded `/DeviceRGB` 8 bpc with 8-bit `/Matte [0 0 0]` `/SMask`
///   when any pixel is transparent.
pub(super) fn gif_lossless(source: &[u8], crop: Option<CropRect>) -> Result<WordLossless, String> {
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::Indexed);
    let mut decoder = opts.read_info(source).map_err(|e| e.to_string())?;
    let screen_w = usize::from(decoder.width());
    let screen_h = usize::from(decoder.height());
    let bg = decoder.bg_color().map(|b| b as u8);
    let global_pal = decoder.global_palette().map(|p| p.to_vec());
    let frame = decoder
        .read_next_frame()
        .map_err(|e| e.to_string())?
        .ok_or("GIF image has no frames")?;
    let pal_src = frame
        .palette
        .as_deref()
        .or(global_pal.as_deref())
        .ok_or("GIF image has no palette")?;
    if pal_src.len() < 3 || pal_src.len() % 3 != 0 {
        return Err("GIF palette is invalid".to_string());
    }
    let full_indices: Vec<u8> = if frame.left == 0
        && frame.top == 0
        && usize::from(frame.width) == screen_w
        && usize::from(frame.height) == screen_h
        && frame.buffer.len() == screen_w * screen_h
    {
        frame.buffer.as_ref().to_vec()
    } else {
        let fill = frame.transparent.or(bg).unwrap_or(0);
        let mut out = vec![fill; screen_w * screen_h];
        let (fl, ft, fw, fh) = (
            usize::from(frame.left),
            usize::from(frame.top),
            usize::from(frame.width),
            usize::from(frame.height),
        );
        for y in 0..fh {
            let dy = ft + y;
            if dy >= screen_h {
                break;
            }
            for x in 0..fw {
                let dx = fl + x;
                if dx >= screen_w {
                    break;
                }
                if let Some(&idx) = frame.buffer.get(y * fw + x) {
                    out[dy * screen_w + dx] = idx;
                }
            }
        }
        out
    };
    let (out_w, out_h, indices) = match crop {
        Some(r) if !r.is_full((screen_w as u32, screen_h as u32)) => {
            (r.w as usize, r.h as usize, slice_bytes(&full_indices, screen_w, r, 1))
        }
        _ => (screen_w, screen_h, full_indices),
    };

    let pixels = (out_w as u64) * (out_h as u64);
    if pixels > TINY_INDEXED_MAX_PIXELS {
        let max_idx = indices.iter().copied().max().unwrap_or(0) as usize;
        let need_entries = (max_idx + 1)
            .max(frame.transparent.map_or(0, |t| usize::from(t) + 1))
            .max(4)
            .min(256);
        let mut pal = pal_src[..pal_src.len().min(768)].to_vec();
        if pal.len() < need_entries * 3 {
            pal.resize(need_entries * 3, 0);
        }
        let alpha = if let Some(t_idx) = frame.transparent {
            let off = usize::from(t_idx) * 3;
            if off + 3 <= pal.len() {
                pal[off..off + 3].copy_from_slice(&[0xFF, 0xFF, 0xFF]);
            }
            let row_bytes = out_w.div_ceil(8);
            let mut mask = vec![0u8; out_h * row_bytes];
            for y in 0..out_h {
                let srow = &indices[y * out_w..(y + 1) * out_w];
                let mrow = &mut mask[y * row_bytes..(y + 1) * row_bytes];
                for (x, &idx) in srow.iter().enumerate() {
                    if idx != t_idx {
                        mrow[x >> 3] |= 0x80 >> (x & 7);
                    }
                }
            }
            Some(mask)
        } else {
            None
        };
        Ok(WordLossless {
            color: indices,
            bpc: 8,
            palette: Some(pal),
            alpha,
            alpha_bpc: 1,
            black_matte: false,
        })
    } else {
        let mut rgb = Vec::with_capacity(indices.len() * 3);
        let mut alpha = Vec::with_capacity(indices.len());
        for &idx in &indices {
            if frame.transparent == Some(idx) {
                rgb.extend_from_slice(&[0, 0, 0]);
                alpha.push(0);
            } else {
                let off = usize::from(idx) * 3;
                if off + 3 <= pal_src.len() {
                    rgb.extend_from_slice(&pal_src[off..off + 3]);
                } else {
                    rgb.extend_from_slice(&[0, 0, 0]);
                }
                alpha.push(255);
            }
        }
        let alpha = alpha.iter().any(|&a| a != 255).then_some(alpha);
        let black_matte = alpha.is_some();
        Ok(WordLossless {
            color: rgb,
            bpc: 8,
            palette: None,
            alpha,
            alpha_bpc: 8,
            black_matte,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_rgba_png_matches_words_r2x_fl_samples() {
        // r2x_fl.docx image2.png (500x12 RGBA) at cx=1_522_730, cy=114_300 -> 333x12.
        let src = include_bytes!("../tests/fixtures/word-downsample-rgba.png");
        let (orig, has_alpha) = png_resample_info(src).unwrap();
        assert_eq!(orig, (500, 12));
        assert!(has_alpha);
        let dst = target_size(orig, 1_522_730.0 / 12700.0, 114_300.0 / 12700.0);
        assert_eq!(dst, (333, 12));

        let out = png_resized(src, dst).unwrap();
        let (rgb, alpha) = (out.color, out.alpha.unwrap());
        assert_eq!(rgb.len(), 333 * 12 * 3);
        assert_eq!(alpha.len(), 333 * 12);

        // Measured in r2x_fl.word.pdf (xref 11 RGB, xref 12 SMask):
        // row 9 x=93 and row 2 x=226 test exact inv=(d<<16)/n and 16.16 unpremultiply.
        assert_eq!(&alpha[9 * 333 + 90..9 * 333 + 96], &[115, 139, 166, 190, 217, 217]);
        assert_eq!(&alpha[2 * 333 + 223..2 * 333 + 229], &[91, 115, 142, 166, 193, 218]);
        assert_eq!(&rgb[(9 * 333 + 93) * 3..(9 * 333 + 94) * 3], &[179, 148, 37]);
        assert_eq!(&rgb[(2 * 333 + 226) * 3..(2 * 333 + 227) * 3], &[32, 142, 57]);
    }

    #[test]
    fn cmyk_conversion_matches_word_patches() {
        // Flat patches printed in Word (cmyk5.docx, cmyk-heldout.docx).
        assert_eq!(cmyk_to_rgb([255, 0, 0, 0]), [0, 158, 214]);
        assert_eq!(cmyk_to_rgb([0, 255, 0, 0]), [232, 37, 131]);
        assert_eq!(cmyk_to_rgb([0, 0, 255, 0]), [255, 240, 15]);
        assert_eq!(cmyk_to_rgb([0, 0, 0, 255]), [23, 23, 23]);
        assert_eq!(cmyk_to_rgb([0, 0, 0, 0]), [255, 255, 253]);
        // Held-out patches, not in the table: Word gives [186, 173, 165]
        // and [48, 126, 112]; interpolation lands within a few levels.
        for (cmyk, word) in [([42, 42, 42, 42], [186, 173, 165]), ([212, 42, 127, 42], [48, 126, 112])] {
            let rgb = cmyk_to_rgb(cmyk);
            assert!(rgb.iter().zip(word).all(|(a, b)| a.abs_diff(b) <= 5), "{cmyk:?} -> {rgb:?}, Word {word:?}");
        }
    }

    #[test]
    fn dense_onebit_pictures_shrink_to_words_size() {
        // Word prints (onebit-dense.docx, onebit2.docx, onebit4.docx):
        // whole at 745 and 749 dpi, shrunk at 750 dpi and above.
        assert_eq!(dense_onebit_target((1498, 600), 144.0, 108.0), None);
        assert_eq!(dense_onebit_target((1500, 600), 144.0, 108.0), Some((1200, 600)));
        assert_eq!(dense_onebit_target((1700, 1020), 144.0, 86.4), Some((1200, 720)));
        // Only the dense axis shrinks, by the one scale.
        assert_eq!(dense_onebit_target((1700, 400), 144.0, 72.0), Some((1200, 400)));
        assert_eq!(dense_onebit_target((800, 1700), 144.0, 144.0), Some((800, 1200)));
    }

    #[test]
    fn adjusted_palette_png_is_not_downsampled() {
        // Word keeps a 2244x300 palette PNG at full size drawn 538 pt wide
        // when it carries adjustments; the plain rule would give 1495x199.
        let mut png = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png, 2244, 300);
            enc.set_color(ColorType::Indexed);
            enc.set_depth(BitDepth::Eight);
            enc.set_palette(vec![0, 0, 0, 255, 255, 255]);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&vec![0u8; 2244 * 300]).unwrap();
        }
        assert_eq!(adjusted_shrink_size(&png), None);
    }

    #[test]
    fn small_pictures_shrink_to_words_size() {
        // Word's PDF sizes for pictures under the 420-px Fant regime.
        assert_eq!(target_size((200, 142), 37.2, 26.3), (103, 73));
        assert_eq!(target_size((236, 283), 61.0, 73.1), (169, 203));
        assert_eq!(target_size((193, 164), 49.5, 42.1), (137, 116));
        // Point bilinear at pixel centres: 2x2 -> 1x1 averages the four.
        assert_eq!(bilinear_resize::<1>(&[0, 100, 200, 255], 2, 2, 1, 1), [139]);
        assert_eq!(bilinear_resize::<1>(&[7, 9], 2, 1, 2, 1), [7, 9]);
    }

    #[test]
    fn crop_and_downsample_matches_word_lab_cds_samples() {
        // 500x500 RGB with 1-px black horizontal lines every 25 rows in x<250 (lab cds_*).
        let mut raw = vec![255u8; 500 * 500 * 3];
        for y in (0..500).step_by(25) {
            for x in 0..250 {
                let i = (y * 500 + x) * 3;
                raw[i..i + 3].fill(0);
            }
        }
        // cds_t_int: t=25000, tw=1440x1085 -> dst=199x150, full=199x200 (tests k1 boundary on 500->200).
        let rect = crop_rect((500, 500), [0.0, 0.25, 0.0, 0.0]).unwrap();
        assert_eq!(rect, CropRect { x0: 0, y0: 125, w: 500, h: 375 });
        let dst = crop_target_size((500, 500), rect, [0.0, 0.25, 0.0, 0.0], 1440.0 / 20.0, 1085.0 / 20.0);
        assert_eq!(dst, (199, 150));
        let out = fant_crop_resize::<3>(&raw, (500, 500), rect, dst);
        assert_eq!(out[(0 * 199 + 10) * 3], 153);
        assert_eq!(out[(10 * 199 + 10) * 3], 153);
        assert_eq!(out[(149 * 199 + 10) * 3], 255); // final row stays white (k1 includes row 499)

        // cds_b_only: b=20000, tw=1440x1152 -> dst=199x159, full=199x199.
        let rect_b = crop_rect((500, 500), [0.0, 0.0, 0.0, 0.2]).unwrap();
        let dst_b = crop_target_size((500, 500), rect_b, [0.0, 0.0, 0.0, 0.2], 1440.0 / 20.0, 1152.0 / 20.0);
        assert_eq!(dst_b, (199, 159));
        let out_b = fant_crop_resize::<3>(&raw, (500, 500), rect_b, dst_b);
        assert_eq!(out_b[(0 * 199 + 10) * 3], 154);
        assert_eq!(out_b[(9 * 199 + 10) * 3], 242);
        assert_eq!(out_b[(10 * 199 + 10) * 3], 166);
        assert_eq!(out_b[(39 * 199 + 10) * 3], 204);
        assert_eq!(out_b[(40 * 199 + 10) * 3], 204);

        // cds_outward: l=-10000, t=-15000, tw=1440x1440 -> dst=181x173.
        let rect_o = crop_rect((500, 500), [-0.1, -0.15, 0.0, 0.0]).unwrap();
        let dst_o = crop_target_size((500, 500), rect_o, [-0.1, -0.15, 0.0, 0.0], 72.0, 72.0);
        assert_eq!(dst_o, (181, 173));
    }
}

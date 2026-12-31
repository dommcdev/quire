//! Raster encodings used only by PDF export.

use std::io::Cursor;

use krilla::image::ImageColorspace;
use libjpeg_turbo_rs::{compress, probe, ColorSpace, Decoder, PixelFormat, Subsampling};
use png::{BitDepth, ColorType, Transformations};

/// Word switches from 2-tap point bilinear (`<= 419`) to separable Fant area
/// averaging (`>= 420`) on the source picture's largest dimension
/// (`r2x_thr418..421` probes).
pub(super) const LARGE_REGIME_MIN: u32 = 420;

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

/// Fast header-only dimensions for PNG and JPEG rasters that can enter Word's
/// large-regime downsampling path.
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
    }
    None
}

/// Header check for JPEG downsampling: skips CMYK, non-8-bit, and EXIF-rotated JPEGs.
pub(super) fn jpeg_resample_info(source: &[u8]) -> Option<((u32, u32), ImageColorspace)> {
    let info = probe(source).ok()?;
    if info.precision != 8 || info.exif_orientation.is_some_and(|o| o != 1) {
        return None;
    }
    let cs = match info.color_space {
        ColorSpace::Grayscale => ImageColorspace::Luma,
        ColorSpace::Rgb | ColorSpace::YCbCr => ImageColorspace::Rgb,
        _ => return None,
    };
    Some(((info.width as u32, info.height as u32), cs))
}

/// Header check for PNG downsampling: accepts non-animated 8-bit/palette PNGs
/// (excluding 16-bit and 1-bit grayscale, which Word keeps as 1-bit lossless).
pub(super) fn png_resample_info(source: &[u8]) -> Option<((u32, u32), bool)> {
    let mut decoder = png::Decoder::new(Cursor::new(source));
    decoder.set_transformations(Transformations::EXPAND);
    let reader = decoder.read_info().ok()?;
    let info = reader.info();
    if info.animation_control.is_some()
        || info.bit_depth == BitDepth::Sixteen
        || (info.color_type == ColorType::Grayscale && info.bit_depth == BitDepth::One)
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

pub(super) fn jpeg(source: &[u8]) -> Option<Vec<u8>> {
    let decoder = Decoder::new(source).ok()?;
    // CMYK conversion and EXIF rotations have not been measured.
    if decoder
        .exif_orientation()
        .is_some_and(|orientation| orientation != 1)
    {
        return None;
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
            ((u1 >> 16) as usize).min(src_w - 1),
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
                if f1 > 0 {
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
        let k1 = ((u1 >> 16) as usize).min(src_h - 1);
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
            if f1 > 0 {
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

/// Decode a JPEG, downsample with Word's large-regime Fant box filter, and
/// re-encode baseline quality 75 (4:2:0 for RGB, grayscale for L).
pub(super) fn jpeg_resized(source: &[u8], dst: (u32, u32)) -> Option<Vec<u8>> {
    let decoder = Decoder::new(source).ok()?;
    if decoder.exif_orientation().is_some_and(|o| o != 1) {
        return None;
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
        fant_box_resize::<1>(&image.data, image.width as u32, image.height as u32, dst.0, dst.1)
    } else {
        fant_box_resize::<3>(&image.data, image.width as u32, image.height as u32, dst.0, dst.1)
    };
    compress(&resized, dst.0 as usize, dst.1 as usize, format, 75, subsampling).ok()
}

/// Decode a PNG, downsample with Word's large-regime Fant box filter, and return
/// `(rgb, Option<alpha>)` ready for PDF export (black-matte floor-premultiplied
/// when alpha is present).
///
/// Word's resampled RGBA chain (`r2x_fl`, `r2x_aconst`, real Word PDFs):
/// 1. Half-up premultiply `p = (rgb * a + 127) / 255`.
/// 2. Resample `p` and `a` independently with H-then-V Fant box filter.
/// 3. Unpremultiply with 16.16 reciprocal `u = min(255, (q * ((255 << 16) / a)) >> 16)`.
/// 4. Floor-premultiply for PDF `/Matte [0 0 0]`: `main = (u * a) / 255`.
pub(super) fn png_resized(source: &[u8], dst: (u32, u32)) -> Result<(Vec<u8>, Option<Vec<u8>>), String> {
    let mut decoder = png::Decoder::new(Cursor::new(source));
    decoder.set_transformations(Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let data = &buf[..frame.buffer_size()];
    let (src_w, src_h) = (frame.width, frame.height);

    match frame.color_type {
        ColorType::Rgb => {
            Ok((fant_box_resize::<3>(data, src_w, src_h, dst.0, dst.1), None))
        }
        ColorType::Grayscale => {
            let mut rgb = Vec::with_capacity(data.len() * 3);
            for &g in data {
                rgb.extend_from_slice(&[g, g, g]);
            }
            Ok((fant_box_resize::<3>(&rgb, src_w, src_h, dst.0, dst.1), None))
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
                return Ok((fant_box_resize::<3>(&rgb, src_w, src_h, dst.0, dst.1), None));
            }
            let mut pm_rgb = Vec::with_capacity(px_count * 3);
            let mut src_alpha = Vec::with_capacity(px_count);
            for p in data.chunks_exact(comps) {
                let a = u16::from(p[comps - 1]);
                let c = if comps == 2 { [p[0]; 3] } else { [p[0], p[1], p[2]] };
                pm_rgb.extend(c.map(|v| ((u16::from(v) * a + 127) / 255) as u8));
                src_alpha.push(p[comps - 1]);
            }
            let mut q = fant_box_resize::<3>(&pm_rgb, src_w, src_h, dst.0, dst.1);
            let smask = fant_box_resize::<1>(&src_alpha, src_w, src_h, dst.0, dst.1);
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

        let (rgb, alpha) = png_resized(src, dst).unwrap();
        let alpha = alpha.unwrap();
        assert_eq!(rgb.len(), 333 * 12 * 3);
        assert_eq!(alpha.len(), 333 * 12);

        // Measured in r2x_fl.word.pdf (xref 11 RGB, xref 12 SMask):
        // row 9 x=93 and row 2 x=226 test exact inv=(d<<16)/n and 16.16 unpremultiply.
        assert_eq!(&alpha[9 * 333 + 90..9 * 333 + 96], &[115, 139, 166, 190, 217, 217]);
        assert_eq!(&alpha[2 * 333 + 223..2 * 333 + 229], &[91, 115, 142, 166, 193, 218]);
        assert_eq!(&rgb[(9 * 333 + 93) * 3..(9 * 333 + 94) * 3], &[179, 148, 37]);
        assert_eq!(&rgb[(2 * 333 + 226) * 3..(2 * 333 + 227) * 3], &[32, 142, 57]);
    }
}

//! Raster encodings used only by PDF export.

use libjpeg_turbo_rs::{compress, ColorSpace, Decoder, PixelFormat, Subsampling};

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

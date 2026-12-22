use quire_formats::metafile::{decode_raster, raster_size};
use std::io::Cursor;

#[test]
fn tiff_pictures_keep_their_rgb_pixels_and_dimensions() {
    // Word embeds both table pictures at their original pixel dimensions.
    for (w, h) in [(193, 114), (35, 38)] {
        let rgb = image::RgbImage::from_pixel(w, h, image::Rgb([12, 34, 56]));
        let mut data = Cursor::new(Vec::new());
        rgb.write_to(&mut data, image::ImageFormat::Tiff).unwrap();
        assert_eq!(raster_size(data.get_ref()), Some((w, h)));
        let (width, height, pixels) = decode_raster(data.get_ref()).unwrap();
        assert_eq!((width, height), (w, h));
        assert_eq!(pixels, [12, 34, 56, 255].repeat((w * h) as usize));
    }
}

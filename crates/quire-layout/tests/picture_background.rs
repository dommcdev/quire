use quire_layout::geom::picture_pixels;
use quire_model::{ImageAdjust, PictureBackground};

#[test]
fn picture_fill_shows_only_through_transparent_pixels() {
    // Word modes 12 and 15: sampled blue at the top and bottom of the picture;
    // an opaque white part of the same image stays white.
    let background = PictureBackground::new([0.0, 1.0, 0.0], &[(0.25, 0x9bc4f6ff), (0.75, 0xe0ebfbff)]);
    let adjust = ImageAdjust { background, ..Default::default() };
    let pixels = [0x00000000u32, 0xffffffff, 0x00000000, 0xffffffff].into_iter().flat_map(u32::to_be_bytes).collect();
    let (_, _, out) = picture_pixels(&adjust, 2, 2, pixels);
    assert_eq!(out, [155, 196, 246, 255, 255, 255, 255, 255, 224, 235, 251, 255, 255, 255, 255, 255]);
}

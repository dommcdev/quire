use quire_layout::picture::whole_pixels;

#[test]
fn word_rounds_the_kept_size_and_clamps_the_origin() {
    // Word PDF image widths and the first retained source column, measured
    // with a two-colour 16 px bitmap at either side of a half-pixel crop.
    for (l, r, start, width) in [
        (9374, 0, 1, 15),
        (9375, 0, 1, 15),
        (9376, 0, 2, 14),
        (9375, 3125, 2, 14),
        (12000, 5000, 2, 13),
    ] {
        let crop = [l as f32 / 100_000.0, 0.17, r as f32 / 100_000.0, 0.09];
        let [x, y, right, bottom] = whole_pixels(crop, (16, 12));
        assert_eq!(x * 16.0, start as f32);
        assert_eq!((1.0 - x - right) * 16.0, width as f32);
        assert_eq!((y * 12.0, bottom * 12.0), (2.0, 1.0));
    }
}

#[test]
fn word_keeps_41_pixels_for_a_41_49486_pixel_region() {
    let [x, _, right, _] = whole_pixels([0.09616, 0.0, 0.17586, 0.0], (57, 34));
    assert!(((1.0 - x - right) * 57.0 - 41.0).abs() < 0.001);
}

#[allow(dead_code)]
#[path = "../src/officeart.rs"]
mod officeart;

#[test]
fn legacy_picture_contrast_and_brightness() {
    // Word maps black to grey 205 with gain 0.30 and brightness offset 0.35.
    let mut data = vec![15, 0, 4, 0xf0, 20, 0, 0, 0, 0x23, 0, 11, 0xf0, 12, 0, 0, 0];
    for (id, value) in [(0x0108u16, 19661i32), (0x0109, 22938)] {
        data.extend(id.to_le_bytes());
        data.extend(value.to_le_bytes());
    }
    let mut shapes = Vec::new();
    officeart::shapes(&data, &mut shapes);
    let mut pixel = [0, 0, 0, 255];
    shapes[0].adjust.apply(&mut pixel, true);
    assert_eq!(pixel, [205, 205, 205, 255]);
}

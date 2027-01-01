use quire_model::ImageAdjust;

fn adjusted(adjust: ImageAdjust, rgb: [u8; 3]) -> [u8; 3] {
    let mut px = [rgb[0], rgb[1], rgb[2], 255];
    adjust.apply(&mut px, true);
    [px[0], px[1], px[2]]
}

#[test]
fn greyscale_brightness_and_contrast_match_word() {
    // Flat patches printed in Word (lum-gray.docx, lum2.docx, lum4.docx).
    let grey = ImageAdjust { gray: true, ..Default::default() };
    assert_eq!(adjusted(grey, [255, 255, 0]), [236; 3]);
    assert_eq!(adjusted(grey, [0, 255, 255]), [200; 3]);
    assert_eq!(adjusted(grey, [200, 100, 50]), [117; 3]);

    let bright = |b: f32| ImageAdjust { bright: b, ..Default::default() };
    assert_eq!(adjusted(bright(-0.2), [119; 3]), [67; 3]);
    assert_eq!(adjusted(bright(0.7), [0; 3]), [178; 3]);
    assert_eq!(adjusted(bright(0.333), [0; 3]), [84; 3]);

    let contrast = |c: f32| ImageAdjust { contrast: c, ..Default::default() };
    assert_eq!(adjusted(contrast(0.4), [102; 3]), [84; 3]);
    assert_eq!(adjusted(contrast(0.4), [204; 3]), [254; 3]);
    assert_eq!(adjusted(contrast(0.7), [128; 3]), [129; 3]);
    assert_eq!(adjusted(contrast(-0.4), [68; 3]), [91; 3]);

    let both = ImageAdjust { bright: 0.2, contrast: 0.2, ..Default::default() };
    assert_eq!(adjusted(both, [34; 3]), [67; 3]);
    let both = ImageAdjust { bright: 0.4, contrast: 0.4, ..Default::default() };
    assert_eq!(adjusted(both, [0; 3]), [50; 3]);
}

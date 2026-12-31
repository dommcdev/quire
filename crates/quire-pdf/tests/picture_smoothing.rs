//! Of enlarged pictures, only JPEGs are smoothed; the pixels of others stay sharp (measured in Word).

use quire_layout::Engine;
use quire_model::*;

/// 2×2 pixels.
const PNG: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x02\x00\x00\x00\x02\x08\x02\x00\x00\x00\xfd\xd4\x9a\x73\x00\x00\x00\x16\x49\x44\x41\x54\x78\xda\x63\x64\xf8\xff\xff\x3f\x03\x03\xc3\x7f\x06\x06\x06\x06\x06\x00\x26\xf5\x03\xfe\x1a\x42\x50\x00\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";
const JPEG: &[u8] = b"\xff\xd8\xff\xe0\x00\x10\x4a\x46\x49\x46\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00\xff\xdb\x00\x43\x00\x50\x37\x3c\x46\x3c\x32\x50\x46\x41\x46\x5a\x55\x50\x5f\x78\xc8\x82\x78\x6e\x6e\x78\xf5\xaf\xb9\x91\xc8\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xdb\x00\x43\x01\x55\x5a\x5a\x78\x69\x78\xeb\x82\x82\xeb\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xc0\x00\x11\x08\x00\x02\x00\x02\x03\x01\x22\x00\x02\x11\x01\x03\x11\x01\xff\xc4\x00\x15\x00\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x04\xff\xc4\x00\x19\x10\x00\x03\x00\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x03\x02\x11\x92\xff\xc4\x00\x14\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\xff\xc4\x00\x14\x11\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\xff\xda\x00\x0c\x03\x01\x00\x02\x11\x03\x11\x00\x3f\x00\x99\xd6\x89\xbd\x53\x3e\x98\x00\x0f\xff\xd9";

fn picture_pdf(data: &[u8]) -> Vec<u8> {
    let media = Media {
        name: "a".into(),
        mime: "image/png".into(),
        data: data.into(),
    };
    let mut doc = Document {
        media: vec![media].into(),
        ..Default::default()
    };
    let picture = Image {
        media: "a".into(),
        cx: 1_270_000,
        cy: 1_270_000,
        xfrm: [0, 0],
        effect: [0, 0, 0, 0],
        alt: None,
        crop: [0.0; 4],
        adjust: Default::default(),
        anchor: None,
        source_xml: None,
    };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Image(picture), &Default::default());
    doc.body = vec![Block::para(p)];
    let mut engine = Engine::new();
    let layout = engine.layout(&doc);
    quire_pdf::export(&doc, &layout, &mut engine).unwrap()
}

fn smoothed(data: &[u8]) -> bool {
    let pdf = picture_pdf(data);
    let has = |s: &[u8]| pdf.windows(s.len()).any(|w| w == s);
    assert!(has(b"/Subtype/Image") || has(b"/Subtype /Image"));
    has(b"/Interpolate true")
}

#[test]
fn only_jpegs_are_smoothed() {
    assert!(!smoothed(PNG));
    assert!(smoothed(JPEG));
}

#[test]
fn jpeg_is_reencoded_with_words_samples() {
    // e1_3, jpeg_grad_16x16: Word XObject 22, from SOS through EOI.
    let scan = b"\xff\xda\x00\x0c\x03\x01\x00\x02\x11\x03\x11\x00\x3f\x00\
        \x41\xe3\x3d\x0f\xfb\x52\xeb\xfd\x0b\x51\xff\x00\x5c\xff\x00\xf2\
        \xc9\x3f\xbc\x7f\xdb\xae\x97\x4f\xf1\xa6\x86\xa0\x1f\xb1\x6a\x1c\
        \x7a\xc6\x80\x7f\xe8\x75\xc9\xff\x00\xc2\x3c\x06\xa7\x76\x4a\x60\
        \x79\xcf\xff\x00\xa1\x1a\xd3\xb7\xd2\x0c\xc4\x22\x26\x23\x1f\xf8\
        \xf5\x6f\x8c\x58\x0c\xbe\x82\x9c\xae\xe4\xf6\x57\xdc\xbc\x9a\x86\
        \x0e\x75\xe5\xbe\xef\xa9\xff\xd9";
    let pdf = picture_pdf(include_bytes!("fixtures/word-gradient.jpg"));
    assert!(pdf.windows(scan.len()).any(|bytes| bytes == scan));
}

#[test]
fn png_uses_words_premultiplied_samples_and_black_matte() {
    // e37, s4_t1: Word XObjects 11 (RGB) and 12 (alpha), both uncompressed.
    let rgb = b"\x9c\x30\x91\x1e\x51\x3d\x60\x37\x7f\x10\x3a\x34\x08\x02\x01\x42\
        \x2c\x44\x55\x8b\x4e\x4d\x90\x4f\x0b\x07\x07\x3f\x02\x3e\x53\xaf\
        \x17\x9c\x9e\x25\x35\x5f\x1c\x27\x30\x0c\x4b\x2f\x37\x8a\x17\x2d";
    let alpha = b"\xa6\x58\x85\xb0\x0d\x93\xa6\xab\x0e\x55\xbd\xad\x74\x9a\x55\xf2";
    let pdf = picture_pdf(include_bytes!("fixtures/word-alpha.png"));
    for samples in [rgb.as_slice(), alpha.as_slice()] {
        let stream = [b"stream\n", samples, b"\nendstream"].concat();
        assert!(pdf.windows(stream.len()).any(|bytes| bytes == stream));
    }
    let matte = b"/Matte[0 0 0]";
    assert!(pdf.windows(matte.len()).any(|bytes| bytes == matte));
}

#[test]
fn large_png_downsamples_and_shares_dominant_target() {
    // r2x_fl.docx image2.png (500x12 RGBA) at cx=1_522_730, cy=114_300 -> 333x12.
    let data = include_bytes!("fixtures/word-downsample-rgba.png");
    let export_extents = |extents: &[(i64, i64)]| {
        let media = Media { name: "a".into(), mime: "image/png".into(), data: data.as_slice().into() };
        let mut doc = Document { media: vec![media].into(), ..Default::default() };
        let mut p = Paragraph::default();
        for &(cx, cy) in extents {
            let picture = Image {
                media: "a".into(),
                cx,
                cy,
                xfrm: [0, 0],
                effect: [0, 0, 0, 0],
                alt: None,
                crop: [0.0; 4],
                adjust: Default::default(),
                anchor: None,
                source_xml: None,
            };
            p.insert_object(p.text.len(), Inline::Image(picture), &Default::default());
        }
        doc.body = vec![Block::para(p)];
        let mut engine = Engine::new();
        let layout = engine.layout(&doc);
        quire_pdf::export(&doc, &layout, &mut engine).unwrap()
    };
    let has = |pdf: &[u8], needle: &[u8]| pdf.windows(needle.len()).any(|w| w == needle);

    // Single shrunk drawing emits 333x12 with a black-matte soft mask.
    let shrunk = export_extents(&[(1_522_730, 114_300)]);
    assert!(has(&shrunk, b"/Width 333"));
    assert!(has(&shrunk, b"/Height 12"));
    assert!(has(&shrunk, b"/Matte[0 0 0]"));
    assert!(!has(&shrunk, b"/Width 500"));

    // Adding an unshrunk drawing (500x12 dominates 333x12) keeps a single 500x12 XObject.
    let shared = export_extents(&[(1_522_730, 114_300), (2_540_000, 114_300)]);
    assert!(has(&shared, b"/Width 500"));
    assert!(!has(&shared, b"/Width 333"));
}

#[test]
fn palettes_gif_masks_and_one_bit_grey_match_word() {
    let has = |pdf: &[u8], needle: &[u8]| pdf.windows(needle.len()).any(|w| w == needle);

    // r3_p6f_0: 16x16=256 (<=265) palette PNG expands to /DeviceRGB; 32x32=1024 stays /Indexed.
    let tiny_pal = picture_pdf(include_bytes!("fixtures/word-palette-16x16.png"));
    assert!(has(&tiny_pal, b"/ColorSpace/DeviceRGB") || has(&tiny_pal, b"/ColorSpace /DeviceRGB"));
    assert!(!has(&tiny_pal, b"/Indexed"));

    let big_pal = picture_pdf(include_bytes!("fixtures/word-palette-32x32.png"));
    assert!(has(&big_pal, b"/Indexed/DeviceRGB") || has(&big_pal, b"/Indexed /DeviceRGB"));

    // r3_p6e_0 image0.gif (40x30 with tRNS): /Indexed /DeviceRGB 3 with white transparent entry
    // and 1-bit /DeviceGray /SMask (no /Matte).
    let gif_pdf = picture_pdf(include_bytes!("fixtures/word-gif-trns.gif"));
    assert!(has(&gif_pdf, b"/Indexed/DeviceRGB 3") || has(&gif_pdf, b"/Indexed /DeviceRGB 3"));
    assert!(has(&gif_pdf, b"/ColorSpace/DeviceGray") || has(&gif_pdf, b"/ColorSpace /DeviceGray"));
    assert!(has(&gif_pdf, b"/BitsPerComponent 1"));
    assert!(!has(&gif_pdf, b"/Matte"));

    // 1-bit opaque greyscale PNG stays /DeviceGray 1 bpc lossless (r3_p6e_0).
    let mut one_bit_png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut one_bit_png, 8, 2);
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(png::BitDepth::One);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[0b1010_0101, 0b0101_1010]).unwrap();
    }
    let gray1 = picture_pdf(&one_bit_png);
    assert!(has(&gray1, b"/ColorSpace/DeviceGray") || has(&gray1, b"/ColorSpace /DeviceGray"));
    assert!(has(&gray1, b"/BitsPerComponent 1"));
    assert!(has(&gray1, b"stream\n\xa5\x5a\nendstream"));
}

#[test]
fn cropped_pictures_keep_words_slice_and_format() {
    let export_cropped = |data: &[u8], crop: [f32; 4]| {
        let media = Media {
            name: "a".into(),
            mime: "image/png".into(),
            data: data.into(),
        };
        let mut doc = Document {
            media: vec![media].into(),
            ..Default::default()
        };
        let picture = Image {
            media: "a".into(),
            cx: 2_540_000,
            cy: 2_540_000,
            xfrm: [0, 0],
            effect: [0, 0, 0, 0],
            alt: None,
            crop,
            adjust: Default::default(),
            anchor: None,
            source_xml: None,
        };
        let mut p = Paragraph::default();
        p.insert_object(0, Inline::Image(picture), &Default::default());
        doc.body = vec![Block::para(p)];
        let mut engine = Engine::new();
        let layout = engine.layout(&doc);
        quire_pdf::export(&doc, &layout, &mut engine).unwrap()
    };
    let has = |pdf: &[u8], needle: &[u8]| pdf.windows(needle.len()).any(|w| w == needle);

    // Cropped JPEG stays Q75 /DCTDecode with /Interpolate true (lo/ooxmlexport__ImageCrop.docx).
    let cropped_jpg = export_cropped(
        include_bytes!("fixtures/word-gradient.jpg"),
        [0.125, 0.25, 0.125, 0.0],
    );
    assert!(has(&cropped_jpg, b"/Width 12"));
    assert!(has(&cropped_jpg, b"/Height 12"));
    assert!(has(&cropped_jpg, b"/DCTDecode"));
    assert!(has(&cropped_jpg, b"/Interpolate true"));

    // Cropped RGBA PNG uses black-matte floor premultiplication (r3_p7_*).
    let cropped_rgba = export_cropped(
        include_bytes!("fixtures/word-alpha.png"),
        [0.25, 0.25, 0.25, 0.25],
    );
    assert!(has(&cropped_rgba, b"/Width 2"));
    assert!(has(&cropped_rgba, b"/Height 2"));
    assert!(has(&cropped_rgba, b"/Matte[0 0 0]"));

    // Cropped GIF (>265 cropped px) keeps /Indexed /DeviceRGB and 1-bit /SMask (test_GIF_ImageCrop).
    let cropped_gif = export_cropped(
        include_bytes!("fixtures/word-gif-trns.gif"),
        [0.1, 0.1, 0.1, 0.1],
    );
    assert!(has(&cropped_gif, b"/Width 32"));
    assert!(has(&cropped_gif, b"/Height 24"));
    assert!(has(&cropped_gif, b"/Indexed/DeviceRGB 3") || has(&cropped_gif, b"/Indexed /DeviceRGB 3"));
    assert!(has(&cropped_gif, b"/BitsPerComponent 1"));
    assert!(!has(&cropped_gif, b"/Matte"));

    // Half-up tie recovery on P7 crop width: 3040*(1 - 0.04912 - 0.57646) = 1138.2368 -> 1138
    // (lo/ooxmlexport__tdf107020.docx); 2000*(1 - 0.21806 - 0.58269) = 398.5 -> 399 (web/23d7a0d6ece9).
    let mut wide_png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut wide_png, 2000, 1);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&vec![128u8; 2000 * 3]).unwrap();
    }
    let tie_pdf = export_cropped(&wide_png, [0.21806, 0.0, 0.58269, 0.0]);
    assert!(has(&tie_pdf, b"/Width 399"));
}

#[test]
fn a_damaged_picture_does_not_stop_the_export() {
    let files: [&[u8]; 3] = [include_bytes!("fixtures/word-alpha.png"), include_bytes!("fixtures/word-gif-trns.gif"), include_bytes!("fixtures/word-gradient.jpg")];
    for (file, crop) in files.iter().flat_map(|f| [(f, [0.0; 4]), (f, [0.25, 0.25, 0.25, 0.0])]) {
        for len in [file.len() / 2, file.len() * 9 / 10] {
            let media = Media { name: "a".into(), mime: "image/png".into(), data: file[..len].into() };
            let mut doc = Document { media: vec![media].into(), ..Default::default() };
            let picture = Image { media: "a".into(), cx: 2_540_000, cy: 2_540_000, xfrm: [0, 0], effect: [0; 4], alt: None, crop, adjust: Default::default(), anchor: None, source_xml: None };
            let mut p = Paragraph::default();
            p.insert_object(0, Inline::Image(picture), &Default::default());
            doc.body = vec![Block::para(p)];
            let mut engine = Engine::new();
            let layout = engine.layout(&doc);
            assert!(quire_pdf::export(&doc, &layout, &mut engine).is_ok());
        }
    }
}

#[test]
fn cropped_and_downsampled_large_png_matches_word_lab() {
    // Word lab cds_b_only, cds_t_int, cds_outward: 500x500 impulse PNG.
    let mut raw = vec![255u8; 500 * 500 * 3];
    for y in (0..500).step_by(25) {
        for x in 0..250 {
            let i = (y * 500 + x) * 3;
            raw[i..i + 3].fill(0);
        }
    }
    let mut png_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png_bytes, 500, 500);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&raw).unwrap();
    }
    let export_case = |cx: i64, cy: i64, crop: [f32; 4]| {
        let media = Media {
            name: "a".into(),
            mime: "image/png".into(),
            data: png_bytes.clone().into(),
        };
        let mut doc = Document {
            media: vec![media].into(),
            ..Default::default()
        };
        let picture = Image {
            media: "a".into(),
            cx,
            cy,
            xfrm: [0, 0],
            effect: [0, 0, 0, 0],
            alt: None,
            crop,
            adjust: Default::default(),
            anchor: None,
            source_xml: None,
        };
        let mut p = Paragraph::default();
        p.insert_object(0, Inline::Image(picture), &Default::default());
        doc.body = vec![Block::para(p)];
        let mut engine = Engine::new();
        let layout = engine.layout(&doc);
        quire_pdf::export(&doc, &layout, &mut engine).unwrap()
    };
    let has = |pdf: &[u8], needle: &[u8]| pdf.windows(needle.len()).any(|w| w == needle);

    // cds_b_only: b=20000 at 1440x1152 twips -> 199x159.
    let b_only = export_case(1440 * 635, 1152 * 635, [0.0, 0.0, 0.0, 0.2]);
    assert!(has(&b_only, b"/Width 199"));
    assert!(has(&b_only, b"/Height 159"));

    // cds_t_int: t=25000 at 1440x1085 twips -> 199x150 (full_h=200, exact integer shift 50).
    let t_int = export_case(1440 * 635, 1085 * 635, [0.0, 0.25, 0.0, 0.0]);
    assert!(has(&t_int, b"/Width 199"));
    assert!(has(&t_int, b"/Height 150"));

    // cds_outward: l=-10000, t=-15000 at 1440x1440 twips -> 181x173.
    let outward = export_case(1440 * 635, 1440 * 635, [-0.1, -0.15, 0.0, 0.0]);
    assert!(has(&outward, b"/Width 181"));
    assert!(has(&outward, b"/Height 173"));
}

#[test]
fn stroke_only_shape_does_not_show_a_rectangular_picture() {
    let embeds_image = |fill| {
        let part = ShapePart {
            rect: [0.0, 0.0, 1.0, 1.0],
            rot: 0.0,
            flip_h: false,
            flip_v: false,
            geom: Geom::Paths(vec![(1.0, 1.0, "M0 0 L1 0 L0 1 Z".into(), fill, true)]),
            fill: None,
            line: Some(0x000000FF),
            line_w: 1.0,
            image: Some("a".into()),
            text: vec![],
            insets: [0.0; 4],
            v_align: VAlign::Top,
            fit_text: false,
            no_wrap: false,
            text_rot: 0.0,
            warp: None,
            effects: Default::default(),
        };
        let drawing = Drawing {
            cx: 1_270_000,
            cy: 1_270_000,
            anchor: None,
            parts: vec![part],
            chart_data: None,
            pad: [0.0; 4],
            source_xml: "".into(),
        };
        let mut p = Paragraph::default();
        p.insert_object(0, Inline::Shape(drawing.into()), &Default::default());
        let media = Media {
            name: "a".into(),
            mime: "image/png".into(),
            data: PNG.into(),
        };
        let doc = Document {
            body: vec![Block::para(p)],
            media: vec![media].into(),
            ..Default::default()
        };
        let mut engine = Engine::new();
        let layout = engine.layout(&doc);
        let pdf = quire_pdf::export(&doc, &layout, &mut engine).unwrap();
        let has = |s: &[u8]| pdf.windows(s.len()).any(|w| w == s);
        has(b"/Subtype/Image") || has(b"/Subtype /Image")
    };
    assert!(embeds_image(true));
    assert!(!embeds_image(false));
}

//! Of enlarged pictures, only JPEGs are smoothed; the pixels of others stay sharp (measured in Word).

use quire_layout::Engine;
use quire_model::*;

/// 2×2 pixels.
const PNG: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x02\x00\x00\x00\x02\x08\x02\x00\x00\x00\xfd\xd4\x9a\x73\x00\x00\x00\x16\x49\x44\x41\x54\x78\xda\x63\x64\xf8\xff\xff\x3f\x03\x03\xc3\x7f\x06\x06\x06\x06\x06\x00\x26\xf5\x03\xfe\x1a\x42\x50\x00\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";
const JPEG: &[u8] = b"\xff\xd8\xff\xe0\x00\x10\x4a\x46\x49\x46\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00\xff\xdb\x00\x43\x00\x50\x37\x3c\x46\x3c\x32\x50\x46\x41\x46\x5a\x55\x50\x5f\x78\xc8\x82\x78\x6e\x6e\x78\xf5\xaf\xb9\x91\xc8\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xdb\x00\x43\x01\x55\x5a\x5a\x78\x69\x78\xeb\x82\x82\xeb\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xc0\x00\x11\x08\x00\x02\x00\x02\x03\x01\x22\x00\x02\x11\x01\x03\x11\x01\xff\xc4\x00\x15\x00\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x04\xff\xc4\x00\x19\x10\x00\x03\x00\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x03\x02\x11\x92\xff\xc4\x00\x14\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\xff\xc4\x00\x14\x11\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\xff\xda\x00\x0c\x03\x01\x00\x02\x11\x03\x11\x00\x3f\x00\x99\xd6\x89\xbd\x53\x3e\x98\x00\x0f\xff\xd9";

fn smoothed(data: &[u8]) -> bool {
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
    let pdf = quire_pdf::export(&doc, &layout, &mut engine).unwrap();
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

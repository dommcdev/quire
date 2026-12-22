//! DrawingML WordArt on an arch or a circle: letters keep their size and spacing along the ellipse,
//! and all of it shrinks as if the text's ink stood out all round the shape. Also where Word draws
//! in-line shapes in text frames and in Word 2007 mode. Numbers measured in Word.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn drawing(w: f32, h: f32, text: &str, size: u16, warp: Option<&str>) -> Drawing {
    let props = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(size), ..Default::default() });
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: None,
        line: None,
        line_w: 0.0,
        image: None,
        text: if text.is_empty() { Vec::new() } else { vec![Block::para(Paragraph::new(text, props))] },
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: warp.map(Into::into),
        effects: ShapeEffects::default(),
    };
    Drawing { cx: units::pt_to_emu(w), cy: units::pt_to_emu(h), anchor: None, parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "<w:drawing><wps:wsp/></w:drawing>".into() }
}

fn holder(d: Drawing) -> Paragraph {
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    p
}

/// The middle of each letter's baseline in the shape's box, its turn and its size.
fn letters(d: Drawing) -> Vec<[f32; 4]> {
    let mut doc = Document::default();
    doc.body = vec![Block::para(holder(d))];
    let l = Engine::new().layout(&doc);
    let Some(Item::Shape { x, y, text, .. }) = l.pages[0].items.iter().find(|i| matches!(i, Item::Shape { .. })) else { panic!("no shape") };
    text.iter()
        .map(|t| {
            let Item::Label { style, .. } = &t.items[0] else { panic!("no letter") };
            [t.cx - x, t.cy - y, t.rot, style.size]
        })
        .collect()
}

#[track_caller]
fn near(got: [f32; 4], want: [f32; 4]) {
    assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.6), "{got:?} {want:?}");
}

#[test]
fn letters_keep_their_size_along_the_path() {
    let arch = letters(drawing(150.0, 150.0, "Hello", 20, Some("textArchUp")));
    assert_eq!(arch.len(), 5);
    near(arch[0], [8.2, 72.6, -87.9, 9.1]);
    near(arch[4], [10.3, 58.5, -75.7, 9.1]);
    // However flat the arch is, only the longer side counts for the size.
    assert!((letters(drawing(150.0, 10.0, "Hello", 20, Some("textArchUp")))[0][3] - 9.1).abs() < 0.1);
    near(letters(drawing(150.0, 150.0, "Hello", 60, Some("textArchUp")))[0], [21.3, 68.9, -83.6, 23.2]);
    // Down the left and along the bottom.
    near(letters(drawing(150.0, 80.0, "Hello", 20, Some("textArchDown")))[0], [5.2, 42.8, 82.6, 9.1]);
}

/// Where a 100x50pt shape is on the page.
fn place(mode: u8, pad: [f32; 4], framed: bool) -> (f32, f32) {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = mode;
    let mut p = holder(Drawing { pad, ..drawing(100.0, 50.0, "", 20, None) });
    if framed {
        p.props.extra = Some(r#"<w:framePr w:w="5000" w:h="2000" w:hRule="exact" w:wrap="around" w:vAnchor="page" w:hAnchor="page" w:x="2000" w:y="4000"/>"#.into());
    }
    doc.body = vec![Block::para(p), Block::para(Paragraph::new("Body", Arc::default()))];
    let l = Engine::new().layout(&doc);
    l.pages[0].items.iter().find_map(|i| if let Item::Shape { x, y, .. } = i { Some((*x, *y)) } else { None }).expect("a shape")
}

#[test]
fn older_modes_misplace_inline_shapes() {
    // The room for effects counts twice in Word 2007 mode.
    for (mode, dx, dy) in [(12, 18.0, 8.0), (14, 9.0, 4.0), (15, 9.0, 4.0)] {
        assert_eq!(place(mode, [9.0, 4.0, 9.0, 6.0], false), (72.0 + dx, 72.0 + dy), "mode {mode}");
    }
    // In a frame 200pt down the page, the body text's 72pt go missing before Word 2013.
    for (mode, y) in [(12, 128.0), (14, 128.0), (15, 200.0)] {
        assert_eq!(place(mode, [0.0; 4], true), (100.0, y), "mode {mode}");
    }
}

//! Automatic text in a shape has the colour of the shape's style, but on shading of its own it's
//! black or white as anywhere (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// The colour of text with `chars` in a box filled with `fill` whose style says `ink`.
fn color(ink: Option<u32>, fill: u32, chars: CharProps, shading: Option<u32>) -> u32 {
    let mut text = Paragraph::new("Text", Arc::new(chars));
    text.props.shading = shading.map(|c| Some(Rgb(c)));
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: Some(fill << 8 | 0xFF),
        line: None,
        line_w: 0.0,
        image: None,
        text: vec![Block::para(text)],
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects { ink: ink.map(Rgb), ..Default::default() },
    };
    let shape = Drawing { cx: 1_270_000, cy: 635_000, anchor: None, parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    let mut p = Paragraph::new("", Arc::default());
    p.insert_object(0, Inline::Shape(Arc::new(shape)), &Arc::default());
    let mut d = Document::default();
    Arc::make_mut(&mut d.styles).default_chars.color = None;
    d.styles_changed();
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    let text = l.pages[0].items.iter().find_map(|i| if let Item::Shape { text, .. } = i { Some(text) } else { None }).unwrap();
    let Item::Para(p) = &text[0].items[text[0].items.len() - 1] else { panic!() };
    let shaped = &p.layout.shaped;
    shaped.styles[shaped.clusters[0].style as usize].color.0
}

#[test]
fn automatic_text_has_the_colour_of_the_shapes_style() {
    let auto = CharProps::default;
    assert_eq!(color(None, 0xFFC000, auto(), None), 0);
    assert_eq!(color(None, 0, auto(), None), 0xFFFFFF);
    assert_eq!(color(Some(0xFF0000), 0xFFC000, auto(), None), 0xFF0000);
    assert_eq!(color(Some(0), 0, auto(), None), 0);
    assert_eq!(color(Some(0xFF0000), 0xFFC000, CharProps { color: Some(Color::Auto), ..auto() }, None), 0xFF0000);
    assert_eq!(color(Some(0xFF0000), 0xFFC000, CharProps { color: Some(Color::Rgb(Rgb(0xFF))), ..auto() }, None), 0xFF);
    // On shading of its own, or its paragraph's.
    assert_eq!(color(Some(0xFF0000), 0xFFC000, CharProps { shading: Some(Rgb(0xFFFF00)), ..auto() }, None), 0);
    assert_eq!(color(Some(0xFF0000), 0xFFC000, auto(), Some(0xFFFF00)), 0);
    assert_eq!(color(Some(0xFF0000), 0xFFC000, auto(), Some(0)), 0xFFFFFF);
}

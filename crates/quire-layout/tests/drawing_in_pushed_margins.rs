//! A drawing placed by the top and bottom margins goes by the body's edges, which a tall header or
//! footer pushes in; a floating table goes by the page's margins (measured in Word). A turned VML
//! shape is aligned by its box and the bounds of what's drawn of it.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn shape(geom: Geom, rot: f32, x: PosAlign, y: PosAlign) -> Document {
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot,
        flip_h: false,
        flip_v: false,
        geom,
        fill: Some(0xFF),
        line: None,
        line_w: 0.0,
        image: None,
        text: Vec::new(),
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    };
    let anchor = Anchor { wrap: Wrap::None, rel_x: AnchorRel::Margin, rel_y: AnchorRel::Margin, align_x: Some(x), align_y: Some(y), ..Default::default() };
    let d = Drawing { cx: units::pt_to_emu(300.0), cy: units::pt_to_emu(150.0), anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "<w:pict/>".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let s = Arc::make_mut(&mut doc.final_section);
    (s.page_w, s.page_h) = (12_240, 15_840);
    (s.margin_left, s.margin_right, s.margin_top, s.margin_bottom) = (1440, 1440, 1440, 1440);
    doc
}

fn placed(doc: &Document) -> (Page, f32, f32) {
    let page = Engine::new().layout(doc).pages[0].clone();
    let at = page.items.iter().find_map(|i| if let Item::Shape { x, y, .. } = i { Some((*x, *y)) } else { None }).expect("the shape");
    (page, at.0, at.1)
}

#[test]
fn a_tall_header_pushes_centred_drawings_down() {
    let rect = || Geom::Preset("rect".into(), Vec::new());
    let mut doc = shape(rect(), 0.0, PosAlign::Center, PosAlign::Center);
    assert!((placed(&doc).2 - (396.0 - 75.0)).abs() < 0.1);
    let line = || Block::para(Paragraph::new("hf", Arc::default()));
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks: (0..12).map(|_| line()).collect() });
    Arc::make_mut(&mut doc.final_section).headers.default = Some(0);
    let (page, _, y) = placed(&doc);
    assert!(page.header_bottom > 80.0);
    assert!((y - ((page.header_bottom + 720.0) / 2.0 - 75.0)).abs() < 0.1, "{y}");
}

#[test]
fn a_turned_shape_is_aligned_by_what_is_drawn() {
    let tri = || Geom::Paths(vec![(4.0, 1.0, "M 0 1 L 1 0 L 4 1 Z".into(), true, true)]);
    // The triangle turned 20° reaches 16.6pt left of its box and 21.1pt above it.
    let (_, x, y) = placed(&shape(tri(), 20.0, PosAlign::Start, PosAlign::Start));
    assert!((x - 72.0 - 16.6).abs() < 0.8 && (y - 72.0 - 21.1).abs() < 0.8, "{x} {y}");
    // One that stays inside its box when turned doesn't count.
    let small = Geom::Paths(vec![(4.0, 4.0, "M 1 1 L 2 1 L 2 3 L 1 3 Z".into(), true, true)]);
    let (_, x, y) = placed(&shape(small, 20.0, PosAlign::Start, PosAlign::Start));
    assert!((x - 72.0).abs() < 0.1 && (y - 72.0).abs() < 0.1, "{x} {y}");
}

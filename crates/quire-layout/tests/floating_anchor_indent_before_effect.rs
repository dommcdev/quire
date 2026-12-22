use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn make_box_doc(compat: u8, before_tw: i32, ind_l: i32, ind_r: i32, anchor: Anchor, pad: [f32; 4], prev_after: Option<i32>) -> Document {
    let mut doc = Document::default();
    doc.body.clear();
    Arc::make_mut(&mut doc.settings).compat_mode = compat;
    doc.final_section = Arc::new(Section {
        page_w: 12240,
        page_h: 15840,
        margin_top: 1440,
        margin_bottom: 1440,
        margin_left: 1440,
        margin_right: 1440,
        ..Section::default()
    });
    if let Some(after) = prev_after {
        let mut p1 = Paragraph::new("First", Arc::default());
        p1.props.space_after = Some(after);
        doc.body.push(Block::para(p1));
    }
    let mut p = Paragraph::new("Text", Arc::default());
    p.props.space_before = Some(before_tw);
    p.props.indent_left = (ind_l != 0).then_some(ind_l);
    p.props.indent_right = (ind_r != 0).then_some(ind_r);
    let sh = Drawing {
        cx: 1_270_000, // 100pt
        cy: 1_270_000, // 100pt
        anchor: Some(anchor),
        parts: vec![ShapePart {
            rect: [0.0, 0.0, 1.0, 1.0],
            rot: 0.0,
            flip_h: false,
            flip_v: false,
            geom: Geom::Preset("rect".into(), Vec::new()),
            fill: None,
            line: Some(0x000000FF),
            line_w: 1.0,
            image: None,
            text: Vec::new(),
            insets: [0.0; 4],
            v_align: VAlign::Top,
            fit_text: false,
            no_wrap: false,
            text_rot: 0.0,
            warp: None,
            effects: ShapeEffects::default(),
        }],
        chart_data: None,
        pad,
        source_xml: Arc::from(""),
    };
    p.insert_object(0, Inline::Shape(Arc::new(sh)), &Arc::default());
    doc.body.push(Block::para(p));
    doc
}

fn shape_xy(lay: &quire_layout::DocLayout) -> (f32, f32) {
    lay.pages[0]
        .items
        .iter()
        .find_map(|it| if let Item::Shape { x, y, .. } = it { Some((*x, *y)) } else { None })
        .expect("shape item")
}

#[test]
fn floating_anchor_indents_space_before_and_effect_extent_match_word() {
    let mut eng = Engine::new();
    let base_anchor = Anchor {
        wrap: Wrap::None,
        rel_x: AnchorRel::Column,
        rel_y: AnchorRel::Paragraph,
        ..Anchor::default()
    };

    // 1. Legacy (compatMode=14) column left/right align honors paragraph indents (left=72pt, right=36pt);
    // center and compatMode=15 ignore them (measured in Word).
    let a_left = Anchor { align_x: Some(PosAlign::Start), ..base_anchor.clone() };
    let a_right = Anchor { align_x: Some(PosAlign::End), ..base_anchor.clone() };
    let a_center = Anchor { align_x: Some(PosAlign::Center), ..base_anchor.clone() };

    let (x, _) = shape_xy(&eng.layout(&make_box_doc(14, 0, 1440, 720, a_left.clone(), [0.0; 4], None)));
    assert!((x - 144.0).abs() < 0.1, "compat14 left align expected 144, got {x}");
    let (x, _) = shape_xy(&eng.layout(&make_box_doc(15, 0, 1440, 720, a_left.clone(), [0.0; 4], None)));
    assert!((x - 72.0).abs() < 0.1, "compat15 left align expected 72, got {x}");

    let (x, _) = shape_xy(&eng.layout(&make_box_doc(14, 0, 1440, 720, a_right.clone(), [0.0; 4], None)));
    assert!((x - 404.0).abs() < 0.1, "compat14 right align expected 404, got {x}");
    let (x, _) = shape_xy(&eng.layout(&make_box_doc(15, 0, 1440, 720, a_right, [0.0; 4], None)));
    assert!((x - 440.0).abs() < 0.1, "compat15 right align expected 440, got {x}");

    let (x, _) = shape_xy(&eng.layout(&make_box_doc(14, 0, 1440, 720, a_center.clone(), [0.0; 4], None)));
    assert!((x - 256.0).abs() < 0.1, "compat14 center align expected 256, got {x}");

    // 2. relativeFrom="paragraph" anchors above w:spacing/@w:before (after prev space_after),
    // in both compatMode 14 and 15 (measured in Word).
    for compat in [14, 15] {
        let (_, y) = shape_xy(&eng.layout(&make_box_doc(compat, 1440, 0, 0, base_anchor.clone(), [0.0; 4], None)));
        assert!((y - 72.0).abs() < 0.1, "compat{compat} para1 before=72 expected y=72, got {y}");

        let lay_aft = eng.layout(&make_box_doc(compat, 0, 0, 0, base_anchor.clone(), [0.0; 4], Some(720)));
        let lay_bef = eng.layout(&make_box_doc(compat, 1440, 0, 0, base_anchor.clone(), [0.0; 4], Some(720)));
        let (_, y_aft) = shape_xy(&lay_aft);
        let (_, y_bef) = shape_xy(&lay_bef);
        assert!((y_bef - y_aft).abs() < 0.1, "compat{compat} para2 anchor must ignore extra space_before: {y_bef} vs {y_aft}");
    }

    // 3. wp:effectExtent [l=30, t=30, r=20, b=20]: unaligned posOffset has no shift; aligned axis
    // shifts the outer box; in compatMode 14 aligning either axis shifts both axes; axes with
    // rel_size skip effectExtent (measured in Word).
    let pad = [30.0, 30.0, 20.0, 20.0];
    let (x, y) = shape_xy(&eng.layout(&make_box_doc(14, 0, 0, 0, base_anchor.clone(), pad, None)));
    assert!((x - 72.0).abs() < 0.1 && (y - 72.0).abs() < 0.1, "unaligned expected (72,72), got ({x},{y})");

    let (x, y) = shape_xy(&eng.layout(&make_box_doc(14, 0, 0, 0, a_left.clone(), pad, None)));
    assert!((x - 102.0).abs() < 0.1 && (y - 102.0).abs() < 0.1, "compat14 align_x expected (102,102), got ({x},{y})");

    let (x, y) = shape_xy(&eng.layout(&make_box_doc(15, 0, 0, 0, a_left, pad, None)));
    assert!((x - 102.0).abs() < 0.1 && (y - 72.0).abs() < 0.1, "compat15 align_x expected (102,72), got ({x},{y})");

    let (x, _) = shape_xy(&eng.layout(&make_box_doc(15, 0, 0, 0, a_center, pad, None)));
    assert!((x - 261.0).abs() < 0.1, "compat15 center with l=30 r=20 expected 261, got {x}");

    let a_rel = Anchor {
        rel_x: AnchorRel::Page,
        rel_y: AnchorRel::Page,
        align_x: Some(PosAlign::Center),
        align_y: Some(PosAlign::Center),
        rel_size: [Some((RelSizeFrom::Page, 50_000)), Some((RelSizeFrom::Page, 50_000))],
        ..base_anchor
    };
    let (_, y) = shape_xy(&eng.layout(&make_box_doc(15, 0, 0, 0, a_rel, [0.0, 0.0, 0.0, 30.0], None)));
    assert!((y - 346.0).abs() < 0.1, "rel_size axis must skip effectExtent: expected (792-100)/2=346, got {y}");
}

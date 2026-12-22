use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn make_part(rect: [f32; 4], exact_line_twips: i32, auto_fit: bool) -> ShapePart {
    let mut line = Paragraph::new("Box", Arc::default());
    line.props.line = Some(LineSpacing::Exact(exact_line_twips));
    line.props.space_before = Some(0);
    line.props.space_after = Some(0);
    ShapePart {
        rect,
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: None,
        line: None,
        line_w: 0.0,
        image: None,
        text: vec![Block::para(line)],
        insets: [7.2, 3.6, 7.2, 3.6],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects { auto_fit_height: auto_fit, ..Default::default() },
    }
}

fn layout_group(cx_pt: f32, cy_pt: f32, anchor: Anchor, parts: Vec<ShapePart>) -> (f32, f32, f32, f32, Vec<[f32; 4]>) {
    let drawing = Drawing {
        cx: units::pt_to_emu(cx_pt),
        cy: units::pt_to_emu(cy_pt),
        anchor: Some(anchor),
        parts,
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "<w:pict><v:group/></w:pict>".into(),
    };
    let mut p = Paragraph::new("", Arc::default());
    p.insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    layout.pages[0]
        .items
        .iter()
        .find_map(|it| match it {
            Item::Shape { x, y, w, h, drawing, .. } => {
                Some((*x, *y, *w, *h, drawing.parts.iter().map(|pt| pt.rect).collect()))
            }
            _ => None,
        })
        .expect("expected laid-out shape")
}

#[test]
fn vml_group_with_autofit_child_tightens_bounds_and_scales_rel_size() {
    // 1. Unaligned absolute group without rel_size: tightens to child bbox and shifts x/y by min child offset.
    // Group 400x300pt at (50, 100); single auto-fit child at [0.125, 0.1667, 0.375, 0.3333] with 20pt exact line + 7.2pt insets = 27.2pt.
    let a1 = Anchor {
        x: units::pt_to_emu(50.0),
        y: units::pt_to_emu(100.0),
        rel_x: AnchorRel::Page,
        rel_y: AnchorRel::Page,
        ..Default::default()
    };
    let (x, y, w, h, rects) = layout_group(400.0, 300.0, a1, vec![make_part([0.125, 1.0 / 6.0, 0.375, 1.0 / 3.0], 400, true)]);
    assert!((x - 100.0).abs() < 0.1, "expected x=100, got {x}");
    assert!((y - 150.0).abs() < 0.1, "expected y=150, got {y}");
    assert!((w - 150.0).abs() < 0.1, "expected w=150, got {w}");
    assert!((h - 27.2).abs() < 0.1, "expected h=27.2, got {h}");
    assert!((rects[0][0]).abs() < 1e-3 && (rects[0][1]).abs() < 1e-3);

    // 2. Relative-sized group (612 x 623.05pt) with auto-fit top & bottom children and fixed middle child:
    // Tightens children horizontally to [0..612] and vertically to [0..623.05] while keeping auto-fit children at fitted height (Word).
    let a2 = Anchor {
        rel_x: AnchorRel::Page,
        rel_y: AnchorRel::Margin,
        align_x: Some(PosAlign::Center),
        align_y: Some(PosAlign::Center),
        rel_size: [Some((RelSizeFrom::Page, 100_000)), Some((RelSizeFrom::Margin, 100_000))],
        ..Default::default()
    };
    let parts = vec![
        make_part([1800.0 / 12239.0, 0.0, 8638.0 / 12239.0, 916.0 / 12960.0], 400, true),
        make_part([6494.0 / 12239.0, 9720.0 / 12960.0, 4998.0 / 12239.0, 1298.0 / 12960.0], 1104, true),
        make_part([1800.0 / 12239.0, 854.0 / 12960.0, 8638.0 / 12239.0, 7268.0 / 12960.0], 400, false),
    ];
    let (x, _y, w, h, rects) = layout_group(612.0, 623.05, a2, parts);
    assert!(x.abs() < 0.1, "expected x=0, got {x}");
    assert!((w - 612.0).abs() < 0.1);
    assert!((h - 623.05).abs() < 0.1);
    // Child 0 starts at x=0, width 8638/9692 of 612pt, height 27.2pt.
    assert!(rects[0][0].abs() < 1e-3);
    assert!((rects[0][2] * w - 8638.0 / 9692.0 * 612.0).abs() < 0.2);
    assert!((rects[0][3] * h - 27.2).abs() < 0.1);
    // Child 1 right-touches 612pt, height 55.2 + 7.2 = 62.4pt, bottom-touches 623.05pt.
    assert!(((rects[1][0] + rects[1][2]) * w - 612.0).abs() < 0.2);
    assert!((rects[1][3] * h - 62.4).abs() < 0.1);
    assert!(((rects[1][1] + rects[1][3]) * h - 623.05).abs() < 0.2);
    // Child 2 scales with remaining vertical span (623.05 - 62.4) / 0.75.
    let scale = (623.05 - 62.4) / 0.75;
    assert!((rects[2][1] * h - (854.0 / 12960.0) * scale).abs() < 0.2);
    assert!((rects[2][3] * h - (7268.0 / 12960.0) * scale).abs() < 0.2);
}

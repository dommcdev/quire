use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn rectangle(extent: [i64; 2], anchor: Anchor, on_side: bool) -> Inline {
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: None,
        line: None,
        line_w: 1.0,
        image: None,
        text: Vec::new(),
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects { on_side, ..Default::default() },
    };
    Inline::Shape(Arc::new(Drawing { cx: extent[0], cy: extent[1], anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "<w:drawing/>".into() }))
}

/// Where a floating drawing is drawn (left, top, width, height), offset from its column and paragraph
/// at the top of a page with margins of an inch.
fn drawn(extent: [i64; 2], offset: [i64; 2], on_side: bool) -> [f32; 4] {
    let anchor = Anchor {
        x: offset[0],
        y: offset[1],
        rel_x: AnchorRel::Column,
        rel_y: AnchorRel::Paragraph,
        wrap: Wrap::None,
        ..Default::default()
    };
    let mut p = Paragraph::new("", Default::default());
    p.insert_object(0, rectangle(extent, anchor, on_side), &Default::default());
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let section = Arc::make_mut(&mut doc.final_section);
    (section.margin_left, section.margin_top) = (1440, 1440);
    let layout = Engine::new().layout(&doc);
    let shape = layout.pages[0].items.iter().find_map(|it| if let Item::Shape { x, y, w, h, .. } = it { Some([*x, *y, *w, *h]) } else { None });
    shape.expect("a shape")
}

#[test]
fn a_shapes_size_and_offset_are_cut_to_whole_twips() {
    // Word 16.0.20729: tdf113258 is 226.5 × 58.1pt (738188 EMU are 1162.5 twips), and tdf121659 is
    // 85.8 × 69.1pt (1716.5 and 1382.4 twips), 297.75pt right of its column (5955.8 twips).
    for (extent, offset, word) in [
        ([2876550, 738188], [0, 0], [72.0, 72.0, 226.5, 58.1]),
        ([1089965, 877824], [3781933, 0], [369.75, 72.0, 85.8, 69.1]),
    ] {
        let quire = drawn(extent, offset, false);
        assert!(quire.iter().zip(word).all(|(a, b)| (a - b).abs() < 0.001), "{quire:?} instead of {word:?}");
    }
}

#[test]
fn a_shape_on_its_side_has_that_box_cut_to_whole_twips() {
    // Word 16.0.20729 draws this one, turned by 270°, at 434.2, 34.6pt from its reference, 36.05 × 27.5pt
    // large. Its upright box has the same centre.
    let quire = drawn([349460, 458177], [5569287, 385579], true);
    let word = [72.0 + 438.475, 72.0 + 30.325, 27.5, 36.05];
    assert!(quire.iter().zip(word).all(|(a, b)| (a - b).abs() < 0.001), "{quire:?} instead of {word:?}");
}

#[test]
fn text_frames_are_a_twip_short_of_their_place_but_not_below_text() {
    // Word 16.0.20729: the picture in the frame of testHeaderImageAlignment is at 57.25, 36.0pt.
    // One placed below the text keeps its whole offset (fdo76934's `w:y="1"`).
    let place = |attrs: &str| {
        let mut p = Paragraph::new("A", Default::default());
        p.props.space_before = Some(0);
        p.props.extra = Some(format!("<w:framePr w:w=\"2000\" w:wrap=\"around\" w:hAnchor=\"page\" {attrs}/>").into());
        let mut doc = Document::default();
        doc.body = vec![Block::para(p), Block::para(Paragraph::new("B", Default::default()))];
        let section = Arc::make_mut(&mut doc.final_section);
        (section.margin_left, section.margin_top) = (1440, 1440);
        let layout = Engine::new().layout(&doc);
        layout.pages[0].items.iter().find_map(|it| if let Item::Para(p) = it { (p.path[0] == 0).then_some([p.x, p.oy]) } else { None }).unwrap()
    };
    let near = |a: [f32; 2], b: [f32; 2]| assert!((a[0] - b[0]).abs() < 0.006 && (a[1] - b[1]).abs() < 0.006, "{a:?} instead of {b:?}");
    near(place("w:vAnchor=\"page\" w:x=\"1146\" w:y=\"721\""), [57.25, 36.0]);
    near(place("w:vAnchor=\"text\" w:x=\"1146\" w:y=\"1\""), [57.25, 72.05]);
}

#[test]
fn text_starts_at_an_objects_edge_in_whole_twips_and_dots_of_the_page() {
    // Word 16.0.20729: margin, offset, width and distance, and the dot (of 1/600 inch) text starts at.
    for (margin, x, w, dist, dot) in [(1417, 152, 813_988, 0, 1124), (1134, 0, 579_120, 0, 853), (1417, 0, 681_440, 114_300, 1113)] {
        let anchor = Anchor { x, dist: [0, 0, dist, dist], rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, wrap: Wrap::Square, ..Default::default() };
        let mut p = Paragraph::new("lorem ipsum", Default::default());
        p.insert_object(0, rectangle([w, 1_200_000], anchor, false), &Default::default());
        let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
        Arc::make_mut(&mut doc.final_section).margin_left = margin;
        let layout = Engine::new().layout(&doc);
        let start = layout.pages[0].items.iter().find_map(|it| if let Item::Para(pp) = it { Some(pp.edge() + pp.layout.printed(0).glyphs[0].x) } else { None });
        assert_eq!(start, Some(dot), "{margin} {x} {w} {dist}");
    }
}

#[test]
fn text_boxes_keep_whole_twips_from_their_outline() {
    // Word 16.0.20729: r5box_m15 (0.75 and 2.25 pt) and tdf104354 (3240 EMU), with an inset of 7.2 pt.
    let Inline::Shape(d) = rectangle([914400, 914400], Anchor::default(), false) else { unreachable!() };
    for (outline, twips) in [(9525, 151), (28575, 166), (3240, 147)] {
        let mut part = d.parts[0].clone();
        (part.insets, part.effects.text_box) = ([7.2; 4], Some(TextBox::default()));
        (part.line, part.line_w) = (Some(0xFF), outline as f32 / 12700.0);
        assert_eq!(part.text_room().map(|i| (i * 20.0).round()), [twips as f32; 4]);
        (part.line, part.effects.text_box) = (None, Some(TextBox { hidden_line: part.line_w, grouped: false }));
        assert_eq!(part.text_room().map(|i| (i * 20.0).round()), [twips as f32; 4]);
    }
}

#[test]
fn room_left_in_a_text_box_moves_its_last_baseline() {
    // Word 16.0.20729: tdf129888dml, in Word 2010's mode, prints on dot 6277 (753.36 pt in the PDF, by
    // its page's size). The 6 twips left are half a dot more than two: one lower with a little less.
    let anchor = Anchor { y: 9425305, rel_x: AnchorRel::Page, rel_y: AnchorRel::Page, wrap: Wrap::None, ..Default::default() };
    let Inline::Shape(d) = rectangle([192405, 180340], anchor, false) else { unreachable!() };
    let mut d = (*d).clone();
    let mut text = Paragraph::new("7", Default::default());
    text.props = ParaProps { line: Some(LineSpacing::Exact(277)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    d.parts[0].text = vec![Block::para(text)];
    d.parts[0].effects.text_box = Some(TextBox::default());
    let mut p = Paragraph::new("", Default::default());
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Default::default());
    let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = 14;
    Arc::make_mut(&mut doc.final_section).page_h = 16838;
    let layout = Engine::new().layout(&doc);
    let baseline = layout.pages[0].items.iter().find_map(|it| match it {
        Item::Shape { text, .. } => text[0].items.iter().find_map(|it| if let Item::Para(p) = it { Some(p.baseline(0)) } else { None }),
        _ => None,
    });
    assert!((baseline.expect("text") - 753.24).abs() < 0.001, "{baseline:?}");
}

#[test]
fn a_line_below_an_object_starts_on_a_whole_dot() {
    // Word 16.0.20729: a picture 72 pt tall with 12.65 pt below it ends at dot 1305.4, and the text's
    // baseline is 86 dots below 1305 (`r5top_m15`, page 3).
    let anchor = Anchor { dist: [86995, 160655, 0, 0], rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, wrap: Wrap::TopBottom, ..Default::default() };
    let chars = CharProps { fonts: Fonts::all("Arial"), size: Some(22), ..Default::default() };
    let mut p = Paragraph::new("alpha", Arc::new(chars));
    p.props = ParaProps { line: Some(LineSpacing::Multiple(260.0 / 240.0)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    p.insert_object(0, rectangle([1828800, 914400], anchor, false), &Default::default());
    let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
    Arc::make_mut(&mut doc.final_section).margin_top = 1440;
    let layout = Engine::new().layout(&doc);
    let dot = layout.pages[0].items.iter().find_map(|it| if let Item::Para(p) = it { Some((p.baseline(0) / 0.12).round()) } else { None });
    assert_eq!(dot, Some(1391.0));
}

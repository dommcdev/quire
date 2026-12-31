use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// Where a floating drawing is drawn (left, top, width, height), offset from its column and paragraph
/// at the top of a page with margins of an inch.
fn drawn(extent: [i64; 2], offset: [i64; 2]) -> [f32; 4] {
    let anchor = Anchor {
        x: offset[0],
        y: offset[1],
        rel_x: AnchorRel::Column,
        rel_y: AnchorRel::Paragraph,
        wrap: Wrap::None,
        ..Default::default()
    };
    let drawing = Drawing { cx: extent[0], cy: extent[1], anchor: Some(anchor), parts: Vec::new(), chart_data: None, pad: [0.0; 4], source_xml: "<w:drawing/>".into() };
    let mut p = Paragraph::new("", Default::default());
    p.insert_object(0, Inline::Shape(Arc::new(drawing)), &Default::default());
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
        let quire = drawn(extent, offset);
        assert!(quire.iter().zip(word).all(|(a, b)| (a - b).abs() < 0.001), "{quire:?} instead of {word:?}");
    }
}

//! Objects anchored in a paragraph that starts beside or below those of an earlier one. Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn shape(x: f32, y: f32, w: f32, h: f32, wrap: Wrap) -> Inline {
    let polygon = (wrap == Wrap::Tight).then(|| vec![(0, 0), (0, 21600), (21600, 21600), (21600, 0), (0, 0)].into());
    let anchor = Anchor { wrap, rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, x: units::pt_to_emu(x), y: units::pt_to_emu(y), wrap_polygon: polygon, allow_overlap: true, layout_in_cell: true, ..Default::default() };
    Inline::Shape(Arc::new(Drawing { cx: units::pt_to_emu(w), cy: units::pt_to_emu(h), anchor: Some(anchor), parts: Vec::new(), chart_data: None, pad: [0.0; 4], source_xml: "".into() }))
}

/// Where a 130pt wide object 4pt below and `x` right of the second paragraph's start is on the page, and that
/// paragraph's text, with one `w` wide and 100pt high in the first. Lines are 20pt high.
fn second(mode: u32, wrap: Wrap, w: f32, x: f32) -> ([f32; 2], f32) {
    let para = |object: Option<Inline>| {
        let mut p = Paragraph::new("text", Arc::default());
        p.props = ParaProps { line: Some(LineSpacing::Exact(400)), space_after: Some(0), ..Default::default() };
        if let Some(o) = object {
            p.insert_object(0, o, &Arc::default());
        }
        p
    };
    let mut d = Document::default();
    d.body = vec![Block::para(para(Some(shape(-21.0, 24.0, w, 100.0, wrap)))), Block::para(para(Some(shape(x, 4.0, 130.0, 10.0, Wrap::None))))];
    Arc::make_mut(&mut d.settings).compat_mode = mode as _;
    let l = Engine::new().layout(&d);
    let page = &l.pages[0];
    let at = page.items.iter().filter_map(|i| if let Item::Shape { x, y, .. } = i { Some([*x, *y]) } else { None }).last().unwrap();
    let text = page.items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.oy + p.layout.lines[0].top + p.layout.lines[0].gap) } else { None }).last().unwrap();
    (at, text - 72.0)
}

#[test]
fn objects_go_down_with_a_line_that_tight_ones_push_down() {
    let start = 72.0;
    for (mode, wrap, down) in [(14, Wrap::Tight, true), (15, Wrap::Tight, false), (14, Wrap::Square, false), (15, Wrap::Square, false)] {
        let (at, text) = second(mode, wrap, 492.0, 156.0);
        assert!(text > 100.0, "{mode} {wrap:?}: {text}");
        let line = if down { text } else { 20.0 };
        assert!((at[1] - start - line - 4.0).abs() < 0.1 && (at[0] - 228.0).abs() < 0.1, "{mode} {wrap:?}: {at:?} {text}");
    }
}

#[test]
fn a_column_offset_counts_from_where_the_line_starts() {
    // (9pt right of the first object.) Beside one that only begins in the line, too, and up to the page's edge.
    for (mode, x, word) in [(14, 10.0, 307.0), (14, 320.0, 482.0), (15, 10.0, 82.0)] {
        let at = second(mode, Wrap::Square, 237.0, x).0;
        assert!((at[0] - word).abs() < 0.1, "{mode} {x}: {at:?}");
    }
}

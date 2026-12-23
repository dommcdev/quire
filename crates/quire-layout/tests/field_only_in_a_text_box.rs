//! A `REF` whose document has fields nowhere but in a text box still finds its bookmark: Word
//! shows the marked text, not "Error! Reference source not found."

use std::sync::Arc;

use quire_layout::fields::{FieldState, eval_field};
use quire_model::*;

#[test]
fn a_ref_in_a_text_box_finds_its_bookmark() {
    let field = Field { kind: FieldKind::Other, instr: " REF Mark \\h ".into(), result: "Marked".into(), form: None };
    let mut inside = Paragraph::new("", Arc::default());
    inside.insert_object(0, Inline::Field(field.clone()), &Arc::default());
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
        text: vec![Block::para(inside)],
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    };
    let shape = Drawing { cx: 1_270_000, cy: 1_270_000, anchor: None, parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    let mut p = Paragraph::new("Marked", Arc::default());
    p.markers.push(Marker { at: 0, kind: MarkerKind::BookmarkStart { id: 1, name: "Mark".into() } });
    p.markers.push(Marker { at: 6, kind: MarkerKind::BookmarkEnd { id: 1 } });
    p.insert_object(6, Inline::Shape(Arc::new(shape)), &Arc::default());
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let mut state = FieldState::default();
    state.prepare(&doc);
    assert_eq!(&*eval_field(&field, 0, 0, &state, None, false), "Marked");
}

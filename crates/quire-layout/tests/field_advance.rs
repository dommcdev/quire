//! Word places header fields in the default font and joins them to the text's printer
//! correction window (measured on `own-pages/lab` q4_fmt_decimal_m15: field starts 88,
//! 158, 228 and 297 dots from the text edge, not their exact-width positions).

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

#[test]
fn header_fields_join_the_line_printer_window() {
    let arial = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(20),
        ..Default::default()
    });
    let field_style = Arc::new(CharProps { fonts: Fonts::all("Calibri"), size: Some(22), ..Default::default() });
    let mut p = Paragraph::new("", field_style.clone());
    p.props.space_before = Some(0);
    p.props.space_after = Some(0);
    p.insert_str(0, "H(", &arial);
    for (kind, instr, after) in [
        (FieldKind::Page, " PAGE ", ","),
        (FieldKind::NumPages, " NUMPAGES ", ","),
        (FieldKind::Other, " SECTIONPAGES ", ","),
        (FieldKind::Other, " SECTION ", ")"),
    ] {
        p.insert_object(p.len(), Inline::Field(Field { kind, instr: instr.into(), result: "99".into(), form: None }), &field_style);
        p.insert_str(p.len(), after, &arial);
    }
    let mut doc = Document::default();
    doc.body.push(Block::para(Paragraph::new("Body", arial.clone())));
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(p)] });
    Arc::make_mut(&mut doc.final_section).headers.default = Some(0);
    let layout = Engine::new().layout(&doc);
    let pp = layout.pages[0]
        .hf_items
        .iter()
        .find_map(|item| match item {
            Item::Para(p) => Some(p.clone()),
            _ => None,
        })
        .expect("header paragraph");
    let line = pp.layout.printed(0);
    let xs: Vec<i32> = line.field_x.iter().map(|&(_, x)| x).collect();
    assert_eq!(xs, vec![88, 158, 228, 297]);
}

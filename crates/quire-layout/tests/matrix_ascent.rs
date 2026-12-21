use quire_layout::{math::Piece, Engine, Item, ObjBox};
use quire_model::{Block, Document, Inline, LineSpacing, Paragraph};
use std::sync::Arc;

#[test]
fn bracketed_matrix_keeps_first_row_near_line_top() {
    let mut doc = Document::default();
    let styles = Arc::make_mut(&mut doc.styles);
    styles.default_chars.size = Some(24);
    styles.default_para.line = Some(LineSpacing::Multiple(1.0));
    doc.styles_changed();
    let cell = "<m:e><m:r><m:t>8</m:t></m:r></m:e>";
    let row = format!("<m:mr>{cell}{cell}</m:mr>");
    let xml = format!(
        r#"<m:oMathPara><m:oMath><m:d><m:dPr><m:begChr m:val="["/><m:endChr m:val="]"/></m:dPr><m:e><m:m>{row}{row}</m:m></m:e></m:d></m:oMath></m:oMathPara>"#
    );
    let mut p = Paragraph::new("", Arc::default());
    p.insert_object(0, Inline::Opaque(xml.into()), &Arc::default());
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let Item::Para(p) = &layout.pages[0].items[0] else {
        panic!()
    };
    let ObjBox::Math { parts, .. } = &p.layout.shaped.objects[0] else {
        panic!()
    };
    let first = parts
        .iter()
        .find(|(_, _, piece)| matches!(piece, Piece::Text(..)))
        .unwrap();
    let y = p.layout.lines[0].baseline + first.1;
    // Word's first baseline is 81.72 pt with a 72 pt page margin.
    assert!((y - 9.72).abs() < 0.5, "first row baseline: {y}");
}

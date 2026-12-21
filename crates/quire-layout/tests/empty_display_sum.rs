use quire_layout::{Engine, Item, ObjBox};
use quire_model::{Block, Document, Inline, LineSpacing, Paragraph};
use std::sync::Arc;

#[test]
fn standalone_sum_reserves_empty_argument_slots() {
    let mut doc = Document::default();
    let styles = Arc::make_mut(&mut doc.styles);
    styles.default_chars.size = Some(24);
    styles.default_para.line = Some(LineSpacing::Multiple(1.0));
    doc.styles_changed();
    let xml = r#"<m:oMath><m:nary><m:naryPr><m:chr m:val="∑"/></m:naryPr><m:sub/><m:sup/><m:e/></m:nary></m:oMath>"#;
    let mut p = Paragraph::new("", Arc::default());
    p.insert_object(0, Inline::Opaque(xml.into()), &Arc::default());
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let Item::Para(p) = &layout.pages[0].items[0] else {
        panic!()
    };
    let ObjBox::Math { w, asc, parts, .. } = &p.layout.shaped.objects[0] else {
        panic!()
    };
    // Word: 291.53 to 320.47 pt, baseline 98.18 pt with a 72 pt margin.
    let width = w - 2.0 * parts[0].0;
    assert!((width - 28.94).abs() < 0.1, "width {width}");
    assert!((asc - 26.18).abs() < 1.0, "ascent {asc}");
}

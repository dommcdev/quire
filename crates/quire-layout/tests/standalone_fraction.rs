use quire_layout::{Engine, Item, ObjBox};
use quire_model::{Block, Document, Inline, LineSpacing, Paragraph};
use std::sync::Arc;

#[test]
fn standalone_fraction_uses_display_spacing_without_math_para() {
    let mut doc = Document::default();
    let styles = Arc::make_mut(&mut doc.styles);
    styles.default_chars.size = Some(24);
    styles.default_para.line = Some(LineSpacing::Multiple(1.0));
    doc.styles_changed();
    let xml = "<m:oMath><m:f><m:num><m:r><m:t>v</m:t></m:r></m:num><m:den><m:r><m:t>8</m:t></m:r></m:den></m:f></m:oMath>";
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
    // Word: 17.16 pt between baselines and 24.6 pt to the next identical fraction.
    let gap = parts[1].1 - parts[0].1;
    assert!((gap - 17.16).abs() < 0.1, "baseline gap {gap}");
    let height = p.layout.lines[0].height;
    assert!((height - 24.6).abs() < 0.5, "height {height}");
}

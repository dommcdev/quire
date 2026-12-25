use quire_layout::{Engine, Item, ObjBox, math::Piece};
use quire_model::{Block, Document, Inline, LineSpacing, Paragraph};
use std::sync::Arc;

fn layout_math(xml: &str) -> Arc<Vec<(f32, f32, Piece)>> {
    let mut doc = Document::default();
    let styles = Arc::make_mut(&mut doc.styles);
    styles.default_chars.size = Some(24); // 12 pt paragraph default
    styles.default_para.line = Some(LineSpacing::Multiple(1.0));
    doc.styles_changed();
    let mut p = Paragraph::new("", Arc::default());
    p.insert_object(0, Inline::Opaque(xml.into()), &Arc::default());
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let Item::Para(pp) = &layout.pages[0].items[0] else {
        panic!("expected paragraph")
    };
    let ObjBox::Math { parts, .. } = &pp.layout.shaped.objects[0] else {
        panic!("expected math object")
    };
    Arc::clone(parts)
}

fn glyph_pos(parts: &[(f32, f32, Piece)], s: &str) -> (f32, f32) {
    parts
        .iter()
        .find_map(|(x, y, p)| matches!(p, Piece::Text(t, _) if &**t == s).then_some((*x, *y)))
        .unwrap_or_else(|| panic!("missing {s}"))
}

#[test]
fn operator_spacing_uses_first_run_even_when_inherited() {
    // Word: horizontal distance from 1 to 3, with the rest of the equation in 20 pt.
    for (first, width) in [("", 59.52), (r#"<w:rPr><w:sz w:val="20"/></w:rPr>"#, 56.40)] {
        let parts = layout_math(&format!(r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
            <m:r>{first}<m:t>1</m:t></m:r>
            <m:r><w:rPr><w:sz w:val="40"/></w:rPr><m:t>=2+3</m:t></m:r></m:oMath>"#));
        let dx = glyph_pos(&parts, "3").0 - glyph_pos(&parts, "1").0;
        assert!((dx - width).abs() < 0.2, "{dx}");
    }
}

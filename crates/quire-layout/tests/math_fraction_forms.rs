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
fn linear_slash_and_nested_display_stacks() {
    let parts = layout_math(r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
        <m:f><m:fPr><m:type m:val="lin"/></m:fPr>
        <m:num><m:r><m:t>1</m:t></m:r></m:num><m:den><m:r><m:t>2</m:t></m:r></m:den></m:f></m:oMath>"#);
    // Word 14 and 15 compatibility modes: slash x=302.81, denominator x=309.41.
    let dx = glyph_pos(&parts, "2").0 - glyph_pos(&parts, "⁄").0;
    assert!((dx - 6.60).abs() < 0.3, "{dx}");

    for (kind, size) in [("noBar", 8.5), ("bar", 12.0)] {
        let parts = layout_math(&format!(r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
            <m:f><m:fPr><m:type m:val="noBar"/></m:fPr><m:num><m:r><m:t>1</m:t></m:r></m:num>
            <m:den><m:f><m:fPr><m:type m:val="{kind}"/></m:fPr><m:num><m:r><m:t>2</m:t></m:r></m:num>
            <m:den><m:r><m:t>3</m:t></m:r></m:den></m:f></m:den></m:f></m:oMath>"#));
        assert!(parts.iter().any(|(_, _, p)| matches!(p, Piece::Text(t, st) if &**t == "2" && st.size == size)));
        if kind == "noBar" {
            let dy = glyph_pos(&parts, "3").1 - glyph_pos(&parts, "2").1;
            assert!((dy - 10.08).abs() < 0.2, "{dy}");
        }
    }
}

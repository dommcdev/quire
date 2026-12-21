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
fn fraction_and_scripts_use_ctrl_pr_size() {
    // 20 pt ctrlPr around 12 pt runs: Word separates numerator x and denominator 2 by 28.56 pt.
    let f_big_ctrl = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><m:f><m:fPr><m:ctrlPr><w:rPr><w:sz w:val="40"/></w:rPr></m:ctrlPr></m:fPr><m:num><m:r><w:rPr><w:sz w:val="24"/></w:rPr><m:t>x</m:t></m:r></m:num><m:den><m:r><w:rPr><w:sz w:val="24"/></w:rPr><m:t>2</m:t></m:r></m:den></m:f></m:oMath>"#;
    let parts = layout_math(f_big_ctrl);
    let (_, xy) = glyph_pos(&parts, "𝑥");
    let (_, dy) = glyph_pos(&parts, "2");
    assert!((dy - xy - 28.52).abs() < 0.3, "20 pt ctrlPr fraction sep: {}", dy - xy);

    // Omitted ctrlPr with 20 pt runs falls back to 12 pt paragraph size (Word: 21.14 pt, much
    // tighter than the 28.56 pt of a 20 pt ctrlPr; exact ink height varies slightly by fallback font).
    let f_no_ctrl = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><m:f><m:num><m:r><w:rPr><w:sz w:val="40"/></w:rPr><m:t>x</m:t></m:r></m:num><m:den><m:r><w:rPr><w:sz w:val="40"/></w:rPr><m:t>2</m:t></m:r></m:den></m:f></m:oMath>"#;
    let parts = layout_math(f_no_ctrl);
    let (_, xy) = glyph_pos(&parts, "𝑥");
    let (_, dy) = glyph_pos(&parts, "2");
    let sep = dy - xy;
    assert!(sep > 19.0 && sep < 22.5, "12 pt default fraction with 20 pt runs sep: {sep}");

    // 20 pt ctrlPr on sSubSup with 12 pt runs: Word separates sup 2 and sub 1 by 11.40 pt.
    let scripts = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><m:sSubSup><m:sSubSupPr><m:ctrlPr><w:rPr><w:sz w:val="40"/></w:rPr></m:ctrlPr></m:sSubSupPr><m:e><m:r><w:rPr><w:sz w:val="24"/></w:rPr><m:t>x</m:t></m:r></m:e><m:sub><m:r><w:rPr><w:sz w:val="24"/></w:rPr><m:t>1</m:t></m:r></m:sub><m:sup><m:r><w:rPr><w:sz w:val="24"/></w:rPr><m:t>2</m:t></m:r></m:sup></m:sSubSup></m:oMath>"#;
    let parts = layout_math(scripts);
    let (_, sup_y) = glyph_pos(&parts, "2");
    let (_, sub_y) = glyph_pos(&parts, "1");
    assert!((sub_y - sup_y - 11.40).abs() < 0.3, "20 pt ctrlPr script sep: {}", sub_y - sup_y);
}

#[test]
fn eq_arr_row_spacing_follows_ctrl_pr_size_not_run_size() {
    // 14 pt runs in an eqArr without ctrlPr use the 12 pt paragraph size (Word: 14.04 pt row gap).
    let no_ctrl = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><m:eqArr><m:e><m:r><w:rPr><w:sz w:val="28"/></w:rPr><m:t>a</m:t></m:r></m:e><m:e><m:r><w:rPr><w:sz w:val="28"/></w:rPr><m:t>b</m:t></m:r></m:e></m:eqArr></m:oMath>"#;
    let parts = layout_math(no_ctrl);
    let (_, ay) = glyph_pos(&parts, "𝑎");
    let (_, by) = glyph_pos(&parts, "𝑏");
    assert!((by - ay - 14.04).abs() < 0.2, "12 pt eqArr row spacing: {}", by - ay);

    // Explicit 14 pt ctrlPr expands the eqArr row spacing to 16.32 pt (measured in Word).
    let with_ctrl = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><m:eqArr><m:eqArrPr><m:ctrlPr><w:rPr><w:sz w:val="28"/></w:rPr></m:ctrlPr></m:eqArrPr><m:e><m:r><w:rPr><w:sz w:val="28"/></w:rPr><m:t>a</m:t></m:r></m:e><m:e><m:r><w:rPr><w:sz w:val="28"/></w:rPr><m:t>b</m:t></m:r></m:e></m:eqArr></m:oMath>"#;
    let parts = layout_math(with_ctrl);
    let (_, ay) = glyph_pos(&parts, "𝑎");
    let (_, by) = glyph_pos(&parts, "𝑏");
    assert!((by - ay - 16.34).abs() < 0.2, "14 pt eqArr row spacing: {}", by - ay);
}

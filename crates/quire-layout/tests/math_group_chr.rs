use quire_layout::{Engine, Item, ObjBox, math::Piece};
use quire_model::{Block, Document, Inline, LineSpacing, Paragraph};
use std::sync::Arc;

fn layout_math(xml: &str) -> (f32, Arc<Vec<(f32, f32, Piece)>>) {
    let mut doc = Document::default();
    let styles = Arc::make_mut(&mut doc.styles);
    styles.default_chars.size = Some(24);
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
    (pp.layout.lines[0].baseline, Arc::clone(parts))
}

fn line_bounds(parts: &[(f32, f32, Piece)]) -> (f32, f32, f32, f32) {
    let (mut x0, mut x1, mut y0, mut y1) = (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
    for (ox, oy, piece) in parts {
        if let Piece::Line(pts, lw) = piece {
            let half = lw * 0.5;
            for p in pts {
                x0 = x0.min(ox + p[0] - half);
                x1 = x1.max(ox + p[0] + half);
                y0 = y0.min(oy + p[1] - half);
                y1 = y1.max(oy + p[1] + half);
            }
        }
    }
    (x0, x1, y0, y1)
}

#[test]
fn group_chr_stretches_braces_and_places_limits_like_word() {
    let over_xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:limUpp><m:e><m:groupChr><m:groupChrPr><m:chr m:val="⏞"/><m:pos m:val="top"/><m:vertJc m:val="bot"/></m:groupChrPr><m:e><m:r><m:t>abcd</m:t></m:r></m:e></m:groupChr></m:e><m:lim><m:r><m:t>4</m:t></m:r></m:lim></m:limUpp></m:oMath>"#;
    let (_, parts) = layout_math(over_xml);
    let (bx0, bx1, by0, by1) = line_bounds(&parts);
    // Word stretches the overbrace across abcd (25.7 pt wide, 3.6-3.8 pt tall at 12 pt).
    assert!((bx1 - bx0 - 25.66).abs() < 0.5, "overbrace width: {}", bx1 - bx0);
    assert!((by1 - by0 - 3.72).abs() < 0.3, "overbrace height: {}", by1 - by0);
    let lim_y = parts
        .iter()
        .find_map(|(_, y, p)| matches!(p, Piece::Text(t, _) if &**t == "4").then_some(*y))
        .expect("upper limit");
    // Word sets the upper limit baseline 2.88 pt (0.24 em) above the brace top.
    assert!((by0 - lim_y - 2.88).abs() < 0.2, "upper limit gap above brace: {}", by0 - lim_y);

    let under_xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:limLow><m:e><m:groupChr><m:groupChrPr><m:chr m:val="⏟"/><m:pos m:val="bot"/><m:vertJc m:val="top"/></m:groupChrPr><m:e><m:r><m:t>xyz</m:t></m:r></m:e></m:groupChr></m:e><m:lim><m:r><m:t>3</m:t></m:r></m:lim></m:limLow></m:oMath>"#;
    let (_, parts) = layout_math(under_xml);
    let (ux0, ux1, uy0, uy1) = line_bounds(&parts);
    // Word stretches the underbrace across xyz (~18.9 pt wide, ~3.6-3.7 pt tall at 12 pt).
    assert!((ux1 - ux0 - 18.90).abs() < 0.5, "underbrace width: {}", ux1 - ux0);
    assert!((uy1 - uy0 - 3.72).abs() < 0.3, "underbrace height: {}", uy1 - uy0);
    let low_y = parts
        .iter()
        .find_map(|(_, y, p)| matches!(p, Piece::Text(t, _) if &**t == "3").then_some(*y))
        .expect("lower limit");
    // Word drops the lower limit baseline ~7.3-7.7 pt below the underbrace bottom.
    assert!((low_y - uy1 - 7.26).abs() < 0.6, "lower limit drop below brace: {}", low_y - uy1);
}

#[test]
fn group_chr_with_matching_pos_and_default_vert_jc_sets_base_below_in_script_size() {
    // Omitted m:vertJc defaults to "top"; matching m:pos="top" places the brace on the line and
    // sets the expression below it at script size (Word: baseline +7.20 pt at 12 pt).
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:groupChr><m:groupChrPr><m:chr m:val="⏞"/><m:pos m:val="top"/></m:groupChrPr><m:e><m:r><m:t>abcd</m:t></m:r></m:e></m:groupChr></m:oMath>"#;
    let (_, parts) = layout_math(xml);
    let (_, _, _, by1) = line_bounds(&parts);
    let (base_y, base_sz) = parts
        .iter()
        .find_map(|(_, y, p)| match p {
            Piece::Text(t, st) if &**t == "𝑎" => Some((*y, st.size)),
            _ => None,
        })
        .expect("base glyph");
    assert!(by1 < 0.0, "brace should sit above baseline: {by1}");
    assert!((base_y - 7.20).abs() < 0.3, "base baseline below main line: {base_y}");
    assert!(base_sz < 10.0, "base should be script size, got {base_sz}");
}

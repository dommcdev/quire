use quire_layout::{Engine, Item, ObjBox, math::Piece};
use quire_model::{Block, Document, Inline, LineSpacing, Paragraph};
use std::sync::Arc;

fn layout_math(prefix: &str, xml: &str) -> (f32, f32, Arc<Vec<(f32, f32, Piece)>>) {
    let mut doc = Document::default();
    let styles = Arc::make_mut(&mut doc.styles);
    styles.default_chars.size = Some(24);
    styles.default_para.line = Some(LineSpacing::Multiple(1.0));
    doc.styles_changed();
    let mut p = Paragraph::new(prefix, Arc::default());
    let at = p.len();
    p.insert_object(at, Inline::Opaque(xml.into()), &Arc::default());
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let Item::Para(pp) = &layout.pages[0].items[0] else {
        panic!("expected paragraph")
    };
    let ObjBox::Math { w, parts, .. } = &pp.layout.shaped.objects[0] else {
        panic!("expected math object")
    };
    (pp.layout.lines[0].baseline, *w, Arc::clone(parts))
}

#[test]
fn standalone_integral_uses_display_sizing_limits_and_trailing_thin_space() {
    // Standalone m:oMath with unhidden <m:sup/> and a run after </m:nary> (measured in Word at 12 pt).
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:nary><m:naryPr><m:chr m:val="∭"/></m:naryPr><m:sub><m:r><m:t>A</m:t></m:r></m:sub><m:sup/><m:e><m:r><m:t>u</m:t></m:r></m:e></m:nary><m:r><m:t>v</m:t></m:r></m:oMath>"#;
    let (baseline, _, parts) = layout_math("", xml);
    let at = |s: &str| {
        parts
            .iter()
            .find_map(|(x, y, p)| match p {
                Piece::Text(t, st) if &**t == s => Some((*x, *y, st.size)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {s}"))
    };
    let (ix, _, isz) = at("∭");
    let (ax, ay, _) = at("𝐴");
    let (ux, _, _) = at("𝑢");
    let (vx, _, _) = at("𝑣");

    // Word displays standalone m:oMath integrals tall (2.30 em = 27.6 pt ink height at 12 pt)
    // and places the baseline ~22.0 pt below the top margin when <m:sup/> is unhidden.
    assert!(isz > 18.0, "display triple integral should scale above text size: {isz}");
    assert!((baseline - 22.0).abs() < 0.8, "display integral baseline: {baseline}");
    // Subscript tucked 0.37 em left of the 19.22 pt triple integral right edge, +0.95 em below baseline.
    let expected_ax = ix + 19.224 - 12.0 * 0.37;
    assert!((ax - expected_ax).abs() < 0.3, "subscript x: {ax} vs {expected_ax}");
    assert!((ay - 11.40).abs() < 0.2, "subscript y: {ay}");
    // Unhidden empty <m:sup/> reserves ~7.8 pt after the integral right edge before operand u.
    assert!((ux - (ix + 19.224) - 7.80).abs() < 0.4, "operand x after unhidden sup: {}", ux - (ix + 19.224));
    // Word adds a 1/6 em (2.0 pt) thin space after </m:nary> before following run v.
    let u_adv = 12.0 * 1175.0 / 2048.0;
    assert!((vx - (ux + u_adv) - 2.0).abs() < 0.2, "thin space after nary: {}", vx - (ux + u_adv));

    // With <m:supHide m:val="1"/>, no empty superscript slot is reserved before u.
    let hidden_xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:nary><m:naryPr><m:chr m:val="∯"/><m:supHide m:val="1"/></m:naryPr><m:sub><m:r><m:t>B</m:t></m:r></m:sub><m:sup/><m:e><m:r><m:t>w</m:t></m:r></m:e></m:nary></m:oMath>"#;
    let (_, _, hparts) = layout_math("", hidden_xml);
    let hat = |s: &str| {
        hparts
            .iter()
            .find_map(|(x, _, p)| matches!(p, Piece::Text(t, _) if &**t == s).then_some(*x))
            .unwrap()
    };
    let (ox, wx) = (hat("∯"), hat("𝑤"));
    // Word's ∯ display width is 14.45 pt; with supHide=1, operand w starts ~1.3 pt past ∯.
    assert!((wx - (ox + 14.448)).abs() < 2.0, "hidden sup operand gap: {}", wx - (ox + 14.448));
}

#[test]
fn inline_triple_integral_in_text_paragraph_stays_text_size() {
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:nary><m:naryPr><m:chr m:val="∭"/></m:naryPr><m:sub><m:r><m:t>A</m:t></m:r></m:sub><m:sup/><m:e><m:r><m:t>u</m:t></m:r></m:e></m:nary></m:oMath>"#;
    let (_, _, parts) = layout_math("Text ", xml);
    let isz = parts
        .iter()
        .find_map(|(_, _, p)| match p {
            Piece::Text(t, st) if &**t == "∭" => Some(st.size),
            _ => None,
        })
        .unwrap();
    assert!((isz - 12.0).abs() < 0.01, "inline triple integral size: {isz}");
}

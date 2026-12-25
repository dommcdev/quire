use quire_layout::{Engine, Item, ObjBox, math::Piece};
use quire_model::{Block, Document, Inline, LineSpacing, Paragraph};
use std::sync::Arc;

/// The text of a displayed equation at 12 pt, with where each piece is and its size.
fn pieces(body: &str) -> Vec<(String, f32, f32, f32)> {
    let mut doc = Document::default();
    let styles = Arc::make_mut(&mut doc.styles);
    styles.default_chars.size = Some(24);
    styles.default_para.line = Some(LineSpacing::Multiple(1.0));
    doc.styles_changed();
    let xml = format!(r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">{body}</m:oMath>"#);
    let mut p = Paragraph::new("", Arc::default());
    p.insert_object(0, Inline::Opaque(xml.into()), &Arc::default());
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let Item::Para(pp) = &layout.pages[0].items[0] else { panic!("expected paragraph") };
    let ObjBox::Math { parts, .. } = &pp.layout.shaped.objects[0] else { panic!("expected math object") };
    parts.iter().filter_map(|(x, y, p)| if let Piece::Text(t, st) = p { Some((t.to_string(), *x, *y, st.size)) } else { None }).collect()
}

fn sum(operand: &str) -> String {
    format!(r#"<m:nary><m:naryPr><m:chr m:val="∑"/><m:limLoc m:val="undOvr"/></m:naryPr><m:sub><m:r><m:t>i</m:t></m:r></m:sub><m:sup><m:r><m:t>n</m:t></m:r></m:sup><m:e>{operand}</m:e></m:nary>"#)
}

fn fraction(kind: &str, num: &str, den: &str) -> String {
    format!(r#"<m:f><m:fPr><m:type m:val="{kind}"/></m:fPr><m:num>{num}</m:num><m:den>{den}</m:den></m:f>"#)
}

const X: &str = "<m:r><m:t>x</m:t></m:r>";
const Y: &str = "<m:r><m:t>y</m:t></m:r>";

fn at(parts: &[(String, f32, f32, f32)], s: &str) -> (f32, f32, f32) {
    parts.iter().find(|p| p.0 == s).map(|p| (p.1, p.2, p.3)).unwrap_or_else(|| panic!("missing {s}"))
}

#[test]
fn a_sum_in_a_displayed_fraction_is_small_with_its_limits_beside_it() {
    let root = format!(r#"<m:rad><m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/><m:e>{}</m:e></m:rad>"#, sum(X));
    for xml in [fraction("bar", &sum(X), Y), fraction("bar", Y, &sum(X)), fraction("noBar", &sum(X), Y), fraction("bar", Y, &root)] {
        let parts = pieces(&xml);
        let (op, i, n, x) = (at(&parts, "∑"), at(&parts, "𝑖"), at(&parts, "𝑛"), at(&parts, "𝑥"));
        // Word: the sum at 294.65, its limits at 303.17 and the operand at 310.73.
        assert_eq!(op.2, 12.0, "{xml}");
        assert!((i.0 - op.0 - 8.5).abs() < 0.2 && (n.0 - op.0 - 8.5).abs() < 0.2, "limits: {i:?} {n:?} after {op:?}");
        assert!((x.0 - op.0 - 16.1).abs() < 0.3, "operand: {x:?} after {op:?}");
        assert!(n.1 < x.1 && i.1 > x.1);
    }
}

#[test]
fn a_sum_in_a_script_is_small_with_its_limits_beside_it() {
    let parts = pieces(&format!("<m:sSup><m:e>{Y}</m:e><m:sup>{}</m:sup></m:sSup>", sum(X)));
    let (op, i, x) = (at(&parts, "∑"), at(&parts, "𝑖"), at(&parts, "𝑥"));
    // Word: 300.29, then the limits at 306.3 and the operand at 312.65.
    assert!((i.0 - op.0 - 6.0).abs() < 0.2, "limit: {i:?} after {op:?}");
    assert!((x.0 - op.0 - 12.4).abs() < 0.3, "operand: {x:?} after {op:?}");
}

#[test]
fn a_sum_in_a_linear_fraction_stays_displayed() {
    let parts = pieces(&fraction("lin", &sum(X), Y));
    let (op, i) = (at(&parts, "∑"), at(&parts, "𝑖"));
    // Word: 15.91 pt wide, its lower limit under it.
    assert!(op.2 > 18.0, "sum: {op:?}");
    assert!(i.0 < op.0 + 8.0 && i.1 > op.1, "limit: {i:?} under {op:?}");
}

#[test]
fn an_empty_operand_in_a_fraction_keeps_its_slot() {
    // Word: the sum starts 13.5 pt before the middle of the fraction, so its row is 27 pt wide.
    let parts = pieces(&fraction("bar", &sum(""), Y));
    let y = at(&parts, "𝑦");
    let op = at(&parts, "∑");
    assert!((y.0 - op.0 - 10.1).abs() < 0.4, "denominator: {y:?} against {op:?}");
}

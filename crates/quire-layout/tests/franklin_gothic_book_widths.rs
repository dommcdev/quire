//! Franklin Gothic Book, which Word downloads, has its own widths and line height where it isn't
//! installed (from the font Word puts in its PDFs).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn its_own_widths_and_line_height() {
    let mut d = Document::default();
    let props = Arc::new(CharProps { fonts: Fonts::all("Franklin Gothic Book"), size: Some(40), ..Default::default() });
    let mut p = Paragraph::new("Headquartered", props);
    p.props.line = Some(LineSpacing::Multiple(1.0));
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap();
    // H e a d q u a r t e r e d, in thousandths of an em.
    let em = 643 + 521 + 529 + 539 + 536 + 542 + 529 + 330 + 308 + 521 + 330 + 521 + 539;
    assert!((line.right - line.left - 20.0 * em as f32 / 1000.0).abs() < 0.2, "{}", line.right - line.left);
    assert!((line.height - 20.0 * 2322.0 / 2048.0).abs() < 0.2, "{}", line.height);
}

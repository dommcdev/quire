//! `w:hideMark` leaves out only the mark that ends the cell; a line break at the end of a paragraph
//! has a line of its own size. Measured in Word with 12 pt Arial and 20 pt marks.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn arial(size: u16) -> Arc<CharProps> {
    Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(size), ..Default::default() })
}

/// Height of a borderless one-cell table with these paragraphs.
fn height(texts: &[&str], hide: bool, mark: u16) -> f32 {
    let mut t = Table::new(1, 1, 4000, Arc::default());
    let cell = &mut t.rows[0].cells[0];
    cell.props.hide_mark = hide;
    cell.blocks = texts
        .iter()
        .map(|s| {
            let mut p = Paragraph::new(s, arial(24));
            p.mark = arial(mark);
            p.props.line = Some(LineSpacing::Multiple(1.0));
            p.props.space_after = Some(0);
            Block::para(p)
        })
        .collect();
    t.props.borders = Default::default();
    let l = Engine::new().layout(&Document { body: vec![Block::Table(Arc::new(t))], ..Default::default() });
    l.tables[0].bottom - l.tables[0].top
}

#[test]
fn only_the_mark_that_ends_the_cell_is_hidden() {
    let lb = LINE_BREAK.to_string();
    let a = format!("a{lb}");
    let two = format!("{lb}{lb}");
    for (texts, hide, h) in [
        (vec!["a"], true, 13.8),
        (vec![""], true, 0.0),
        (vec![a.as_str()], false, 36.8),
        (vec![a.as_str()], true, 13.8),
        (vec![lb.as_str()], true, 13.8),
        (vec![two.as_str()], true, 27.6),
        (vec!["a", ""], true, 13.8),
        (vec!["", ""], true, 23.0),
        (vec![a.as_str(), "a"], true, 50.6),
        // The mark's size isn't the break's.
        (vec![lb.as_str()], false, 36.8),
    ] {
        let got = height(&texts, hide, 40);
        assert!((got - h).abs() < 0.6, "{texts:?} {hide}: {got} instead of {h}");
    }
    let got = height(&[&lb], false, 10);
    assert!((got - 19.5).abs() < 0.6, "{got}");
}

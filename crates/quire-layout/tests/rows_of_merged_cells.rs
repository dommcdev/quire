//! The height of rows with vertically merged cells, and letters that older versions of Word's fonts
//! lack. Measured in Word.
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn text(text: &str, size: u16) -> Block {
    let props = Arc::new(CharProps { fonts: Fonts::all("Carlito"), size: Some(size), ..Default::default() });
    let mut p = Paragraph::new(text, props.clone());
    p.mark = props;
    (p.props.space_after, p.props.line) = (Some(0), Some(LineSpacing::Multiple(1.0)));
    Block::para(p)
}

/// How far apart the first and last rows of a table are, of rows at least 13.8pt high between
/// them with these cells: how they merge, and the size of their bottom border.
fn between(rows: &[[(VMerge, u16); 2]], hide: bool) -> f32 {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Carlito");
    st.default_chars.size = Some(22);
    (st.default_para.space_after, st.default_para.line) = (Some(160), Some(LineSpacing::Multiple(259.0 / 240.0)));
    let border = |size| Some(Border { style: if size > 0 { BorderStyle::Single } else { BorderStyle::None }, size, space: 0, color: Color::Auto });
    let mut t = Table::new(rows.len() + 2, 2, 6000, Arc::default());
    t.props.borders = None;
    for (ri, row) in t.rows.iter_mut().enumerate() {
        row.props.height = Some((276, HeightRule::AtLeast));
        for (ci, cell) in row.cells.iter_mut().enumerate() {
            let inside = ri.checked_sub(1).and_then(|r| rows.get(r));
            cell.blocks = vec![text(if inside.is_some() { "" } else { "x" }, 18)];
            if let Some(cells) = inside {
                (cell.props.v_merge, cell.props.hide_mark) = (cells[ci].0, hide);
                cell.props.borders.bottom = border(cells[ci].1);
            }
        }
    }
    d.body = vec![Block::Table(Arc::new(t))];
    d.styles_changed();
    let l = Engine::new().layout(&d);
    let tops: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { (p.layout.shaped.text == "x").then(|| p.line_top(0)) } else { None }).collect();
    tops[2] - tops[0] - 13.8
}

#[test]
fn rows_of_merged_cells_with_hidden_marks_hold_a_default_paragraph() {
    use VMerge::*;
    let merged = [[(Restart, 0); 2], [(Continue, 0); 2]];
    let (hidden, own) = (between(&merged, true), between(&merged, false));
    // Word: 22.5pt each (11pt text at 259/240 and 8pt after), where they'd have been 13.8.
    assert!((hidden - 45.0).abs() < 0.2, "{hidden}");
    assert!((own - 27.6).abs() < 0.2, "{own}");
    // Not if there's another cell.
    let mixed = between(&[[(Restart, 0), (None, 0)], [(Continue, 0), (None, 0)]], true);
    assert!((mixed - 27.6).abs() < 0.2, "{mixed}");
}

#[test]
fn borders_of_merged_cells_have_room_in_each_row() {
    use VMerge::*;
    // The first cells' 1.5pt bottom borders, in the rows they're merged over too.
    let plain = between(&[[(Restart, 0), (None, 0)], [(Continue, 0), (None, 0)]], false);
    let lined = between(&[[(Restart, 12), (None, 0)], [(Continue, 12), (None, 0)]], false);
    assert!((lined - plain - 3.0).abs() < 0.1, "{plain} {lined}");
}

#[test]
fn letters_missing_from_an_old_arial_dont_heighten_lines() {
    let height = |t: &str| {
        let mut p = Paragraph::new(t, Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() }));
        p.props.line = Some(LineSpacing::Multiple(1.0));
        let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
        let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
        p.layout.lines[0].height
    };
    assert!((height("și") - height("si")).abs() < 0.05);
}

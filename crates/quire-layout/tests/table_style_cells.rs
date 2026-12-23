//! What a table style says about its cells' vertical alignment and margins (measured in Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn align(kind: CondKind, v: VAlign) -> TableCond {
    TableCond { kind: Some(kind), v_align: Some(v), ..Default::default() }
}

fn margins(kind: CondKind, left: Option<i32>, top: Option<i32>) -> TableCond {
    TableCond { kind: Some(kind), margins: Margins { left, top, ..Default::default() }, ..Default::default() }
}

/// The texts' places in their cells, 100pt wide and 40pt high, row by row.
fn places(compat: u8, parts: Vec<TableCond>, look: &str, edit: impl Fn(&mut Table)) -> Vec<[i32; 2]> {
    let mut style = Style::para("S", "S");
    style.kind = StyleKind::Table;
    style.table = Some(TableProps::default());
    style.table_cond = parts;
    let mut t = Table::new(2, 2, 4000, Default::default());
    t.props = TableProps { style: Some("S".into()), look: Some(format!("<w:tblLook {look}/>").into()), fixed_layout: true, ..Default::default() };
    t.props.cell_margins = Margins { left: Some(0), right: Some(0), top: Some(0), bottom: Some(0) };
    for r in &mut t.rows {
        r.props.height = Some((800, HeightRule::Exact));
        for c in &mut r.cells {
            let mut p = Paragraph::new("x", Arc::new(CharProps { fonts: Fonts::all("Calibri"), size: Some(20), ..Default::default() }));
            (p.props.space_before, p.props.space_after, p.props.line) = (Some(0), Some(0), Some(LineSpacing::Exact(200)));
            c.blocks = vec![Block::para(p)];
        }
    }
    edit(&mut t);
    let mut doc = Document { body: vec![Block::Table(Arc::new(t)), Block::para(Paragraph::default())], ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = compat;
    let mut styles = doc.styles.styles.clone();
    styles.push(style);
    doc.styles = Arc::new(StyleSheet::new(doc.styles.default_chars.clone(), doc.styles.default_para.clone(), styles));
    let l = Engine::new().layout(&doc);
    let texts = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some([p.x + p.layout.geom.left - 72.0, p.line_top(0) - 72.0]) } else { None });
    texts.take(4).enumerate().map(|(i, [x, y])| [(x - (i % 2) as f32 * 100.0).round() as i32, (y - (i / 2) as f32 * 40.0).round() as i32]).collect()
}

fn tops(compat: u8, parts: &[TableCond], look: &str, edit: impl Fn(&mut Table)) -> Vec<i32> {
    places(compat, parts.to_vec(), look, edit).iter().map(|p| p[1]).collect()
}

const FIRSTS: &str = r#"w:val="04A0""#;
const TOP: i32 = 0;
const MID: i32 = 15;
const END: i32 = 30;

#[test]
fn parts_align_their_cells_and_before_word_2013_the_whole_row() {
    use CondKind::*;
    let row = [align(FirstRow, VAlign::Bottom)];
    assert_eq!(tops(15, &row, FIRSTS, |_| {}), [END, END, TOP, TOP]);
    assert_eq!(tops(14, &row, FIRSTS, |_| {}), [END, END, TOP, TOP]);
    let col = [align(FirstCol, VAlign::Bottom)];
    assert_eq!(tops(15, &col, FIRSTS, |_| {}), [END, TOP, END, TOP]);
    assert_eq!(tops(14, &col, FIRSTS, |_| {}), [END; 4]);
}

#[test]
fn from_word_2013_on_the_style_s_own_wins_unless_it_s_the_top() {
    use CondKind::*;
    let of = |own| [align(WholeTable, own), align(FirstRow, VAlign::Bottom)];
    assert_eq!(tops(15, &of(VAlign::Center), FIRSTS, |_| {}), [MID; 4]);
    assert_eq!(tops(15, &of(VAlign::Top), FIRSTS, |_| {}), [END, END, TOP, TOP]);
    assert_eq!(tops(14, &of(VAlign::Center), FIRSTS, |_| {}), [END, END, MID, MID]);
}

#[test]
fn the_cell_s_own_alignment_wins() {
    let own = [align(CondKind::WholeTable, VAlign::Bottom)];
    let edit = |t: &mut Table| {
        t.rows[0].cells[0].props.own_top = true;
        t.rows[0].cells[1].props.v_align = VAlign::Center;
    };
    for compat in [14, 15] {
        assert_eq!(tops(compat, &own, FIRSTS, edit), [TOP, MID, END, END]);
    }
}

#[test]
fn a_part_s_margins_are_the_row_s() {
    use CondKind::*;
    let parts = vec![margins(WholeTable, Some(200), None), margins(FirstCol, Some(600), None), margins(FirstRow, None, Some(100))];
    assert_eq!(places(15, parts, FIRSTS, |t| t.rows[1].cells[1].props.margins.left = Some(0)), [[30, 5], [30, 5], [30, 0], [0, 0]]);
}

//! Which alignment a table takes: its first row's, its own, its style's rows' or its style's, in
//! that order; one to the center or right goes over a floating table's own position. Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// The left edge of a 150pt wide table between margins at 72 and 540pt.
fn left(style: Option<Align>, style_rows: Option<Align>, own: Option<Align>, row: Option<Align>, float: Option<TableFloat>) -> f32 {
    let mut base = Style::para("Base", "Base");
    base.kind = StyleKind::Table;
    base.table = Some(TableProps { align: style, ..Default::default() });
    base.table_cond = vec![TableCond { kind: Some(CondKind::WholeTable), row_align: style_rows, ..Default::default() }];
    // The alignment is inherited.
    let mut kid = Style::para("Kid", "Kid");
    kid.kind = StyleKind::Table;
    kid.based_on = Some("Base".into());
    kid.table = Some(TableProps::default());

    let mut t = Table::new(1, 1, 3000, Arc::default());
    t.props.style = Some("Kid".into());
    t.props.fixed_layout = true;
    t.props.align = own;
    t.props.float = float;
    t.rows[0].props.align = row;
    let mut d = Document { body: vec![Block::Table(Arc::new(t)), Block::para(Paragraph::new("x", Arc::default()))], ..Default::default() };
    let sheet = &d.styles;
    let mut styles: Vec<Style> = sheet.styles.clone();
    styles.extend([base, kid]);
    d.styles = Arc::new(StyleSheet::new(sheet.default_chars.clone(), sheet.default_para.clone(), styles));
    Arc::make_mut(&mut d.settings).compat_mode = 15;
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.margin_left, s.margin_right) = (12240, 1440, 1440);
    Engine::new().layout(&d).tables[0].edges[0].round()
}

#[test]
fn alignment_comes_from_the_row_the_table_then_the_style() {
    use Align::*;
    assert_eq!(left(None, None, None, None, None), 72.0);
    assert_eq!(left(Some(Center), None, None, None, None), 231.0);
    assert_eq!(left(Some(Right), Some(Center), None, None, None), 231.0);
    assert_eq!(left(Some(Center), Some(Center), Some(Right), None, None), 390.0);
    assert_eq!(left(Some(Center), None, Some(Right), Some(Left), None), 72.0);
}

#[test]
fn it_goes_over_a_floating_tables_position() {
    let at = |h_anchor, x_align| Some(TableFloat { x: 500, y: 0, x_align, y_align: None, h_anchor, v_anchor: AnchorRel::Paragraph, dist: [0; 4] });
    assert_eq!(left(None, None, None, None, at(AnchorRel::Column, None)), 97.0);
    assert_eq!(left(None, None, Some(Align::Left), None, at(AnchorRel::Column, None)), 97.0);
    assert_eq!(left(Some(Align::Center), None, None, None, at(AnchorRel::Column, None)), 231.0);
    assert_eq!(left(None, None, Some(Align::Right), None, at(AnchorRel::Column, Some(PosAlign::Center))), 390.0);
    assert_eq!(left(None, None, Some(Align::Right), None, at(AnchorRel::Page, None)), 462.0);
}

//! Cells without a colour under a table style's shading (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// A cell without shading of its own shows the table style's, one with `auto` doesn't, and a
/// table's own shading never shows.
#[test]
fn auto_cell_shading_clears_the_styles() {
    let green = Rgb(0x00FF00);
    let mut t = Style::para("T", "T");
    t.kind = StyleKind::Table;
    t.table_cond.push(TableCond { kind: Some(CondKind::WholeTable), shading: Some(Some(green)), ..Default::default() });
    let mut doc = Document::default();
    doc.styles = Arc::new(StyleSheet::new(CharProps::default(), ParaProps::default(), vec![t]));
    let fills = |doc: &Document| Engine::new().layout(doc).pages[0].items.iter().filter(|i| matches!(i, Item::Rect { .. })).count();
    let mut table = Table::new(1, 2, 6000, Arc::default());
    table.props.shading = Some(green);
    doc.body = vec![Block::Table(Arc::new(table.clone()))];
    assert_eq!(fills(&doc), 0);
    table.props.style = Some("T".into());
    table.rows[0].cells[1].props.shading = Some(None);
    doc.body = vec![Block::Table(Arc::new(table))];
    assert_eq!(fills(&doc), 1);
}

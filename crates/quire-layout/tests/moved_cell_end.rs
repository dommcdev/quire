use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn moved_cell_end_uses_document_spacing() {
    // Word: changing docDefaults from 160 to 400 twips moves the next row
    // from y=125.08 to y=137.08 pt, despite the table setting zero after.
    for after in [160, 400] {
        let mut style = Style::para("T", "Grid");
        style.kind = StyleKind::Table;
        style.table_cond.push(TableCond {
            kind: Some(CondKind::WholeTable),
            para: ParaProps {
                space_after: Some(0),
                line: Some(LineSpacing::Multiple(1.0)),
                ..Default::default()
            },
            ..Default::default()
        });
        let defaults = ParaProps {
            space_after: Some(after),
            line: Some(LineSpacing::Multiple(259.0 / 240.0)),
            ..Default::default()
        };
        let mut doc = Document::default();
        doc.styles = Arc::new(StyleSheet::new(CharProps::default(), defaults, vec![style]));
        let mut table = Table::new(1, 1, 4400, Arc::default());
        table.props.style = Some("T".into());
        let mut p = Paragraph::new("", Arc::default());
        Arc::make_mut(&mut p.mark).mark_move = Some(Arc::new(Revision {
            kind: RevKind::Delete,
            id: 1,
            author: "A".into(),
            date: None,
        }));
        table.rows[0].cells[0].blocks = vec![Block::para(p)];
        doc.body = vec![Block::Table(Arc::new(table))];
        doc.resolve_changes(None, true);
        let layout = Engine::new().layout(&doc);
        let geom = layout.pages[0].items.iter().find_map(|item| match item {
            Item::Para(p) => Some(&p.layout.geom),
            _ => None,
        }).unwrap();
        assert_eq!(geom.after, after as f32 / 20.0);
        assert_eq!(geom.line, LineSpacing::Multiple(259.0 / 240.0));
    }
}

use quire_layout::*;
use quire_model::numbering::Level;
use quire_model::*;
use std::sync::Arc;

#[test]
fn numbering_overrides_table_indents_before_direct_formatting() {
    let mut doc = Document::default();
    let num_id = Arc::make_mut(&mut doc.numbering).add_levels(vec![Level::new(
        0,
        NumFormat::Decimal,
        "%1.",
        720,
        360,
    )]);
    let list = Some(Some(NumRef { num_id, level: 0 }));
    let mut l = Style::para("L", "List");
    l.para.numbering = list;
    let mut t = Style::para("T", "Table");
    t.kind = StyleKind::Table;
    t.table_cond.push(TableCond {
        kind: Some(CondKind::WholeTable),
        para: ParaProps {
            indent_left: Some(1440),
            indent_first: Some(-240),
            ..Default::default()
        },
        ..Default::default()
    });
    doc.styles = Arc::new(StyleSheet::new(
        Default::default(),
        Default::default(),
        vec![l, t],
    ));
    let mut table = Table::new(1, 1, 8000, Arc::default());
    table.props.style = Some("T".into());
    let paragraph = |numbering, style, indent_left| {
        let mut p = Paragraph::new("Test", Arc::default());
        p.props.numbering = numbering;
        p.props.style = style;
        p.props.indent_left = indent_left;
        Block::para(p)
    };
    table.rows[0].cells[0].blocks = vec![
        paragraph(None, None, None),
        paragraph(list, None, None),
        paragraph(None, Some("L".into()), None),
        paragraph(Some(None), None, None),
        paragraph(list, None, Some(1080)),
    ];
    doc.body = vec![Block::Table(Arc::new(table))];
    let layout = Engine::new().layout(&doc);
    let starts: Vec<_> = layout.pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Para(p) => Some(p.layout.lines[0].left),
            _ => None,
        })
        .collect();
    // Word modes 11, 14 and 15: text x relative to the cell's content edge.
    assert_eq!(starts, [60.0, 36.0, 36.0, 0.0, 54.0]);
}

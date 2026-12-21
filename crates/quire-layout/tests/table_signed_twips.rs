use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

#[test]
fn table_indent_and_padding_use_signed_short_twips() {
    for (indent, margin, expected) in [(65000, 65000, 45.24), (0, 65000, 72.02), (0, 66000, 95.18)]
    {
        let mut d = Document::default();
        Arc::make_mut(&mut d.settings).compat_mode = 15;
        let mut t = Table::new(1, 2, 4800, Arc::default());
        t.props.borders = None;
        t.props.indent = Some(indent);
        t.props.cell_margins.left = Some(margin);
        t.rows[0].cells[0].props.margins.left = Some(margin);
        d.body = vec![Block::Table(Arc::new(t))];
        let layout = Engine::new().layout(&d);
        let x: Vec<_> = layout.pages[0]
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Para(p) => Some(p.x),
                _ => None,
            })
            .collect();
        assert!(
            (x[0] - expected).abs() < 0.05 && (x[1] - expected - 120.0).abs() < 0.05,
            "{x:?}"
        );
    }
}

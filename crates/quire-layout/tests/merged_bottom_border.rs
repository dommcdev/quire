use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn a_restart_in_the_last_row_clears_the_table_border() {
    let mut engine = Engine::new();
    let para = |text, height| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(LineSpacing::Exact(height));
        p.props.space_before = Some(0);
        p.props.space_after = Some(0);
        Block::para(p)
    };
    for rows in [1, 2, 3] {
        for style in [BorderStyle::Single, BorderStyle::Double] {
            let mut table = Table::new(rows, 2, 6400, Arc::default());
            let bottom = Border {
                style,
                size: 6,
                space: 0,
                color: Color::Auto,
            };
            table.props.borders = Some(Borders {
                bottom: Some(bottom),
                ..Default::default()
            });
            for (i, row) in table.rows.iter_mut().enumerate() {
                row.cells[0].props.v_merge = if i + 1 == rows {
                    VMerge::Restart
                } else {
                    VMerge::None
                };
                row.cells[0].blocks = vec![if i + 1 == rows {
                    para("A", 1800)
                } else {
                    para("F", 240)
                }];
                row.cells[1].blocks = vec![para("B", 240)];
            }
            let mut doc = Document::default();
            doc.body = vec![Block::Table(Arc::new(table)), para("Z", 300)];
            let layout = engine.layout(&doc);
            let top = |s: &str| {
                layout.pages[0]
                    .items
                    .iter()
                    .find_map(|item| match item {
                        Item::Para(p) if p.layout.shaped.text == s => Some(p.line_top(0)),
                        _ => None,
                    })
                    .unwrap()
            };
            let expected = if style == BorderStyle::Single {
                90.75
            } else {
                92.25
            };
            assert!((top("Z") - top("A") - expected).abs() < 0.1);
        }
    }
}

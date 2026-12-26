use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn split_row_reserves_border_space_below_repeated_header() {
    let mut table = Table::new(2, 1, 5000, Arc::default());
    table.props.borders = Some(Borders {
        top: Some(Border::single(8, Rgb::BLACK)),
        between: Some(Border::single(4, Rgb::BLACK)),
        ..Default::default()
    });
    let line = |text: &str| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(LineSpacing::Exact(360));
        p.props.space_after = Some(0);
        Block::para(p)
    };
    table.rows[0].props.header = true;
    table.rows[0].cells[0].blocks = vec![line("Head")];
    table.rows[1].cells[0].blocks = (0..10).map(|_| line("Body")).collect();
    let mut doc = Document {
        body: vec![Block::Table(Arc::new(table))],
        ..Default::default()
    };
    let section = Arc::make_mut(&mut doc.final_section);
    section.margin_top = 720;
    section.page_h = section.margin_top + section.margin_bottom + 3000;
    // Word: 36pt margin + 1pt top + 18pt header, then 1pt in mode 15
    // or the 0.5pt inside horizontal border in modes 11 and 14.
    let mut engine = Engine::new();
    for (mode, body_top) in [(15, 56.0), (14, 55.5), (11, 55.5)] {
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        let layout = engine.layout(&doc);
        let mut starts = layout.pages[1].items.iter().filter_map(|it| match it {
            Item::Para(p) => Some(p.oy + p.layout.lines[0].top),
            _ => None,
        });
        assert_eq!(starts.next(), Some(37.0));
        assert_eq!(starts.next(), Some(body_top), "mode {mode}");
    }
}

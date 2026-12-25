use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn a_line_clears_the_first_table_when_the_gap_narrows() {
    let para = |text, after| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(LineSpacing::Exact(220));
        p.props.space_after = Some(after);
        Block::para(p)
    };
    let table = |x| {
        let mut t = Table::new(1, 1, 7000, Arc::default());
        t.props.borders = None;
        t.rows[0].props.height = Some((440, HeightRule::Exact));
        t.props.float = Some(TableFloat {
            h_anchor: AnchorRel::Column, v_anchor: AnchorRel::Paragraph,
            x, y: -150, x_align: None, y_align: None, dist: [0; 4],
        });
        Block::Table(Arc::new(t))
    };
    let mut engine = Engine::new();
    // Baselines measured in Word: the first table ends 3.5pt below the next line's top.
    for (mode, x, step) in [(11, 1390, 14.5), (14, 1390, 14.5), (14, 1400, 11.0), (15, 1390, 11.0)] {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        doc.body = vec![para("Start", 0), table(1400), para("A", 0), para("D", 90), table(x), para("B", 0)];
        let layout = engine.layout(&doc);
        let baseline = |k| layout.pages[0].items.iter().find_map(|it| match it {
            Item::Para(p) if p.path.as_slice() == [k] => Some(p.oy + p.layout.lines[0].baseline),
            _ => None,
        }).unwrap();
        assert!((baseline(3) - baseline(2) - step).abs() < 0.1, "mode {mode}, x {x}");
    }
}

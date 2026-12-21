use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

#[test]
fn legacy_table_width_includes_outer_cell_margins() {
    // Word, 468pt text area, two equal columns and 5.4pt cell margins.
    for (mode, pct, pitch) in [
        (14, false, 239.4),
        (15, false, 234.0),
        (14, true, 143.64),
        (15, true, 140.4),
    ] {
        let mut d = Document::default();
        Arc::make_mut(&mut d.settings).compat_mode = mode;
        let mut t = Table::new(1, 2, 9576, Arc::default());
        t.props.borders = None;
        t.props.cell_margins = Margins {
            left: Some(108),
            right: Some(108),
            ..Default::default()
        };
        if pct {
            t.props.width = TblWidth {
                kind: WidthType::Pct,
                w: 3000,
            };
        }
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
        assert!((x[1] - x[0] - pitch).abs() < 0.05, "{mode} {pct}: {x:?}");
    }
}

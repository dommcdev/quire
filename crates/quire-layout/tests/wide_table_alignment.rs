use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

#[test]
fn centred_and_right_aligned_tables_run_past_the_margins() {
    // Where Word starts the first cell's text: 468pt text area from x = 72, 5.4pt cell margins.
    for (mode, align, width, x) in [
        (14, Align::Center, TblWidth { kind: WidthType::Pct, w: 5000 }, 72.0),
        (15, Align::Center, TblWidth { kind: WidthType::Pct, w: 5000 }, 77.4),
        (14, Align::Center, TblWidth { kind: WidthType::Dxa, w: 11000 }, 36.4),
        (15, Align::Center, TblWidth { kind: WidthType::Dxa, w: 11000 }, 36.4),
        (14, Align::Right, TblWidth { kind: WidthType::Dxa, w: 9576 }, 72.0),
        (15, Align::Right, TblWidth { kind: WidthType::Dxa, w: 9576 }, 66.6),
    ] {
        let mut d = Document::default();
        Arc::make_mut(&mut d.settings).compat_mode = mode;
        let mut t = Table::new(1, 2, if width.kind == WidthType::Dxa { width.w } else { 9360 }, Arc::default());
        t.props.borders = None;
        t.props.fixed_layout = true;
        t.props.align = Some(align);
        t.props.width = width;
        t.props.cell_margins = Margins { left: Some(108), right: Some(108), ..Default::default() };
        d.body = vec![Block::Table(Arc::new(t))];
        let layout = Engine::new().layout(&d);
        let first = layout.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.x) } else { None }).unwrap();
        assert!((first - x).abs() < 0.1, "{mode} {align:?} {width:?}: {first} vs {x}");
    }
}

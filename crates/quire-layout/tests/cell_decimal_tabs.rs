//! Word aligns the first number in a cell without an explicit tab character.

use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn start(pos: i32, align: Align, extra: bool, cell: bool) -> f32 {
    start_in_mode(pos, align, extra, cell, 15)
}

fn start_in_mode(pos: i32, align: Align, extra: bool, cell: bool, mode: u8) -> f32 {
    let chars = CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(24),
        ..Default::default()
    };
    let mut p = Paragraph::new("123.45", Arc::new(chars));
    p.props.align = Some(align);
    let mut tabs = vec![TabStop {
        pos,
        align: TabAlign::Decimal,
        leader: TabLeader::None,
    }];
    if extra {
        tabs.push(TabStop {
            pos: 3700,
            align: TabAlign::Right,
            leader: TabLeader::None,
        });
    }
    p.props.tabs = Some(tabs.into());
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = mode;
    doc.body = if cell {
        let mut table = Table::new(1, 1, 3200, Arc::default());
        table.props.borders = None;
        table.props.fixed_layout = true;
        table.props.cell_margins = Margins {
            left: Some(108),
            right: Some(108),
            ..Default::default()
        };
        table.rows[0].cells[0].blocks = vec![Block::para(p)];
        vec![Block::Table(Arc::new(table))]
    } else {
        vec![Block::para(p)]
    };
    let layout = Engine::new().layout(&doc);
    layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Para(p) if !p.layout.xs.is_empty() => Some(p.layout.xs[0]),
            _ => None,
        })
        .unwrap()
}

#[test]
fn decimal_stop_precedes_alignment_and_keeps_the_suffix_in_the_cell() {
    // Word PDF origins in points, relative to the text edge at 77.4 pt.
    for (pos, align, x) in [
        (300, Align::Left, 77.42),
        (1700, Align::Left, 142.22),
        (1700, Align::Center, 165.98),
        (3400, Align::Left, 189.86),
    ] {
        let got = start(pos, align, false, true) + 77.4;
        assert!((got - x).abs() < 0.3, "{pos}: {got} vs {x}");
    }
}

#[test]
fn legacy_cells_allow_half_the_margins_beyond_the_right_edge() {
    let x = |pos, mode| start_in_mode(pos, Align::Left, false, true, mode);
    // 3,200 twips minus two 108-twip margins. Equality counts as outside.
    assert!((x(2983, 14) - x(2983, 15)).abs() < 0.05);
    for pos in [2984, 2985, 3400] {
        assert!((x(pos, 14) - x(pos, 15) - 5.4).abs() < 0.05);
    }
}

#[test]
fn no_implicit_tab_outside_cells_or_with_another_stop() {
    assert_eq!(start(1700, Align::Left, true, true), 0.0);
    assert_eq!(start(1700, Align::Left, false, false), 0.0);
}

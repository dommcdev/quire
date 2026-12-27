use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn merged(
    mode: u8,
    align: VAlign,
    lines: usize,
    heights: [i32; 2],
    margins: [i32; 2],
) -> (f32, Option<(f32, f32)>) {
    let mut t = Table::new(2, 2, 5400, Arc::default());
    t.props.borders = None;
    t.props.cell_margins.top = Some(80);
    t.props.cell_margins.bottom = Some(0);
    for (i, row) in t.rows.iter_mut().enumerate() {
        row.props.height = Some((heights[i], HeightRule::Exact));
        let cell = &mut row.cells[0];
        cell.props.v_merge = if i == 0 {
            VMerge::Restart
        } else {
            VMerge::Continue
        };
        cell.props.margins.bottom = Some(margins[i]);
        cell.props.v_align = align;
    }
    let mut p = Paragraph::new(
        "Hgpy",
        Arc::new(CharProps {
            fonts: Fonts::all("Arial"),
            size: Some(24),
            ..Default::default()
        }),
    );
    p.props.line = Some(LineSpacing::Multiple(1.0));
    p.props.space_before = Some(0);
    p.props.space_after = Some(0);
    t.rows[0].cells[0].blocks = vec![Block::para(p); lines];
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = mode;
    doc.body = vec![Block::Table(Arc::new(t))];
    let layout = Engine::new().layout(&doc);
    let mut clip = None;
    for item in &layout.pages[0].items {
        match item {
            Item::Clip(Some([_, y, _, h])) => clip = Some((*y, *h)),
            Item::Clip(None) => clip = None,
            Item::Para(p) if p.layout.shaped.text == "Hgpy" => {
                return (p.line_top(0) + p.layout.lines[0].baseline, clip)
            }
            _ => {}
        }
    }
    panic!("missing merged text");
}

#[test]
fn alignment_and_overflow_use_the_same_merged_interval() {
    // Word mode 15, relative to the table top: 4..48 pt. The first
    // bottom margin adds 8 pt to the span; the last adds no text room.
    for (align, baseline) in [
        (VAlign::Top, 15.26),
        (VAlign::Center, 30.38),
        (VAlign::Bottom, 45.5),
    ] {
        let (y, _) = merged(15, align, 1, [400, 400], [160, 40]);
        assert!((y - 72.0 - baseline).abs() < 0.15, "{y}");
        let (_, clip) = merged(15, align, 4, [400, 400], [160, 40]);
        assert_eq!(clip, Some((76.0, 44.0)));
    }
}

#[test]
fn legacy_continuation_keeps_its_top_inset() {
    // Word: the second row specifies 0.5 pt with a 4 pt top margin.
    for (mode, height) in [(14, 14.0), (15, 10.5)] {
        let (_, clip) = merged(mode, VAlign::Top, 4, [160, 10], [120, 120]);
        assert_eq!(clip, Some((76.0, height)));
    }
}

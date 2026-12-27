use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn turned(
    dir: TextDirection,
    spacing: Option<i32>,
    left: i32,
    right: i32,
    align: VAlign,
) -> ([f32; 4], f32) {
    let mut table = Table::new(1, 1, 2000, Arc::default());
    table.props.fixed_layout = true;
    table.props.width = TblWidth {
        w: 2000,
        kind: WidthType::Dxa,
    };
    table.rows[0].cells[0].props.width = table.props.width;
    table.props.cell_spacing = spacing;
    let stroke = Some(Border::single(8, Rgb(0)));
    table.props.borders = Some(Borders {
        top: stroke,
        bottom: stroke,
        left: stroke,
        right: stroke,
        between: stroke,
        inside_v: stroke,
        ..Default::default()
    });
    table.props.cell_margins = Margins {
        top: Some(40),
        bottom: Some(60),
        left: Some(left),
        right: Some(right),
    };
    let row = &mut table.rows[0];
    row.props.height = Some((400, HeightRule::Exact));
    let cell = &mut row.cells[0];
    cell.props.text_dir = dir;
    cell.props.v_align = align;
    let mut p = Paragraph::new(
        "Green teal blue",
        Arc::new(CharProps {
            fonts: Fonts::all("Arial"),
            size: Some(24),
            ..Default::default()
        }),
    );
    p.props.line = Some(LineSpacing::Multiple(1.0));
    p.props.space_before = Some(0);
    p.props.space_after = Some(0);
    cell.blocks = vec![Block::para(p)];
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    doc.body = vec![Block::Table(Arc::new(table))];
    let layout = Engine::new().layout(&doc);
    layout.pages[0]
        .items
        .iter()
        .find_map(|it| {
            let Item::Shape {
                x, y, w, h, text, ..
            } = it
            else {
                return None;
            };
            let s = text.first()?;
            let Item::Para(p) = s.items.first()? else {
                return None;
            };
            let baseline = p.line_top(0) + p.layout.lines[0].baseline;
            let x0 = s.cx
                + if s.rot == 90.0 {
                    s.cy - baseline
                } else {
                    baseline - s.cy
                };
            Some((s.window([*x, *y, *w, *h])?, x0))
        })
        .unwrap()
}

#[test]
fn exact_row_rotates_inside_spacing_and_borders() {
    // Word mode 15: 2 pt spacing on both sides of each outside gap,
    // 1 pt strokes. Both directions use the same 90 by 12 pt window.
    for (dir, x) in [(TextDirection::TbRl, 156.1), (TextDirection::BtLr, 88.9)] {
        for align in [VAlign::Top, VAlign::Bottom] {
            let (area, start) = turned(dir, Some(40), 0, 0, align);
            assert_eq!(area, [77.5, 80.0, 90.0, 12.0]);
            assert!((start - x).abs() < 0.15, "{start}");
        }
    }
}

#[test]
fn collapsed_strokes_share_the_two_side_margins() {
    for (left, right, width) in [
        (0, 0, 99.0),
        (100, 0, 99.5),
        (0, 150, 99.5),
        (100, 150, 99.0),
    ] {
        let (area, _) = turned(TextDirection::TbRl, None, left, right, VAlign::Top);
        assert_eq!(area, [73.0, 75.0, width, 17.0]);
    }
}

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;
use quire_place::pdf::Page;

fn header_edges(props: ParaProps) -> Vec<[f32; 4]> {
    let style = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(20),
        ..Default::default()
    });
    let mut para = Paragraph::new("H0", style.clone());
    para.props = props;
    let mut body = Paragraph::new("B0", style);
    body.props.line = Some(LineSpacing::Exact(300));
    body.props.space_before = Some(0);
    body.props.space_after = Some(0);
    let mut doc = Document::default();
    doc.body = vec![Block::para(body)];
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter {
        kind: HfKind::Header,
        blocks: vec![Block::para(para)],
    });
    Arc::make_mut(&mut doc.final_section).headers.default = Some(0);

    let layout = Engine::new().layout(&doc);
    let page = Page::new(12240.0, 15840.0);
    let dot = |pt: f32| quire_place::dots(quire_place::from_points(pt));
    let len = |pt: f32| (f64::from(pt) / quire_place::DOT).round() as i32;
    let mut out = Vec::new();
    for item in &layout.pages[0].hf_items {
        let (x, y, w, h) = match item {
            Item::Rect { x, y, w, h, grid: true, .. }
            | Item::Pattern { x, y, w, h, grid: true, .. }
            | Item::Line { x, y, w, h, grid: true, .. } => (*x, *y, *w, *h),
            _ => continue,
        };
        let (x0, y0) = (dot(x), dot(y));
        out.push(page.bar_f32([x0, x0 + len(w), y0, y0 + len(h)]));
    }
    out
}

#[test]
fn paragraph_shading_edges() {
    // Word 16.0.20729, mode 15, Letter, 600 dpi. Header paragraph:
    // exact 300-twip line, Arial 10 pt, shading DDDDDD. `re` operands.
    let props = ParaProps {
        line: Some(LineSpacing::Exact(300)),
        space_before: Some(0),
        space_after: Some(0),
        shading: Some(Some(Rgb(0xDDDDDD))),
        ..Default::default()
    };
    assert_eq!(
        header_edges(props),
        [[70.584, 741.0, 470.95, 15.0]]
    );
}

#[test]
fn paragraph_box_edges_round_from_the_column() {
    // Word para-box-x-032/-033: with 1417 twips on both sides, the
    // column starts at dot 590 and spans 3919 dots before box padding.
    let mut doc = Document::default();
    let style = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        ..Default::default()
    });
    let color = Rgb(0xBBFFDD);
    let side = Some(Border {
        space: 4,
        ..Border::single(4, Rgb(0x008800))
    });
    let borders = Borders {
        left: side,
        right: side,
        ..Default::default()
    };
    for (margins, indents, borders, expected) in [
        ([1417, 1417], [0, 0], None, [578, 4521]),
        ([1417, 1417], [0, 0], Some(borders), [545, 4554]),
        // Word para-confirm-006: the origin and left indent both
        // land just below a half dot after subpoint rounding.
        ([1134, 1379], [18, 11], None, [467, 4532]),
        // Word para-box-x-054: width and right indent snap separately.
        ([1418, 1379], [103, 101], None, [622, 4495]),
        // Word para-signed-000: a negative half dot rounds outwards.
        ([1134, 1379], [-270, 101], None, [347, 4495]),
    ] {
        let section = Arc::make_mut(&mut doc.final_section);
        [section.margin_left, section.margin_right] = margins;
        let mut para = Paragraph::new("Shaded", style.clone());
        para.props.indent_left = Some(indents[0]);
        para.props.indent_right = Some(indents[1]);
        para.props.shading = Some(Some(color));
        para.props.borders = borders;
        doc.body = vec![Block::para(para)];
        let layout = Engine::new().layout(&doc);
        let edges = layout.pages[0].items.iter().find_map(|item| match item {
            Item::Rect {
                x,
                w,
                color: ink,
                grid: true,
                ..
            } if *ink == color => {
                Some([*x, x + w].map(|pt| quire_place::dots(quire_place::from_points(pt))))
            }
            _ => None,
        });
        assert_eq!(edges, Some(expected));
    }
}

#[test]
fn paragraph_bottom_border() {
    // Same header, bottom border sz=8 space=1 (600 dpi dots).
    let props = ParaProps {
        line: Some(LineSpacing::Exact(300)),
        space_before: Some(0),
        space_after: Some(0),
        borders: Some(Borders {
            bottom: Some(Border {
                style: BorderStyle::Single,
                size: 8,
                space: 1,
                color: Color::Rgb(Rgb::BLACK),
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(
        header_edges(props),
        [[70.584, 739.08, 470.95, 0.96]]
    );
}

#[test]
fn paragraph_side_borders() {
    // Same header, left and right borders sz=8 space=4.
    let side = Some(Border {
        style: BorderStyle::Single,
        size: 8,
        space: 4,
        color: Color::Rgb(Rgb::BLACK),
    });
    let props = ParaProps {
        line: Some(LineSpacing::Exact(300)),
        space_before: Some(0),
        space_after: Some(0),
        borders: Some(Borders {
            left: side,
            right: side,
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(
        header_edges(props),
        [
            [65.664, 741.0, 0.96, 15.0],
            // Word subtracts top-down f32 endpoints (546.456_f32 - 545.496_f32 = 0.95996).
            [545.5, 741.0, 0.95996, 15.0]
        ]
    );
}

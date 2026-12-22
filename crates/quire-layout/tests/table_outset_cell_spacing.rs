use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

fn make_table(style: BorderStyle, color: Color, spacing: Option<i32>) -> DocLayout {
    let mut d = Document::default();
    let mut t = Table::new(1, 1, 2000, Arc::default());
    let b = Some(Border { style, size: 12, space: 0, color });
    t.props.cell_spacing = spacing;
    t.props.borders = Some(Borders {
        top: b,
        left: b,
        bottom: b,
        right: b,
        between: b,
        inside_v: b,
        ..Default::default()
    });
    d.body = vec![Block::Table(Arc::new(t))];
    Engine::new().layout(&d)
}

#[test]
fn outset_and_inset_borders_bevel_only_with_cell_spacing() {
    assert_eq!(BorderStyle::parse("outset"), BorderStyle::Outset);
    assert_eq!(BorderStyle::Outset.as_ooxml(), "outset");
    assert_eq!(BorderStyle::parse("inset"), BorderStyle::Inset);
    assert_eq!(BorderStyle::Inset.as_ooxml(), "inset");

    // Word probe b1: without tblCellSpacing, outset auto renders plain black (#000000).
    let collapsed = make_table(BorderStyle::Outset, Color::Auto, None);
    let collapsed_colors: Vec<Rgb> = collapsed.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Line { color, .. } => Some(*color),
            _ => None,
        })
        .collect();
    assert!(!collapsed_colors.is_empty());
    assert!(collapsed_colors.iter().all(|&c| c == Rgb::BLACK));

    // Word probe b2: with tblCellSpacing=40 (2pt), outset auto splits into #F0F0F0 (light) and
    // #A0A0A0 (dark), outer top/left light, cell top/left dark, separated by 2*sp = 4pt.
    let outset = make_table(BorderStyle::Outset, Color::Auto, Some(40));
    let mut hlines: Vec<(f32, f32, Rgb)> = outset.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Line { y, w, h, color, .. } if w > h => Some((*y, *h, *color)),
            _ => None,
        })
        .collect();
    hlines.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(hlines.len(), 4);
    assert_eq!(hlines[0].2, Rgb(0xF0F0F0)); // outer top: light
    assert_eq!(hlines[1].2, Rgb(0xA0A0A0)); // cell top: dark
    assert_eq!(hlines[2].2, Rgb(0xF0F0F0)); // cell bottom: light
    assert_eq!(hlines[3].2, Rgb(0xA0A0A0)); // outer bottom: dark
    assert!(((hlines[1].0 - (hlines[0].0 + hlines[0].1)) - 4.0).abs() < 0.05);
    assert!(((hlines[3].0 - (hlines[2].0 + hlines[2].1)) - 4.0).abs() < 0.05);

    // Word probe b4: inset auto flips light/dark relative to outset.
    let inset = make_table(BorderStyle::Inset, Color::Auto, Some(40));
    let mut ihlines: Vec<(f32, Rgb)> = inset.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Line { y, w, h, color, .. } if w > h => Some((*y, *color)),
            _ => None,
        })
        .collect();
    ihlines.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(ihlines[0].1, Rgb(0xA0A0A0)); // outer top: dark
    assert_eq!(ihlines[1].1, Rgb(0xF0F0F0)); // cell top: light

    // Word probe b6: explicit RGB #0000FF uses #0000FF for light and #00007F (color/2) for dark.
    let blue = make_table(BorderStyle::Outset, Color::Rgb(Rgb(0x0000FF)), Some(40));
    let mut bhlines: Vec<(f32, Rgb)> = blue.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Line { y, w, h, color, .. } if w > h => Some((*y, *color)),
            _ => None,
        })
        .collect();
    bhlines.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(bhlines[0].1, Rgb(0x0000FF));
    assert_eq!(bhlines[1].1, Rgb(0x00007F));
}

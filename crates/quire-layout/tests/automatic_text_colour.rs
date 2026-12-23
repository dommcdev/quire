//! Automatic text is white on dark shading, and what a table's width in percent is of (measured in
//! Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const DARK: Rgb = Rgb(0x202020);

fn para(run: Option<Rgb>, shading: Option<Rgb>) -> Paragraph {
    let props = CharProps { shading: run, ..Default::default() };
    let mut p = Paragraph::new("text", Arc::new(props));
    p.props.shading = shading.map(Some);
    p
}

/// The colour of the first text, in a cell of a table or not.
fn ink(p: Paragraph, cell: Option<Rgb>, page: Option<Rgb>) -> Rgb {
    let mut d = Document::default();
    d.styles = Arc::new(StyleSheet::new(CharProps::default(), ParaProps::default(), Vec::new()));
    Arc::make_mut(&mut d.settings).background = page;
    d.body = vec![match cell {
        Some(c) => {
            let mut t = Table::new(1, 1, 6000, Arc::default());
            t.rows[0].cells[0].props.shading = Some(Some(c));
            t.rows[0].cells[0].blocks = vec![Block::para(p)];
            Block::Table(Arc::new(t))
        }
        None => Block::para(p),
    }];
    let pages = Engine::new().layout(&d).pages;
    pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.shaped.styles[p.layout.shaped.clusters[0].style as usize].color) } else { None }).unwrap()
}

#[test]
fn text_on_dark_shading() {
    for (fill, white) in [(0x202020, true), (0x404040, false), (0xC00000, true), (0xFF0000, false), (0x006000, true), (0x008000, false), (0x0000FF, true), (0x1F497D, false)] {
        let want = if white { Rgb::WHITE } else { Rgb::BLACK };
        assert_eq!(ink(para(None, Some(Rgb(fill))), None, None), want, "{fill:06X}");
    }
    // The run's own shading counts, else its paragraph's, else its cell's, else the page's.
    let (dark, light) = (Some(DARK), Some(Rgb::WHITE));
    assert_eq!(ink(para(light, dark), None, None), Rgb::BLACK);
    assert_eq!(ink(para(dark, light), None, None), Rgb::WHITE);
    assert_eq!(ink(para(None, light), dark, None), Rgb::BLACK);
    assert_eq!(ink(para(None, None), dark, None), Rgb::WHITE);
    assert_eq!(ink(para(None, None), light, dark), Rgb::BLACK);
    assert_eq!(ink(para(None, None), None, dark), Rgb::WHITE);
    // Highlights don't, and text with a colour keeps it.
    for props in [CharProps { highlight: Some(Highlight::Rgb(Rgb::BLACK)), ..Default::default() }, CharProps { color: Some(Color::Rgb(Rgb::BLACK)), shading: dark, ..Default::default() }] {
        assert_eq!(ink(Paragraph::new("text", Arc::new(props)), None, None), Rgb::BLACK);
    }
}

#[test]
fn percent_of_the_first_rows_margins() {
    // Before Word 2013: the text area's 468pt, and the outer margins of the first row's cells.
    for (row, pitch) in [(0, 251.5), (1, 239.0)] {
        let mut d = Document::default();
        Arc::make_mut(&mut d.settings).compat_mode = 14;
        let mut t = Table::new(2, 2, 9576, Arc::default());
        t.props.borders = None;
        t.props.cell_margins = Margins { left: Some(100), right: Some(100), ..Default::default() };
        t.props.width = TblWidth { kind: WidthType::Pct, w: 5000 };
        for (cell, w) in t.rows[row].cells.iter_mut().zip([300, 400]) {
            cell.props.margins = Margins { left: Some(w), right: Some(w), ..Default::default() };
        }
        d.body = vec![Block::Table(Arc::new(t))];
        let x: Vec<f32> = Engine::new().layout(&d).pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.x) } else { None }).collect();
        let other = 2 * (1 - row);
        assert!((x[other + 1] - x[other] - pitch).abs() < 0.1, "{row}: {x:?}");
    }
}

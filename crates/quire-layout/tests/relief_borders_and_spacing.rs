//! Borders in relief (`threeDEmboss`, `threeDEngrave`) are three strokes in shades of their colour,
//! and the spacing between a table's cells comes on top of their widths (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn props() -> Arc<CharProps> {
    Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(20), ..Default::default() })
}

/// The top lines of a one-cell table: where they are below its top, how thick, and their colours.
fn top(style: BorderStyle, size: u16, color: Color) -> Vec<(f32, f32, u32)> {
    let mut t = Table::new(1, 1, 2000, Arc::default());
    t.props.borders = Some(Borders { top: Some(Border { style, size, space: 0, color }), ..Default::default() });
    let d = Document { body: vec![Block::Table(Arc::new(t))], ..Default::default() };
    let l = Engine::new().layout(&d);
    let mut lines: Vec<_> = l.pages[0].items.iter().filter_map(|i| if let Item::Line { y, h, color, .. } = i { Some((*y, *h, color.0)) } else { None }).collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let from = lines[0].0;
    lines.iter().map(|&(y, h, c)| (y - from, h, c)).collect()
}

#[test]
fn relief_has_three_shades() {
    use BorderStyle::{ThreeDEmboss, ThreeDEngrave};
    for s in [ThreeDEmboss, ThreeDEngrave] {
        assert_eq!(BorderStyle::parse(s.as_ooxml()), s);
    }
    assert_eq!(top(ThreeDEmboss, 12, Color::Auto), [(0.0, 0.75, 0xC0C0C0), (0.75, 1.5, 0x606060), (2.25, 0.75, 0)]);
    assert_eq!(top(ThreeDEngrave, 24, Color::Auto), [(0.0, 1.5, 0), (1.5, 3.0, 0x606060), (4.5, 1.5, 0xC0C0C0)]);
    // Dark colours are lightened first. (Word's own shades, within its rounding.)
    for (c, shades) in [(0xFF0000, [0xFF0000, 0x6B0000, 0x550000]), (0x4F81BD, [0x4F81BD, 0x213957, 0x1B2F47]), (0x800000, [0xD50000, 0x400000, 0x2B0000]), (0xFFFFFF, [0xFFFFFF, 0xA0A0A0, 0x808080])] {
        for ((_, _, got), want) in top(ThreeDEmboss, 24, Color::Rgb(Rgb(c))).into_iter().zip(shades) {
            let off = (0..3).map(|i| ((got >> (8 * i) & 255) as i32 - (want >> (8 * i) & 255)).abs()).max().unwrap();
            assert!(off <= 3, "{c:06X}: {got:06X} {want:06X}");
        }
    }
}

/// The left edges, in twips from the first one, of the texts of three cells `w` twips wide, and
/// how much further right the last cell's text ends.
fn columns(w: [i32; 3], spacing: Option<i32>, fixed: bool, width: Option<i32>, mode: u16, indent: Option<i32>) -> [i32; 3] {
    let mut t = Table::new(1, 3, 1000, Arc::default());
    t.props.cell_spacing = spacing;
    t.props.fixed_layout = fixed;
    t.props.indent = indent;
    t.props.width = width.map_or(TblWidth::default(), |w| TblWidth { w, kind: WidthType::Dxa });
    for (c, w) in t.rows[0].cells.iter_mut().zip(w) {
        c.props.width = TblWidth { w, kind: WidthType::Dxa };
        c.blocks = vec![Block::para(Paragraph::new("x", props()))];
    }
    let mut d = Document { body: vec![Block::Table(Arc::new(t))], ..Default::default() };
    let s = Arc::make_mut(&mut d.settings);
    (s.compat_mode, s.no_compat_mode) = (mode as _, false);
    let l = Engine::new().layout(&d);
    let xs: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.x) } else { None }).collect();
    [xs[0], xs[1] - xs[0], xs[2] - xs[1]].map(|x| (x * 20.0).round() as i32)
}

#[test]
fn spacing_is_outside_the_cells_widths() {
    let near = |a: [i32; 3], b: [i32; 2]| assert!((a[1] - b[0]).abs() <= 2 && (a[2] - b[1]).abs() <= 2, "{a:?} {b:?}");
    let w = [1500, 2000, 1200];
    for fixed in [false, true] {
        near(columns(w, None, fixed, None, 15, None), [1500, 2000]);
        near(columns(w, Some(40), fixed, None, 15, None), [1580, 2080]);
        near(columns(w, Some(120), fixed, None, 15, None), [1740, 2240]);
        // They share what the spacing leaves of the table's width.
        near(columns(w, Some(40), fixed, Some(5500), 15, None), [1653 + 80, 2204 + 80]);
    }
    // Before Word 2013 an indented table still reaches the right margin.
    let wide = [4000; 3];
    let (own, indented) = (columns(wide, Some(120), false, None, 12, None), columns(wide, Some(120), false, None, 12, Some(0)));
    assert_eq!(own[0] - indented[0], 3 * (indented[1] - own[1]));
}

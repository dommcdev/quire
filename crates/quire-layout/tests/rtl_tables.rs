//! Tables whose columns run from right to left (`w:bidiVisual`), measured in Word: the first column
//! is at the right and takes the left borders there, margins stay on their sides, and alignment
//! and indent count from the right.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const RED: Rgb = Rgb(0xFF0000);
const BLUE: Rgb = Rgb(0x0000FF);

/// Columns of 75, 100 and 50pt on Letter with inch margins, with 6pt of red at the left and 12pt of
/// blue at the right.
fn doc(mode: u8, bidi: bool, set: impl Fn(&mut Table)) -> Document {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = mode;
    let mut t = Table::new(2, 3, 4500, Arc::default());
    t.grid = vec![1500, 2000, 1000];
    t.props.fixed_layout = true;
    t.props.bidi = Some(bidi);
    t.props.width = TblWidth { w: 4500, kind: WidthType::Dxa };
    t.props.cell_margins = Margins { top: Some(0), left: Some(300), bottom: Some(0), right: Some(50) };
    let line = Border::single(4, Rgb(0));
    t.props.borders = Some(Borders { top: Some(line), left: Some(Border::single(48, RED)), bottom: Some(line), right: Some(Border::single(96, BLUE)), between: Some(line), inside_v: Some(line), ..Default::default() });
    for row in &mut t.rows {
        for (c, w) in row.cells.iter_mut().zip([1500, 2000, 1000]) {
            c.props.width = TblWidth { w, kind: WidthType::Dxa };
            c.blocks = vec![Block::para(Paragraph::new("a", Arc::default()))];
        }
    }
    set(&mut t);
    d.body = vec![Block::Table(Arc::new(t)), Block::para(Paragraph::new("", Arc::default()))];
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    d
}

/// The middle of the red and the blue border, and where the first row's cells' text starts, from
/// the left margin.
fn places(d: &Document) -> (f32, f32, Vec<f32>) {
    let l = Engine::new().layout(d);
    let items = &l.pages[0].items;
    let middle = |c: Rgb| items.iter().find_map(|i| match i {
        Item::Line { x, w, h, color, .. } if h > w && *color == c => Some(x + w / 2.0 - 72.0),
        _ => None,
    });
    let texts = items.iter().filter_map(|i| match i {
        Item::Para(p) => Some(p.x + p.layout.xs.first()? - 72.0),
        _ => None,
    });
    (middle(RED).unwrap(), middle(BLUE).unwrap(), texts.take(3).collect())
}

fn near(got: (f32, f32, Vec<f32>), red: f32, blue: f32, texts: [f32; 3]) {
    let all = [&[got.0, got.1][..], &got.2].concat();
    let want = [&[red, blue][..], &texts].concat();
    assert!(all.iter().zip(&want).all(|(a, b)| (a - b).abs() < 0.3), "{all:?} instead of {want:?}");
}

#[test]
fn columns_run_from_the_right() {
    // The left margin of 15pt stays at the left of each cell.
    near(places(&doc(15, true, |_| ())), 465.0, 240.0, [405.0, 305.0, 255.0]);
    near(places(&doc(15, false, |_| ())), 3.0, 228.0, [18.0, 93.0, 193.0]);
    // Before Word 2013 too, where the indent places the text of the first cell.
    near(places(&doc(14, true, |t| t.props.indent = Some(0))), 483.0, 258.0, [423.0, 323.0, 273.0]);
    near(places(&doc(14, true, |t| t.props.indent = Some(500))), 458.0, 233.0, [398.0, 298.0, 248.0]);
}

#[test]
fn alignment_and_indent_count_from_the_right() {
    near(places(&doc(15, true, |t| t.props.indent = Some(500))), 440.0, 215.0, [380.0, 280.0, 230.0]);
    near(places(&doc(15, true, |t| t.props.align = Some(Align::Left))), 465.0, 240.0, [405.0, 305.0, 255.0]);
    near(places(&doc(15, true, |t| t.props.align = Some(Align::Right))), 225.0, 0.0, [165.0, 65.0, 15.0]);
    // Halfway between the two.
    near(places(&doc(15, true, |t| t.props.align = Some(Align::Center))), 345.0, 120.0, [285.0, 185.0, 135.0]);
    near(places(&doc(15, false, |t| t.props.align = Some(Align::Center))), 120.0, 345.0, [135.0, 210.0, 310.0]);
}

#[test]
fn floating_tables_from_right_to_left() {
    let float = |x_align| TableFloat { x: 1000, y: 1, x_align, y_align: None, h_anchor: AnchorRel::Margin, v_anchor: AnchorRel::Paragraph, dist: [180, 180, 0, 0] };
    let at = |mode, bidi, x_align| {
        let p = places(&doc(mode, bidi, |t| t.props.float = Some(float(x_align))));
        if bidi { p.1 } else { p.0 }
    };
    // The position is that of the left edge, whichever column is there.
    for (mode, start) in [(14, 0.0), (15, 0.0)] {
        assert!((at(mode, true, None) - 50.0 - start).abs() < 0.3, "{mode}");
        assert!(at(mode, true, Some(PosAlign::Start)).abs() < 0.3, "{mode}");
    }
    assert!((at(15, true, Some(PosAlign::End)) - 240.0).abs() < 0.3);
    assert!((at(14, true, Some(PosAlign::End)) - 246.0).abs() < 0.3);
    // From left to right, Word 2013 puts the borders inside.
    assert!((at(15, false, None) - 53.0).abs() < 0.3);
    assert!((at(15, false, Some(PosAlign::End)) - 237.0).abs() < 0.3);
}

#[test]
fn column_edges_and_widths() {
    let l = Engine::new().layout(&doc(15, true, |_| ()));
    let t = &l.tables[0];
    assert!(t.rtl && t.edges.windows(2).all(|w| w[0] < w[1]), "{:?}", t.edges);
    assert_eq!(t.widths(), [1500, 2000, 1000]);
}

//! A float text wraps around widens its autofit column, as a long word does, and stops at its
//! cell's sides and the top of its text. Measured in Word with 5.4pt cell margins and half-point
//! borders on a Letter page with 1in margins.

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// Where a 200 × 30pt float (or `change`d) in the middle cell of a three-column table lands.
fn placed(grid: [i32; 3], compat: u8, change: impl Fn(&mut Table, &mut Drawing)) -> [f32; 4] {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = compat;
    let line = Border { style: BorderStyle::Single, size: 4, space: 0, color: Color::Auto };
    let mut t = Table::new(1, 3, 9000, Arc::default());
    t.grid = grid.to_vec();
    for (c, w) in t.rows[0].cells.iter_mut().zip(grid) {
        c.props.width = TblWidth { w, kind: WidthType::Dxa };
    }
    let (left, right) = (Some(line), Some(line));
    t.props.indent = (compat < 15).then_some(108);
    t.props.width = TblWidth::default();
    t.props.borders = Some(Borders { top: Some(line), bottom: Some(line), left, right, between: Some(line), inside_v: Some(line), ..Default::default() });
    t.props.cell_margins = Margins { left: Some(108), right: Some(108), ..Default::default() };
    let anchor = Anchor { wrap: Wrap::Square, rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, layout_in_cell: true, ..Default::default() };
    let mut d = Drawing {
        cx: 200 * 12_700,
        cy: 30 * 12_700,
        anchor: Some(anchor),
        parts: Vec::new(),
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    };
    change(&mut t, &mut d);
    let mut p = Paragraph::new("", Arc::default());
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    t.rows[0].cells[1].blocks = vec![Block::para(p)];
    doc.body = vec![Block::Table(Arc::new(t))];
    let l = Engine::new().layout(&doc);
    l.pages[0].items.iter().find_map(|i| if let Item::Shape { x, y, w, h, .. } = i { Some([*x, *y, *w, *h]) } else { None }).expect("the float")
}

fn close(got: f32, word: f32, what: &str) {
    assert!((got - word).abs() < 1.0, "{what}: {got}, Word {word}");
}

const EVEN: [i32; 3] = [3116, 3117, 3117];

#[test]
fn wrapped_float_widens_its_column() {
    let align = |a| move |_: &mut Table, d: &mut Drawing| d.anchor.as_mut().unwrap().align_x = Some(a);
    // The other columns give up width by how much they have to spare.
    close(placed([2000, 3000, 4350], 15, |_, _| ())[0], 159.3, "uneven columns");
    close(placed([2000, 3000, 4350], 14, |_, _| ())[0], 160.8, "uneven columns, Word 2010");
    close(placed([2000, 2000, 2000], 15, |_, _| ())[0], 177.7, "room to grow");
    // The table grows up to the right edge of the text wherever it starts.
    for (indent, x) in [(108, 208.7), (720, 224.0), (-360, 197.0)] {
        close(placed(EVEN, 15, |t, _| t.props.indent = Some(indent))[0], x, "indented");
        close(placed(EVEN, 14, |t, _| t.props.indent = Some(indent))[0], x, "indented, Word 2010");
    }
    close(placed(EVEN, 15, align(PosAlign::Center))[0], 206.0, "centred");
    // A table's preferred width holds.
    let wide = |t: &mut Table, _: &mut Drawing| t.props.width = TblWidth { w: 6000, kind: WidthType::Dxa };
    close(placed([2000, 2000, 2000], 15, wide)[0], 122.2, "300pt table");
    close(placed([1500, 2000, 2500], 15, wide)[0], 112.8, "uneven 300pt table");
    // Effects count: 10pt on the left, 20pt on the right.
    close(placed(EVEN, 15, |_, d| d.pad = [10.0, 0.0, 20.0, 0.0])[0], 195.8, "effects");
    // A float wider than the page leaves the other columns their least width.
    close(placed([3000, 1500, 3000], 15, |_, d| d.cx = 600 * 12_700)[0], 83.5, "600pt float");
}

#[test]
fn floats_that_leave_columns_alone_and_cell_edges() {
    let set = |wrap, align_x, x: f32, y: f32, fixed| {
        move |t: &mut Table, d: &mut Drawing| {
            let a = d.anchor.as_mut().unwrap();
            (a.wrap, a.align_x, a.x, a.y) = (wrap, align_x, units::pt_to_emu(x), units::pt_to_emu(y));
            t.props.fixed_layout = fixed;
        }
    };
    let (center, right) = (Some(PosAlign::Center), Some(PosAlign::End));
    // In front of the text: no wider column, and it's aligned past the cell's sides.
    close(placed(EVEN, 15, set(Wrap::None, center, 0.0, 0.0, false))[0], 206.0, "in front, centred");
    close(placed(EVEN, 15, set(Wrap::None, right, 0.0, 0.0, false))[0], 178.5, "in front, right");
    // Columns of fixed width: the float stops at the cell's sides, in either mode.
    for (compat, edge) in [(15, 228.3), (14, 228.1)] {
        close(placed(EVEN, compat, set(Wrap::Square, None, 0.0, 0.0, true))[0], edge, "too wide");
        close(placed(EVEN, compat, set(Wrap::Square, right, 0.0, 0.0, true))[0], edge, "too wide, right");
        let small = placed(EVEN, compat, |t, d| {
            set(Wrap::Square, None, -10.0, -20.0, true)(t, d);
            (d.cx, d.pad) = (100 * 12_700, [0.0, 6.0, 0.0, 0.0]);
        });
        close(small[0], edge, "left of the cell");
        close(small[1], 78.5, "above the cell, with 6pt of effects");
    }
}

#[test]
fn no_wrap_box_stops_at_a_fixed_column() {
    let boxed = |fixed: bool| {
        placed(EVEN, 15, |t, d| {
            t.props.fixed_layout = fixed;
            d.cx = 60 * 12_700;
            // Text wider than the cell whatever font shows it.
            let text = vec![Block::para(Paragraph::new("Aaaa bbbb cccc dddd eeee ffff gggg hhhh ".repeat(2).trim(), Arc::default()))];
            d.parts = vec![ShapePart {
                rect: [0.0, 0.0, 1.0, 1.0],
                rot: 0.0,
                flip_h: false,
                flip_v: false,
                geom: Geom::Preset("rect".into(), Vec::new()),
                fill: None,
                line: Some(0xFF),
                line_w: 0.75,
                image: None,
                text,
                insets: [7.2, 3.6, 7.2, 3.6],
                v_align: VAlign::Top,
                fit_text: false,
                no_wrap: true,
                text_rot: 0.0,
                warp: None,
                effects: ShapeEffects::default(),
            }];
        })
    };
    // The 145.05pt between the cell's margins, and the outline.
    close(boxed(true)[2], 145.8, "fixed columns");
    assert!(boxed(false)[2] > 250.0, "an autofit column holds the text on one line");
}

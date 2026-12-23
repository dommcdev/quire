//! Where Word puts an object anchored in a table cell, and one aligned to its line. Measured in
//! Word with a 94.5 x 47.25pt box and a 78.75pt offset.

use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

const OFF: f32 = 78.75;
const W: f32 = 94.5;
const H: f32 = 47.25;

fn boxed(a: Anchor) -> Inline {
    Inline::Shape(Arc::new(Drawing {
        cx: units::pt_to_emu(W),
        cy: units::pt_to_emu(H),
        anchor: Some(Anchor { wrap: Wrap::None, x: units::pt_to_emu(OFF), y: units::pt_to_emu(OFF), ..a }),
        parts: Vec::new(),
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    }))
}

fn place(compat: u8, body: Vec<Block>) -> (f32, f32) {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = compat;
    doc.body = body;
    let found = Engine::new().layout(&doc).pages[0].items.iter().find_map(|i| match i {
        Item::Shape { x, y, .. } => Some((*x, *y)),
        _ => None,
    });
    found.expect("the box")
}

/// The box's place in the second paragraph of the second of two 150pt cells without margins.
fn in_cell(compat: u8, a: Anchor) -> (f32, f32) {
    let mut table = Table::new(1, 2, 6000, Arc::default());
    table.props.borders = None;
    table.props.cell_margins.left = Some(0);
    table.props.cell_margins.right = Some(0);
    let mut p = Paragraph::new("", Arc::default());
    p.insert_object(0, boxed(a), &Arc::default());
    table.rows[0].cells[1].blocks = vec![Block::para(Paragraph::new("", Arc::default())), Block::para(p)];
    place(compat, vec![Block::Table(Arc::new(table))])
}

fn near(got: f32, want: f32) {
    assert!((got - want).abs() < 0.1, "{got} instead of {want}");
}

#[test]
fn layout_in_cell_off_counts_only_before_word_2013() {
    let page = Anchor { rel_x: AnchorRel::Page, rel_y: AnchorRel::Page, layout_in_cell: false, ..Default::default() };
    let (x, y) = in_cell(14, page.clone());
    near(x, OFF);
    near(y, OFF);
    let (x, y) = in_cell(15, page);
    near(x, 222.0 + OFF);
    near(y, 72.0 + OFF);
    // From the column: the page's own, even for an unwrapped object.
    let column = Anchor { layout_in_cell: false, ..Default::default() };
    near(in_cell(14, column.clone()).0, 72.0 + OFF);
    near(in_cell(15, column).0, 222.0 + OFF);
}

#[test]
fn nothing_is_aligned_vertically_in_a_cell() {
    for compat in [14, 15] {
        for align in [PosAlign::Start, PosAlign::Center, PosAlign::End] {
            for rel_y in [AnchorRel::Page, AnchorRel::Margin, AnchorRel::StartMargin, AnchorRel::EndMargin] {
                near(in_cell(compat, Anchor { rel_y, align_y: Some(align), ..Default::default() }).1, 72.0);
            }
        }
        // The margins beside the text are the cell's edges.
        near(in_cell(compat, Anchor { rel_x: AnchorRel::EndMargin, ..Default::default() }).0, 372.0 + OFF);
        near(in_cell(compat, Anchor { rel_x: AnchorRel::StartMargin, align_x: Some(PosAlign::End), ..Default::default() }).0, 222.0 - W);
    }
}

#[test]
fn an_object_is_aligned_to_the_whole_line_from_word_2013() {
    // The middle one of three 40pt lines, and the last one with 30pt after it.
    let y = |compat, line: usize, align| {
        let mut p = Paragraph::new("a\nb\nc", Arc::default());
        p.props = ParaProps { line: Some(LineSpacing::Exact(800)), space_after: Some(600), ..Default::default() };
        p.insert_object(line * 2, boxed(Anchor { rel_y: AnchorRel::Line, align_y: Some(align), ..Default::default() }), &Arc::default());
        place(compat, vec![Block::para(p)]).1
    };
    near(y(15, 1, PosAlign::Start), 112.0);
    near(y(15, 1, PosAlign::Center), 132.0 - H / 2.0);
    near(y(15, 1, PosAlign::End), 152.0 - H);
    near(y(15, 2, PosAlign::End), 222.0 - H);
    // Before that, to the line's top.
    near(y(14, 1, PosAlign::End), 112.0 - H);
}

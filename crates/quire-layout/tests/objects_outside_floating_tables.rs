//! Objects anchored in tables with `layoutInCell="0"` before Word 2013, ones placed by their
//! character, and words with anchors in them. Measured in Word with a 40 x 20pt box, offset by 200
//! and 100pt.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn boxed(a: Anchor) -> Inline {
    Inline::Shape(Arc::new(Drawing {
        cx: units::pt_to_emu(40.0),
        cy: units::pt_to_emu(20.0),
        anchor: Some(Anchor { wrap: Wrap::None, x: units::pt_to_emu(200.0), y: units::pt_to_emu(100.0), layout_in_cell: false, ..a }),
        parts: Vec::new(),
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    }))
}

/// The box's place when it's in the second row's second cell of a table after three 20pt lines.
fn in_table(compat: u8, float: Option<TableFloat>, a: Anchor) -> (f32, f32) {
    let line = || {
        let mut p = Paragraph::new("", Arc::default());
        p.props.line = Some(LineSpacing::Exact(400));
        p.props.space_after = Some(0);
        p
    };
    let mut table = Table::new(2, 2, 6000, Arc::default());
    table.props.borders = None;
    table.props.cell_margins.left = Some(0);
    table.props.cell_margins.right = Some(0);
    table.props.float = float;
    for row in &mut table.rows {
        for cell in &mut row.cells {
            cell.blocks = vec![Block::para(line())];
        }
    }
    let mut p = line();
    p.insert_object(0, boxed(a), &Arc::default());
    table.rows[1].cells[1].blocks = vec![Block::para(p)];
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = compat;
    doc.body = vec![Block::para(line()), Block::para(line()), Block::para(line()), Block::Table(Arc::new(table)), Block::para(line())];
    let found = Engine::new().layout(&doc).pages[0].items.iter().find_map(|i| if let Item::Shape { x, y, .. } = i { Some((*x, *y)) } else { None });
    found.expect("the box")
}

fn float(v_anchor: AnchorRel, x: i32, y: i32) -> Option<TableFloat> {
    Some(TableFloat { x, y, x_align: None, y_align: None, h_anchor: AnchorRel::Margin, v_anchor, dist: [0; 4] })
}

#[track_caller]
fn near(got: (f32, f32), want: (f32, f32)) {
    assert!((got.0 - want.0).abs() < 0.1 && (got.1 - want.1).abs() < 0.1, "{got:?} instead of {want:?}");
}

#[test]
fn a_floating_table_s_place_from_its_anchor_counts_from_the_page() {
    let of = Anchor::default;
    // 30pt right and 20pt down from its anchor, which is at 132pt.
    near(in_table(14, float(AnchorRel::Paragraph, 600, 400), of()), (72.0 + 30.0 + 200.0, 20.0 + 100.0));
    near(in_table(14, float(AnchorRel::Page, 600, 4000), of()), (302.0, 200.0 - 132.0 + 100.0));
    // Those of the page and its margins are where they were.
    near(in_table(14, float(AnchorRel::Paragraph, 600, 400), Anchor { rel_x: AnchorRel::Page, rel_y: AnchorRel::Margin, ..of() }), (200.0, 172.0));
    // From Word 2013 on it's in its cell, as in a table in the text.
    near(in_table(15, float(AnchorRel::Paragraph, 600, 400), of()), (72.0 + 30.0 + 150.0 + 200.0, 132.0 + 20.0 + 20.0 + 100.0));
    near(in_table(14, None, of()), (272.0, 132.0 + 20.0 + 100.0));
}

#[test]
fn a_character_or_line_is_in_the_cell() {
    for a in [Anchor { rel_x: AnchorRel::Paragraph, ..Default::default() }, Anchor { rel_y: AnchorRel::Line, ..Default::default() }] {
        near(in_table(14, None, a.clone()), (72.0 + 150.0 + 200.0, 252.0));
        near(in_table(14, float(AnchorRel::Paragraph, 0, 400), a), (422.0, 272.0));
    }
}

#[test]
fn a_character_is_the_one_before_the_anchor() {
    let x = |text: &str, at: usize, align| {
        let mut p = Paragraph::new(text, Arc::default());
        p.insert_object(at, boxed(Anchor { rel_x: AnchorRel::Paragraph, align_x: align, ..Default::default() }), &Arc::default());
        let layout = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
        let mut place = 0.0;
        let mut end = 0.0;
        for i in &layout.pages[0].items {
            match i {
                Item::Shape { x, .. } => place = *x,
                Item::Para(p) => end = 72.0 + p.layout.caret_x(0, 3),
                _ => {}
            }
        }
        (place, end)
    };
    let (place, third) = x("mmmm", 4, None);
    assert!((place - third - 200.0).abs() < 0.1, "{place} {third}");
    let (place, third) = x("mmmm", 4, Some(PosAlign::End));
    assert!((place - third + 40.0).abs() < 0.1, "{place} {third}");
    // The first one on a line, after a break.
    assert!((x("mmm\nm", 4, None).0 - 272.0).abs() < 0.1);
}

#[test]
fn an_anchor_doesn_t_break_a_word() {
    let lines = |floating: bool| {
        let mut p = Paragraph::new("mm mmmmmm", Arc::new(CharProps { size: Some(40), ..Default::default() }));
        let anchor = floating.then(|| Anchor { wrap: Wrap::None, ..Default::default() });
        let d = Drawing { cx: 12_700, cy: 12_700, anchor, parts: Vec::new(), chart_data: None, pad: [0.0; 4], source_xml: "".into() };
        p.insert_object(6, Inline::Shape(Arc::new(d)), &Arc::default());
        p.props.indent_right = Some(9360 - 2400);
        let layout = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
        let Some(Item::Para(p)) = layout.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!() };
        p.layout.lines.iter().map(|l| l.bytes.start).collect::<Vec<_>>()
    };
    assert_eq!(lines(true), [0, 3]);
    assert_ne!(lines(false), [0, 3]);
}

//! What Word draws where a table is parted by a page break, where a floating table goes to keep
//! clear of a wrapped object, and where text goes on after a line break beside floating objects
//! (all measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const TOP: u32 = 0x00B050;
const INSIDE: u32 = 0xFF0000;
const BOTTOM: u32 = 0x0000FF;

fn page(body: Vec<Block>) -> Document {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let s = Arc::make_mut(&mut doc.final_section);
    (s.page_w, s.page_h) = (11906, 8391);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    doc.body = body;
    doc
}

/// 55pt rows across the column.
fn table(rows: usize) -> Table {
    let mut t = Table::new(rows, 1, 9016, Arc::default());
    for row in &mut t.rows {
        row.props.height = Some((1100, HeightRule::Exact));
    }
    t
}

fn border(color: u32) -> Option<Border> {
    Some(Border { style: BorderStyle::Single, size: 24, space: 0, color: Color::Rgb(Rgb(color)) })
}

/// The colour and top of the horizontal lines on each page.
fn lines(layout: &DocLayout) -> Vec<Vec<(u32, i32)>> {
    let on = |p: &Page| {
        let lines = p.items.iter().filter_map(|it| match it {
            Item::Line { y, w, h, color, .. } if w > h => Some((color.0, y.round() as i32)),
            _ => None,
        });
        let mut lines: Vec<_> = lines.collect();
        lines.sort_by_key(|l| l.1);
        lines.dedup();
        lines
    };
    layout.pages.iter().map(on).collect()
}

#[test]
fn a_table_closes_and_opens_pages_with_its_outer_borders() {
    let mut t = table(8);
    t.props.borders = Some(Borders { top: border(TOP), bottom: border(BOTTOM), between: border(INSIDE), ..Default::default() });
    let whole = vec![(TOP, 72), (INSIDE, 127), (INSIDE, 182), (INSIDE, 237), (BOTTOM, 292)];
    let layout = Engine::new().layout(&page(vec![Block::Table(Arc::new(t.clone()))]));
    assert_eq!(lines(&layout), [whole.clone(), whole.clone()]);
    t.props.float = Some(TableFloat { x: 0, y: 1, x_align: None, y_align: None, h_anchor: AnchorRel::Column, v_anchor: AnchorRel::Paragraph, dist: [180, 180, 0, 0] });
    let layout = Engine::new().layout(&page(vec![Block::Table(Arc::new(t.clone())), Block::para(Paragraph::new("x", Arc::default()))]));
    assert_eq!(lines(&layout)[..2], [whole.clone(), whole]);

    // Without outer borders nothing closes the page, and a fifth row fits.
    t.props.float = None;
    t.props.borders = Some(Borders { between: border(INSIDE), ..Default::default() });
    let layout = Engine::new().layout(&page(vec![Block::Table(Arc::new(t))]));
    assert_eq!(lines(&layout), [
        vec![(INSIDE, 127), (INSIDE, 182), (INSIDE, 237), (INSIDE, 292)],
        vec![(INSIDE, 124), (INSIDE, 179)]
    ]);
}

fn image(wrap: Wrap, x: f32, y: f32, w: f32, h: f32) -> Inline {
    Inline::Shape(Arc::new(Drawing {
        cx: units::pt_to_emu(w),
        cy: units::pt_to_emu(h),
        anchor: Some(Anchor { wrap, x: units::pt_to_emu(x), y: units::pt_to_emu(y), dist: [0; 4], ..Default::default() }),
        parts: Vec::new(),
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    }))
}

fn plain(text: &str) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props = ParaProps { line: Some(LineSpacing::Exact(300)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    p
}

/// Where a floating table of `rows` rows goes on the first page, beside an object 88pt tall whose
/// top is `y` points down the page.
fn table_top(rows: usize, y: f32) -> i32 {
    let mut p = plain("x");
    p.insert_object(0, image(Wrap::TopBottom, 0.0, y - 72.0, 100.0, 88.0), &Arc::default());
    let mut t = table(rows);
    t.props.no_overlap = true;
    t.props.float = Some(TableFloat { x: 0, y: 3600, x_align: None, y_align: None, h_anchor: AnchorRel::Column, v_anchor: AnchorRel::Page, dist: [180, 180, 0, 0] });
    let mut doc = page(vec![Block::para(p), Block::Table(Arc::new(t)), Block::para(plain("y"))]);
    // (So that the object ends in the text area: it would be moved up into it.)
    Arc::make_mut(&mut doc.final_section).page_h = 8400;
    let layout = Engine::new().layout(&doc);
    layout.tables[0].top.round() as i32
}

#[test]
fn a_floating_table_keeps_clear_of_a_wrapped_object() {
    assert_eq!(table_top(1, 200.0), 288, "below it");
    assert_eq!(table_top(2, 200.0), 288, "below it, going on to the next page");
    assert_eq!(table_top(2, 260.0), 150, "above it: two rows below would leave the paper");
    assert_eq!(table_top(4, 200.0), 180, "neither above nor below");
}

/// The page position of the letter "b" in "a", a line break, "b", beside 100pt squares 5pt down
/// at the left of the column and 300pt along it (the second one 150pt tall).
fn after_break(clear: Option<[bool; 2]>) -> (i32, i32) {
    let mut p = plain("a");
    p.insert_str(1, "\n", &Arc::new(CharProps { clear, ..Default::default() }));
    p.insert_str(2, "b", &Arc::default());
    p.insert_object(0, image(Wrap::Square, 0.0, 5.0, 100.0, 100.0), &Arc::default());
    p.insert_object("\u{FFFC}".len(), image(Wrap::Square, 300.0, 5.0, 100.0, 150.0), &Arc::default());
    let layout = Engine::new().layout(&page(vec![Block::para(p)]));
    for item in &layout.pages[0].items {
        let Item::Para(pp) = item else { continue };
        for (li, line) in pp.layout.lines.iter().enumerate() {
            for c in line.clusters.clone() {
                let at = pp.layout.shaped.clusters[c as usize].start as usize;
                if pp.layout.shaped.text[at..].starts_with('b') {
                    return ((pp.x + pp.layout.xs[c as usize]).round() as i32, (pp.line_top(li) + line.gap).round() as i32);
                }
            }
        }
    }
    panic!("no b")
}

#[test]
fn a_line_break_goes_on_beside_an_object_unless_it_clears_it() {
    assert_eq!(after_break(None), (472, 72), "the next gap of the line");
    assert_eq!(after_break(Some([true, false])), (72, 177), "below the left one");
    assert_eq!(after_break(Some([false, true])), (72, 227), "below the right one");
    assert_eq!(after_break(Some([true, true])), (72, 227), "below both");
}

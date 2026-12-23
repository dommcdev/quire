//! Tables among the text keep clear of floating objects, like lines do. Measured in Word.
use quire_layout::{DocLayout, Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// A picture 100 points large, in line with the column's left edge and `y` points down.
fn picture(y: i64, in_cell: bool, wrap: Wrap) -> Paragraph {
    let mut p = Paragraph::new("anchor", Arc::default());
    let anchor = Anchor { wrap, y: y * 12_700, dist: [0; 4], layout_in_cell: in_cell, ..Default::default() };
    let image = Image { media: "x.png".into(), cx: 1_270_000, cy: 1_270_000, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None };
    p.insert_object(0, Inline::Image(image), &Arc::default());
    p
}

/// Rows of 20 points, two cells in each, together `width` twips wide.
fn table(rows: usize, width: i32) -> Table {
    let mut t = Table::new(rows, 2, width, Arc::default());
    t.props.cell_margins = Margins { left: Some(108), right: Some(108), ..Default::default() };
    t.props.fixed_layout = true;
    for (i, row) in t.rows.iter_mut().enumerate() {
        row.props.height = Some((400, HeightRule::Exact));
        for c in &mut row.cells {
            c.props.width = TblWidth { w: width / 2, kind: WidthType::Dxa };
            c.blocks = vec![Block::para(Paragraph::new(&format!("r{i}"), Arc::default()))];
        }
    }
    t
}

fn layout(mode: u8, blocks: Vec<Block>) -> DocLayout {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = mode;
    d.body = blocks;
    Engine::new().layout(&d)
}

/// Where the text of the rows' first cells starts, from the page's margins.
fn rows(l: &DocLayout) -> Vec<(f32, f32)> {
    let mut out: Vec<(String, f32, f32)> = Vec::new();
    for it in &l.pages[0].items {
        if let Item::Para(p) = it
            && let text = p.layout.shaped.text.to_string()
            && text.starts_with('r')
            && !out.iter().any(|o| o.0 == text)
        {
            out.push((text, p.x - 72.0, p.oy - 72.0));
        }
    }
    out.into_iter().map(|o| (o.1, o.2)).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.3
}

#[test]
fn a_table_goes_beside_a_float_or_below_it() {
    let at = |mode, y, width| rows(&layout(mode, vec![Block::para(picture(y, true, Wrap::Square)), Block::Table(Arc::new(table(3, width)))]));
    // From Word 2013 on it moves as a whole.
    let r = at(15, 30, 6000);
    assert!(r.iter().all(|r| near(r.0, 105.65)), "{r:?}");
    let r = at(15, 30, 9360);
    assert!(near(r[0].0, 5.65) && r[0].1 > 130.0 && near(r[2].1 - r[0].1, 40.0), "{r:?}");
    // Before, each row does. (An indent of 0 is for the text there.)
    let r = at(14, 40, 6000);
    assert!(near(r[0].0, 0.0) && near(r[1].0, 100.0) && near(r[2].0, 100.0) && near(r[2].1 - r[0].1, 40.0), "{r:?}");
    let r = at(14, 40, 9360);
    assert!(r[0].1 < 40.0 && r[1].1 > 140.0 && near(r[2].1 - r[1].1, 20.0), "{r:?}");
}

#[test]
fn a_centered_table_is_in_the_middle_of_the_room_left() {
    let mut t = table(1, 3000);
    t.props.align = Some(Align::Center);
    let l = layout(15, vec![Block::para(picture(0, true, Wrap::Square)), Block::Table(Arc::new(t))]);
    // 150 of the 368 points right of the picture.
    assert!(near(rows(&l)[0].0, 100.0 + 109.0 + 5.4), "{:?}", rows(&l));
}

#[test]
fn rows_keep_clear_of_objects_outside_their_cells() {
    let at = |wrap| {
        let mut t = table(3, 9360);
        t.rows[1].cells[1].blocks.push(Block::para(picture(5, false, wrap)));
        let l = layout(14, vec![Block::Table(Arc::new(t))]);
        let image = l.pages[0].items.iter().find_map(|i| if let Item::Image { x, y, .. } = i { Some((x - 72.0, y - 72.0)) } else { None }).unwrap();
        (image, rows(&l))
    };
    // The picture is at the column's edge and counts from the top of its row, which goes below it.
    let (image, r) = at(Wrap::Square);
    assert!(near(image.0, 0.0) && near(image.1, 25.0), "{image:?}");
    assert!(r[0].1 < 20.0 && r[1].1 > 124.0 && near(r[2].1 - r[1].1, 20.0), "{r:?}");
    let (image, r) = at(Wrap::None);
    assert!(near(image.0, 0.0) && near(image.1, 25.0), "{image:?}");
    assert!(near(r[2].1 - r[0].1, 40.0), "{r:?}");
}

#[test]
fn a_rows_largest_margins_are_all_its_cells() {
    let height = |rule, top, bottom| {
        let mut t = table(2, 6000);
        t.props.borders = None;
        t.rows[0].props.height = Some((1000, rule));
        t.rows[0].cells[1].props.margins = Margins { top: Some(top), bottom: Some(bottom), ..Default::default() };
        let r = rows(&layout(15, vec![Block::Table(Arc::new(t))]));
        (r[0].1, r[1].1)
    };
    let (first, second) = height(HeightRule::AtLeast, 200, 300);
    assert!(near(first, 10.0) && near(second, 75.0), "{first} {second}");
    // An exact height doesn't include the bottom one.
    let (first, second) = height(HeightRule::Exact, 200, 300);
    assert!(near(first, 10.0) && near(second, 65.0), "{first} {second}");
}

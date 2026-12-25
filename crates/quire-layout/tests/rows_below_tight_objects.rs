//! Rows go below tight and through objects of their own cells that are placed outside them, going by
//! the object's box and not its outline, but stay where they are if they'd leave the page. Measured
//! in Word: row 2 of a table starts at the object's bottom, and row 1 too if the object touches it.
//! Only tables that reach past the column's right edge do so.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// Where the text of a `width` twips wide table's two 20pt rows starts from the top margin, with an object 100pt high
/// `y` points down in the second, whose outline starts at `outline`, on a page with `room` for text.
fn rows(mode: u8, wrap: Wrap, width: i32, y: f32, outline: i32, room: i32) -> Vec<f32> {
    let mut t = Table::new(2, 2, width, Arc::default());
    t.props.fixed_layout = true;
    t.props.cell_margins = Margins { left: Some(0), right: Some(0), ..Default::default() };
    for (i, row) in t.rows.iter_mut().enumerate() {
        row.props.height = Some((400, HeightRule::Exact));
        row.cells.iter_mut().for_each(|c| c.props.width = TblWidth { w: width / 2, kind: WidthType::Dxa });
        row.cells[0].blocks = vec![Block::para(Paragraph::new(&format!("r{i}"), Arc::default()))];
    }
    let anchor = Anchor {
        wrap,
        y: units::pt_to_emu(y),
        rel_x: AnchorRel::Column,
        rel_y: AnchorRel::Paragraph,
        wrap_polygon: Some(vec![(0, outline), (0, 18000), (21600, 18000), (21600, outline), (0, outline)]),
        dist: [0; 4],
        layout_in_cell: false,
        ..Default::default()
    };
    let image = Image { media: "x.png".into(), cx: units::pt_to_emu(100.0), cy: units::pt_to_emu(100.0), alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None };
    let mut p = Paragraph::new("", Arc::default());
    p.insert_object(0, Inline::Image(image), &Arc::default());
    t.rows[1].cells[1].blocks = vec![Block::para(p)];
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = mode;
    let page = Arc::make_mut(&mut d.final_section);
    page.page_h = page.margin_top + page.margin_bottom + room * 20;
    d.body = vec![Block::Table(Arc::new(t))];
    let l = Engine::new().layout(&d);
    let text = |it: &Item| match it {
        Item::Para(p) if p.layout.shaped.text.starts_with('r') => Some(p.oy - 72.0),
        _ => None,
    };
    l.pages[0].items.iter().filter_map(text).collect()
}

#[test]
fn rows_go_below_their_tight_objects() {
    for mode in [11, 14] {
        for wrap in [Wrap::Tight, Wrap::Through] {
            for (width, y, outline, room, want) in [
                (9400, 4.0, 0, 600, [0.0, 124.0]),
                (9360, 4.0, 0, 600, [0.0, 20.0]),
                (9400, 4.0, 3000, 600, [0.0, 124.0]),
                (9400, 0.0, 3000, 600, [120.0, 140.0]),
                (9400, 4.0, -1500, 600, [124.0, 144.0]),
                (9400, 4.0, 0, 140, [0.0, 20.0]),
            ] {
                let at = rows(mode, wrap, width, y, outline, room);
                assert!(at.len() == 2 && at.iter().zip(want).all(|(a, b)| (a - b).abs() < 1.0), "mode {mode} {wrap:?} {width} {y} {outline} {room}: {at:?} instead of {want:?}");
            }
        }
    }
}

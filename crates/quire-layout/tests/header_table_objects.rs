//! Before Word 2013 an object in a table of a header, placed outside its cell (`layoutInCell="0"`),
//! counts from the top of its row, and only the page's text makes room for it. And tables go beside
//! a wrapped object only where text would start. Measured in Word.
use quire_layout::{DocLayout, Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// A picture 60 points wide and `high`, `x` right of the column and 5 points down.
fn picture(x: i64, high: i64) -> Paragraph {
    let mut p = Paragraph::new("anchor", Arc::default());
    let anchor = Anchor { wrap: Wrap::Square, x: x * 12_700, y: 5 * 12_700, dist: [0; 4], layout_in_cell: false, ..Default::default() };
    let image = Image { media: "x.png".into(), cx: 60 * 12_700, cy: high * 12_700, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None };
    p.insert_object(0, Inline::Image(image), &Arc::default());
    p
}

/// Three rows of 20 points, the second with `p` at the end of its second cell.
fn table(p: Option<Paragraph>) -> Block {
    let mut t = Table::new(3, 2, 6000, Arc::default());
    t.props.fixed_layout = true;
    for (i, row) in t.rows.iter_mut().enumerate() {
        row.props.height = Some((400, HeightRule::AtLeast));
        for c in &mut row.cells {
            c.props.margins = Margins { top: Some(0), bottom: Some(0), left: Some(0), right: Some(0) };
            c.blocks = vec![Block::para(Paragraph::new(&format!("r{i}"), Arc::default()))];
        }
    }
    if let Some(p) = p {
        t.rows[1].cells[1].blocks = vec![Block::para(p)];
    }
    Block::Table(Arc::new(t))
}

fn text(s: &str) -> Block {
    Block::para(Paragraph::new(s, Arc::default()))
}

fn layout(mode: u8, header: Option<Vec<Block>>, body: Vec<Block>) -> DocLayout {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = mode;
    if let Some(blocks) = header {
        d.header_footers = Arc::new(vec![HeaderFooter { kind: HfKind::Header, blocks }]);
        Arc::make_mut(&mut d.final_section).headers.default = Some(0);
    }
    d.body = body;
    Engine::new().layout(&d)
}

/// Where the paragraph starting with `s` starts.
fn at(l: &DocLayout, s: &str) -> (f32, f32) {
    let page = &l.pages[0];
    let found = page.hf_items.iter().chain(&page.items).find_map(|it| match it {
        Item::Para(p) if p.layout.shaped.text.starts_with(s) => Some((p.x + p.layout.lines[0].left, p.oy + p.layout.lines[0].top)),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("no {s}"))
}

fn image(l: &DocLayout) -> (f32, f32) {
    let page = &l.pages[0];
    let found = page.hf_items.iter().chain(&page.items).find_map(|it| if let Item::Image { x, y, .. } = it { Some((*x, *y)) } else { None });
    found.expect("the picture")
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0
}

#[test]
fn a_header_makes_no_room_for_objects_outside_their_cells() {
    let l = layout(14, Some(vec![table(Some(picture(0, 160))), text("after")]), vec![text("body")]);
    let (r0, r1, r2, after) = (at(&l, "r0"), at(&l, "r1"), at(&l, "r2"), at(&l, "after"));
    assert!(near(r1.1 - r0.1, 20.0) && near(r2.1 - r1.1, 20.0) && near(after.1 - r2.1, 20.0), "{r0:?} {r1:?} {r2:?} {after:?}");
    assert!(near(after.0, 72.0), "{after:?}");
    // It's by the column, from its row's top, and the page's text goes beside it.
    let pic = image(&l);
    assert!(near(pic.0, 72.0) && near(pic.1, r1.1 + 5.0), "{pic:?}");
    assert!(near(at(&l, "body").0, 132.0), "{:?}", at(&l, "body"));
}

#[test]
fn from_word_2013_on_the_cell_makes_room() {
    let l = layout(15, Some(vec![table(Some(picture(0, 160))), text("after")]), vec![text("body")]);
    assert!(at(&l, "r2").1 - at(&l, "r1").1 > 160.0);
    assert!(near(at(&l, "body").0, 72.0));
}

#[test]
fn a_table_goes_where_text_would_start() {
    // A gap of 18 points or more left of the object is where text starts: too small for the table,
    // it goes below. (Three rows of a 300pt table, an object in the second.)
    let row = |x| {
        let l = layout(14, None, vec![table(Some(picture(x, 60)))]);
        let (r0, r1) = (at(&l, "r0"), at(&l, "r1"));
        (r1.0 - r0.0, r1.1 - r0.1)
    };
    let beside = row(16);
    assert!(near(beside.0, 76.0) && near(beside.1, 20.0), "{beside:?}");
    let below = row(20);
    assert!(near(below.0, 0.0) && near(below.1, 85.0), "{below:?}");
}

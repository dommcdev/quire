use std::sync::Arc;

use quire_layout::Engine;
use quire_model::*;

fn small_page_doc(height: Option<(i32, HeightRule)>) -> Document {
    let mut doc = Document::default();
    let sect = Arc::make_mut(&mut doc.final_section);
    sect.page_w = 6120;
    sect.page_h = 2880;
    sect.margin_top = 360;
    sect.margin_bottom = 360;
    sect.margin_left = 360;
    sect.margin_right = 360;
    let mut table = Table::new(1, 1, 5400, Arc::default());
    table.rows[0].props.height = height;
    table.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new(&"line\n".repeat(14), Arc::default()))];
    doc.body = vec![Block::Table(Arc::new(table)), Block::para(Paragraph::default())];
    doc
}

#[test]
fn auto_and_zero_row_heights_are_automatic() {
    // Word (16.0.20729, mode 15): `hRule="auto"` with a value, and `exact`
    // or `atLeast` with value 0, all behave as automatic height — the row
    // splits across pages instead of being clipped or held to the value
    // (docs/research/word-row-splits.md rule 8).
    let automatic = Engine::new().layout(&small_page_doc(None)).pages.len();
    assert!(automatic > 1);
    for height in [(1800, HeightRule::Auto), (0, HeightRule::Exact), (0, HeightRule::AtLeast)] {
        let layout = Engine::new().layout(&small_page_doc(Some(height)));
        assert_eq!(layout.pages.len(), automatic, "{height:?}");
    }
}

#[test]
fn page_break_before_moves_the_row() {
    // Word: `pageBreakBefore` on the first paragraph of the first cell moves
    // that row to the next page (research word-row-splits rule 6).
    let mut doc = small_page_doc(None);
    let Block::Table(table) = &mut doc.body[0] else { panic!() };
    let table = Arc::make_mut(table);
    table.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("one", Arc::default()))];
    let mut second = table.rows[0].clone();
    let mut para = Paragraph::new("two", Arc::default());
    para.props.page_break_before = Some(true);
    second.cells[0].blocks = vec![Block::para(para)];
    table.rows.push(second);
    let layout = Engine::new().layout(&doc);
    assert_eq!(layout.pages.len(), 2);
}

#[test]
fn tall_specified_height_aligns_in_the_page_area() {
    // Word (synthetic prints, modes 11/14/15, exact and at-least heights,
    // centre and bottom, merged over one, two and three rows): a specified
    // height taller than the page area is aligned and cut in the page area
    // from the row's top, except an exact height from Word 2013 on, which is
    // used whole (research word-row-splits rules 8 and 9). The small page
    // above has a 108 pt text area; the row is 180 pt exact, bottom-aligned.
    let top = |mode: u8| {
        let mut doc = small_page_doc(Some((3600, HeightRule::Exact)));
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        let Block::Table(table) = &mut doc.body[0] else { panic!() };
        let table = Arc::make_mut(table);
        table.rows[0].cells[0].props.v_align = VAlign::Bottom;
        table.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("one", Arc::default()))];
        let layout = Engine::new().layout(&doc);
        layout.pages[0].items.iter().find_map(|it| match it {
            quire_layout::Item::Para(p) => Some(p.oy + p.layout.lines[0].top),
            _ => None,
        }).unwrap()
    };
    assert!(top(15) - top(14) > 60.0, "legacy {} modern {}", top(14), top(15));
}

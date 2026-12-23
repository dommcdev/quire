//! Shading and borders with floating objects, measured in Word: objects behind the text are under
//! all shading, boxes end at objects the text goes around, and an object counts from the top of its
//! paragraph's box.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const YELLOW: Rgb = Rgb(0xFFFF00);
const RED: Rgb = Rgb(0xFF0000);

/// A picture at `rect` from the paragraph's top left corner.
fn picture(p: &mut Paragraph, rect: [f32; 4], wrap: Wrap, behind: bool) {
    let emu = units::pt_to_emu;
    let anchor = Anchor { wrap, x: emu(rect[0]), y: emu(rect[1]), rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, behind, height: 2048, dist: [0; 4], ..Default::default() };
    let image = Image { media: "x.png".into(), cx: emu(rect[2]), cy: emu(rect[3]), alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None };
    p.insert_object(0, Inline::Image(image), &Arc::default());
}

fn para(words: usize, bordered: bool) -> Paragraph {
    let mut p = Paragraph::new(&"word ".repeat(words), Arc::default());
    let line = Some(Border { space: 4, ..Border::single(12, RED) });
    let borders = bordered.then(|| Borders { top: line, left: line, bottom: line, right: line, ..Default::default() });
    p.props = ParaProps { shading: Some(Some(YELLOW)), borders, line: Some(LineSpacing::Exact(280)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    p
}

fn page(mode: u8, body: Vec<Block>, header: Option<Paragraph>) -> Page {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = mode;
    d.body = body;
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    if let Some(p) = header {
        Arc::make_mut(&mut d.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(p)] });
        Arc::make_mut(&mut d.final_section).headers.default = Some(0);
    }
    Engine::new().layout(&d).pages.remove(0)
}

/// The yellow boxes: left, top, right and bottom from the margins.
fn shades(items: &[Item]) -> Vec<[i32; 4]> {
    let of = |i: &Item| match i {
        Item::Rect { x, y, w, h, color } if *color == YELLOW => Some([x - 72.0, y - 72.0, x + w - 72.0, y + h - 72.0].map(|v| v.round() as i32)),
        _ => None,
    };
    items.iter().filter_map(of).collect()
}

#[test]
fn objects_behind_the_text_are_under_shading() {
    let mut last = para(1, false);
    picture(&mut last, [0.0, -30.0, 100.0, 40.0], Wrap::None, true);
    let p = page(15, vec![Block::para(para(1, false)), Block::para(last)], None);
    let at = |f: fn(&Item) -> bool| p.items.iter().position(f).unwrap();
    assert!(at(|i| matches!(i, Item::Image { .. })) < at(|i| matches!(i, Item::Rect { .. })));
}

#[test]
fn shading_ends_at_wrapped_objects() {
    // Beside the second and the third line.
    let mut p = para(80, false);
    picture(&mut p, [0.0, 20.0, 120.0, 15.0], Wrap::Square, false);
    let boxes = shades(&page(15, vec![Block::para(p)], None).items);
    assert_eq!(boxes[..2], [[-2, 0, 470, 14], [119, 14, 470, 42]], "{boxes:?}");
    assert_eq!(boxes[2][..2], [-2, 42], "{boxes:?}");
    // On both sides of one in the middle.
    let mut p = para(80, false);
    picture(&mut p, [180.0, 0.0, 100.0, 10.0], Wrap::Square, false);
    let mut boxes = shades(&page(15, vec![Block::para(p)], None).items);
    boxes.sort();
    assert!(boxes.contains(&[-2, 0, 182, 14]) && boxes.contains(&[279, 0, 470, 14]), "{boxes:?}");
}

#[test]
fn no_border_beside_an_object() {
    let mut p = para(80, true);
    picture(&mut p, [0.0, 0.0, 120.0, 200.0], Wrap::Square, false);
    let page = page(15, vec![Block::para(p)], None);
    let lines: Vec<f32> = page.items.iter().filter_map(|i| match i {
        Item::Line { x, w, h, .. } if h > w => Some(x - 72.0),
        _ => None,
    }).collect();
    assert!(!lines.is_empty() && lines.iter().all(|x| *x > 470.0), "{lines:?}");
    // The object is level with the box's top line, not with the text.
    let y = page.items.iter().find_map(|i| if let Item::Image { y, .. } = i { Some(*y) } else { None });
    assert!((y.unwrap() - 72.0).abs() < 0.1, "{y:?}");
}

#[test]
fn header_text_goes_around_its_objects_from_word_2013_on() {
    for (mode, left) in [(14, -2), (15, 119)] {
        let mut p = para(5, false);
        picture(&mut p, [0.0, 0.0, 120.0, 10.0], Wrap::Square, false);
        let page = page(mode, vec![Block::para(Paragraph::new("body", Arc::default()))], Some(p));
        assert_eq!(shades(&page.hf_items)[0][0], left, "{mode}");
    }
}

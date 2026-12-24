//! A heading kept with the next paragraph goes on with it when that one's own floating box, as wide
//! as the column, leaves its text no room above the page's end (measured in Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn a_heading_follows_text_its_box_pushes_on() {
    let chars = Arc::new(CharProps { size: Some(24), ..Default::default() });
    let line = |text: &str, keep: bool| {
        let mut p = Paragraph::new(text, chars.clone());
        (p.props.line, p.props.keep_next) = (Some(LineSpacing::Exact(480)), Some(keep));
        p
    };
    let page_of_heading = |width: i64| {
        // 27 lines of 24 pt fit a page: 24, the heading and room for two.
        let mut body: Vec<Block> = (0..24).map(|_| Block::para(line("x", false))).collect();
        body.push(Block::para(line("Heading", true)));
        let mut p = line("text", false);
        let anchor = Anchor { wrap: Wrap::Square, rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, y: 25 * 12700, ..Default::default() };
        p.insert_object(0, Inline::Image(Image { media: "".into(), cx: width * 12700, cy: 300 * 12700, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None }), &chars);
        body.push(Block::para(p));
        let l = Engine::new().layout(&Document { body, ..Default::default() });
        l.pages.iter().position(|p| p.items.iter().any(|i| matches!(i, Item::Para(p) if &*p.layout.shaped.text == "Heading"))).unwrap()
    };
    assert_eq!(page_of_heading(450), 1);
    assert_eq!(page_of_heading(100), 0);
}

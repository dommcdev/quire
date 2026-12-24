//! Beside an object, a tab to a stop at the text's right edge goes on to the next line, and past
//! the object from a line's start. A right one stays if no other tab follows. Each case is what
//! Word did beside a picture ending in the middle of the text.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// How many lines of `text` start beside the object, and how many below it.
fn lines(text: &str, stops: &[(TabAlign, i32)]) -> (usize, usize) {
    let object = Drawing {
        cx: units::pt_to_emu(230.0),
        cy: units::pt_to_emu(45.0),
        anchor: Some(Anchor { wrap: Wrap::Square, rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, ..Default::default() }),
        parts: Vec::new(),
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    };
    let mut p = Paragraph::new(text, Arc::default());
    p.insert_object(text.len(), Inline::Shape(Arc::new(object)), &Arc::default());
    let mut doc = Document::default();
    // No default stop at the edge.
    let edge = 9072;
    let page = Arc::make_mut(&mut doc.final_section);
    page.margin_right = page.page_w - page.margin_left - edge;
    let tabs: Vec<_> = stops.iter().map(|&(align, back)| TabStop { pos: edge - back, align, leader: TabLeader::None }).collect();
    p.props = ParaProps { tabs: Some(tabs.into()), ..Default::default() };
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let Some(Item::Para(p)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!() };
    let below = p.layout.lines.iter().filter(|l| l.top + l.gap >= 44.0).count();
    (p.layout.lines.len() - below, below)
}

#[test]
fn a_tab_to_the_edge_goes_past_the_object() {
    use TabAlign::{Left, Right};
    assert_eq!(lines("\t\t", &[(Right, 0)]), (0, 2));
    assert_eq!(lines("\t\t", &[(Left, 0)]), (0, 2));
    assert_eq!(lines("ab\t\t", &[(Right, 0)]), (1, 2));
    assert_eq!(lines("ab\t", &[(Left, 0)]), (1, 1));
    assert_eq!(lines("\t\t", &[(Right, 72)]), (2, 0));
    assert_eq!(lines("\t\t", &[(Left, 72)]), (2, 0));
    assert_eq!(lines("\t\t", &[(Left, 2268), (Right, 0)]), (1, 0));
    assert_eq!(lines("\t\t\t", &[(Left, 2268), (Right, 0)]), (2, 0));
}

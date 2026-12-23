//! A drawing anchored behind the page break that opens its paragraph is placed from above the space
//! before the text has again there before Word 2013 (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

#[test]
fn a_drawing_after_an_opening_break_is_placed_from_above_the_space_before() {
    // (Word 2013 drops the space.)
    for (mode, text_y) in [(14, 56.7), (15, 0.0)] {
        let mut d = Document::default();
        Arc::make_mut(&mut d.settings).compat_mode = mode;
        let anchor = Anchor { rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, wrap: Wrap::None, ..Default::default() };
        let picture = Image { media: "a.png".into(), cx: 914_400, cy: 914_400, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None };
        let mut p = Paragraph::new(&format!("{PAGE_BREAK}{OBJ}after"), Arc::default());
        p.props.space_before = Some(1134);
        p.objects = vec![Inline::Image(picture)];
        d.body = vec![Block::para(Paragraph::new("before", Arc::default())), Block::para(p)];
        let l = Engine::new().layout(&d);
        let page = &l.pages[1];
        let y = page.items.iter().find_map(|i| if let Item::Image { y, .. } = i { Some(*y) } else { None }).unwrap();
        let text = page.items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.line_top(p.lines.start as usize)) } else { None }).unwrap();
        assert!((y - page.margin_top).abs() < 0.1, "{mode}: {y}");
        assert!((text - page.margin_top - text_y).abs() < 0.1, "{mode}: {text}");
    }
}

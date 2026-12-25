use quire_layout::{Band, Engine, Item, para::break_lines};
use quire_model::{Block, Document, Paragraph};
use std::sync::Arc;

#[test]
fn minimum_wrap_width_excludes_negative_indent() {
    let mut p = Paragraph::new("Example", Arc::default());
    p.props.indent_left = Some(-1200);
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let layout = Engine::new().layout(&doc);
    let Item::Para(pp) = &layout.pages[0].items[0] else { panic!() };
    let pl = &pp.layout;
    // Word: a 45 pt word fits in 19 + 60 pt, but goes below the float at 17 + 60 pt.
    for (left, top) in [(17.0, 7.3), (19.0, 0.0)] {
        let band = Band { top: -31.7, bottom: 7.3, left, right: 500.0, largest_only: false, poly: false };
        let wrapped = break_lines(pl.shaped.clone(), pl.geom.clone(), 468.0, None, &[band]);
        assert!((wrapped.height - pl.height - top).abs() < 0.05);
    }
}

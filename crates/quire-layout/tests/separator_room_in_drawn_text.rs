//! The letters after a line separator are drawn where the layout has them: past its room (measured
//! in Word).
use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

#[test]
fn drawn_letters_leave_room_for_a_blank_separator() {
    let mut eng = Engine::new();
    let props = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(40), ..Default::default() });
    let text = "a\u{2028}b";
    let l = eng.layout(&Document { body: vec![Block::para(Paragraph::new(text, props))], ..Default::default() });
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    let p = p.layout.clone();
    let style = &p.shaped.styles[p.shaped.clusters[0].style as usize];
    let runs = eng.shaper.glyph_runs(text, style);
    let last = runs.last().unwrap().glyphs.last().unwrap().1;
    assert!((last - (p.xs[2] - p.xs[0])).abs() < 0.05, "{last} {:?}", p.xs);
    assert!((p.advs[1] - 10.0).abs() < 0.05, "{}", p.advs[1]);
}

//! An empty paragraph is as high as its mark's font at full size, superscript or not; `w:position`
//! moves its line box as it does that of text, never below nothing (measured in Word: 20pt Times
//! New Roman).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn height(text: &str, props: CharProps) -> f32 {
    let mut d = Document::default();
    Arc::make_mut(&mut d.styles).default_para.line = Some(LineSpacing::Multiple(1.0));
    d.styles_changed();
    d.body = vec![Block::para(Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all("Times New Roman"), size: Some(40), ..props })))];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].height) } else { None }).unwrap()
}

#[test]
fn raised_and_lowered_marks_move_the_line_box() {
    let at = |position| height("", CharProps { position: Some(position), ..Default::default() });
    // A little up or down leaves the height as it is; past the descent it grows.
    for (position, h) in [(0, 23.0), (2, 23.0), (-24, 23.0), (24, 30.7)] {
        assert!((at(position) - h).abs() < 0.1, "{position}: {}", at(position));
    }
}

#[test]
fn script_marks_count_at_full_size() {
    for vert_align in [VertAlign::Super, VertAlign::Sub] {
        let props = CharProps { vert_align: Some(vert_align), ..Default::default() };
        assert!((height("", props) - 23.0).abs() < 0.1);
    }
}

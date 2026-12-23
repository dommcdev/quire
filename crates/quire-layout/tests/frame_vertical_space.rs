//! The text above a text frame goes below it where the frame's `w:vSpace` reaches it, though the
//! frame stays. Before Word 2013 a frame in line with the text only keeps its space from the next
//! one in line. Measured in Word: how far below the margin AAA (9pt), BBB (24pt, framed), CCC (11pt,
//! framed) and DDD (9pt) are.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn tops(compat: u32, frames: [&str; 2]) -> Vec<f32> {
    let para = |text: &str, size: u16, frame: Option<&str>| {
        let props = Arc::new(CharProps { size: Some(2 * size), ..Default::default() });
        let mut p = Paragraph::new(text, props.clone());
        p.mark = props;
        p.props.extra = frame.map(|a| format!(r#"<w:framePr {a} w:hSpace="187" w:wrap="notBeside" w:vAnchor="text" w:hAnchor="page" w:xAlign="center"/>"#).into());
        Block::para(p)
    };
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Times New Roman");
    st.default_para = ParaProps { line: Some(LineSpacing::Multiple(1.0)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    d.styles_changed();
    Arc::make_mut(&mut d.settings).compat_mode = compat as _;
    d.body = vec![para("AAA", 9, None), para("BBB", 24, Some(frames[0])), para("CCC", 11, Some(frames[1])), para("DDD", 9, None)];
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    let l = Engine::new().layout(&d);
    let top = |i: u32| l.pages[0].items.iter().find_map(|it| if let Item::Para(pp) = it { (pp.path[..] == [i]).then_some(pp.oy + pp.layout.lines[0].gap - 72.0) } else { None });
    (0..4).map(|i| top(i).unwrap()).collect()
}

fn check(compat: u32, frames: [&str; 2], word: [f32; 4]) {
    let got = tops(compat, frames);
    assert!(got.iter().zip(word).all(|(g, w)| (g - w).abs() < 0.7), "{compat} {frames:?}: {got:?}, Word {word:?}");
}

#[test]
fn text_above_a_frame_goes_around_its_space() {
    for compat in [14, 15] {
        check(compat, [r#"w:w="9360" w:vSpace="187" w:y="1""#, r#"w:w="9072" w:vSpace="187" w:y="1""#], [79.8, 10.5, 57.7, 90.1]);
        check(compat, [r#"w:w="9360" w:vSpace="187" w:y="200""#, r#"w:w="9072" w:vSpace="187" w:y="200""#], [0.0, 20.5, 20.4, 57.3]);
    }
}

#[test]
fn frames_in_line_keep_their_space_from_each_other() {
    let frames = [r#"w:w="9360" w:vSpace="187""#, r#"w:w="9072" w:vSpace="187""#];
    check(14, frames, [0.0, 10.4, 47.2, 60.0]);
    check(15, frames, [79.7, 10.4, 57.6, 90.0]);
}

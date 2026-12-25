//! Line numbers stand at the margin, or beside the float their line goes right of, whatever the
//! alignment and indents of the text (measured in Word, modes 11, 14 and 15: a number ends 18pt
//! left of the margin at 72pt, or of the edge at 156pt of a 75pt wide float 9pt from its text).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// Where the line numbers of paragraphs so aligned and indented (left and first line) end.
fn ends(paras: &[(Align, i32, i32, bool)], float: bool) -> Vec<f32> {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Times New Roman");
    st.default_chars.size = Some(24);
    st.default_para.space_after = Some(0);
    d.styles_changed();
    d.body = paras
        .iter()
        .map(|&(align, left, first, bidi)| {
            let props = ParaProps { align: Some(align), indent_left: Some(left), indent_first: Some(first), bidi: Some(bidi), ..Default::default() };
            let mut p = Paragraph::new("text", Arc::default());
            p.props = props;
            p
        })
        .enumerate()
        .map(|(i, mut p)| {
            if float && i == 0 {
                let anchor = Anchor { wrap: Wrap::Square, rel_x: AnchorRel::Margin, dist: [0, 0, 0, 114_300], ..Default::default() };
                let img = Image { media: "".into(), cx: 952_500, cy: 2_540_000, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None };
                p.insert_object(0, Inline::Image(img), &Arc::default());
            }
            Block::para(p)
        })
        .collect();
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    s.line_numbers = Some(LineNumbers { count_by: 1, start: 1, distance: None, restart: LineNumberRestart::Continuous });
    let l = Engine::new().layout(&d);
    // (A digit is 6pt wide.)
    l.pages[0].items.iter().filter_map(|i| if let Item::Label { x, .. } = i { Some((x + 6.0).round()) } else { None }).collect()
}

const PARAS: [(Align, i32, i32, bool); 7] = [
    (Align::Left, 0, 0, false),
    (Align::Center, 0, 0, false),
    (Align::Right, 0, 0, false),
    (Align::Left, 0, 720, false),
    (Align::Left, 2880, 0, false),
    (Align::Center, 2880, 0, false),
    (Align::Left, 0, 0, true),
];

#[test]
fn at_the_margin() {
    assert_eq!(ends(&PARAS, false), [54.0; 7]);
}

#[test]
fn beside_a_float() {
    assert_eq!(ends(&PARAS, true), [138.0, 138.0, 138.0, 138.0, 138.0, 138.0, 54.0]);
}

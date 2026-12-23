//! Indents in hundredths of a character (`w:leftChars` and the like) and letter spacing of
//! full-width letters with `balanceSingleByteDoubleByteWidth`. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn chars(left: Option<i32>, first: Option<i32>) -> IndentChars {
    IndentChars { left, first, right: None }
}

fn twips(left: Option<i32>, first: Option<i32>, c: IndentChars) -> ParaProps {
    ParaProps { indent_left: left, indent_first: first, indent_chars: c, ..Default::default() }
}

fn doc(style: ParaProps, direct: ParaProps, run: CharProps) -> Document {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.size = Some(20);
    st.default_para = ParaProps::default();
    let id = st.default_of(StyleKind::Paragraph).unwrap().id.clone();
    let s = st.styles.iter_mut().find(|s| s.id == id).unwrap();
    s.chars.size = Some(20);
    s.para = style;
    d.styles_changed();
    let mut p = Paragraph::new(&"nun ".repeat(60), Arc::new(run));
    p.props = direct;
    d.body = vec![Block::para(p)];
    d
}

/// Where the first line and the next start.
fn starts(d: &Document) -> (f32, f32) {
    let l = Engine::new().layout(d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some((p.layout.lines[0].left, p.layout.lines[1].left)) } else { None }).unwrap()
}

fn check(style: ParaProps, direct: ParaProps, want: (f32, f32)) {
    let got = starts(&doc(style.clone(), direct.clone(), CharProps::default()));
    assert!((got.0 - want.0).abs() < 0.1 && (got.1 - want.1).abs() < 0.1, "{got:?} {want:?} {style:?} {direct:?}");
}

#[test]
fn indents_in_characters_go_before_those_in_twips() {
    let none = ParaProps::default;
    let c = chars;
    check(none(), twips(Some(400), None, c(Some(300), None)), (30.0, 30.0));
    check(twips(None, None, c(Some(300), None)), twips(Some(400), None, c(None, None)), (30.0, 30.0));
    // A hanging line starts at the indent, which then doesn't count in twips.
    check(none(), twips(Some(1000), None, c(None, Some(-200))), (0.0, 20.0));
    check(none(), twips(None, Some(-400), c(Some(300), None)), (30.0, 50.0));
    check(none(), twips(Some(900), None, c(None, Some(150))), (60.0, 45.0));
    // Zero lifts one in characters.
    check(twips(Some(1000), Some(-700), c(Some(300), None)), twips(None, None, c(Some(0), None)), (15.0, 50.0));
}

#[test]
fn a_character_is_the_normal_styles_or_the_first_ones() {
    let run = || CharProps { size: Some(32), spacing: Some(40), ..Default::default() };
    let p = || twips(None, None, chars(Some(300), Some(200)));
    let near = |d: &Document, want: f32| {
        let got = starts(d);
        assert!((got.0 - want).abs() < 0.1 && (got.1 - 30.0).abs() < 0.1, "{got:?} {want}");
    };
    let mut d = doc(ParaProps::default(), p(), run());
    near(&d, 30.0 + 2.0 * 18.0);
    Arc::make_mut(&mut d.settings).balance_double_byte = true;
    near(&d, 30.0 + 2.0 * 20.0);
}

#[test]
fn letter_spacing_counts_twice_for_full_width_letters() {
    let width = |balance: bool, text: &str| {
        let run = CharProps { spacing: Some(40), ..Default::default() };
        let mut d = Document { body: vec![Block::para(Paragraph::new(text, Arc::new(run)))], ..Default::default() };
        Arc::make_mut(&mut d.settings).balance_double_byte = balance;
        let l = Engine::new().layout(&d);
        l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].right - p.layout.lines[0].left) } else { None }).unwrap()
    };
    assert!((width(true, "漢漢漢漢") - width(false, "漢漢漢漢") - 8.0).abs() < 0.1);
    assert!((width(true, "nnnn") - width(false, "nnnn")).abs() < 0.01);
}

#[test]
fn a_new_indent_replaces_those_in_characters() {
    let mut d = doc(twips(None, None, chars(Some(300), Some(-200))), ParaProps::default(), CharProps::default());
    let at = Pos::new(Story::Body, [0u32].into_iter().collect(), 0);
    d.format_paras(&at, &at, &|p| p.indent_left = Some(1440));
    let got = starts(&d);
    assert!((got.0 - 52.0).abs() < 0.1 && (got.1 - 72.0).abs() < 0.1, "{got:?}");
}

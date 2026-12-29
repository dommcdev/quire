//! A right-to-left paragraph (`w:bidi`) is a mirror image: alignment, indents and tabs count from
//! its right edge. Numbers measured in Word on a 468pt wide column.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn place(text: &str, props: ParaProps) -> ParaPlace {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Carlito");
    st.default_chars.size = Some(22);
    let mut p = Paragraph::new(text, Arc::default());
    p.props = ParaProps { bidi: Some(true), ..props };
    d.body = vec![Block::para(p)];
    d.styles_changed();
    let l = Engine::new().layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else { panic!("expected a paragraph") };
    assert!((pp.layout.width - 468.0).abs() < 0.1);
    pp.clone()
}

fn lay(text: &str, props: ParaProps) -> Arc<ParaLayout> {
    place(text, props).layout
}

#[test]
fn right_to_left_paragraphs_align_indent_and_tab_from_the_right() {
    let near = |a: f32, b: f32| assert!((a - b).abs() < 0.6, "{a} is not {b}");

    for align in [None, Some(Align::Left), Some(Align::Justify)] {
        near(lay("hello", ParaProps { align, ..Default::default() }).lines[0].right, 468.0);
    }
    near(lay("hello", ParaProps { align: Some(Align::Right), ..Default::default() }).lines[0].left, 0.0);

    // Left 72pt, right 36pt, first line 18pt: text ends at 378 on the first line, then at 396.
    // The last line of a justified paragraph isn't stretched and stays on the right.
    let text = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore et dolore ma";
    let ind = ParaProps { indent_left: Some(1440), indent_right: Some(720), indent_first: Some(360), ..Default::default() };
    let l = lay(text, ParaProps { align: Some(Align::Justify), ..ind.clone() });
    near(l.lines[0].left, 36.0);
    near(l.lines[0].right, 378.0);
    near(l.lines[1].right, 396.0);
    assert!(l.lines[1].left > 100.0);
    let l = lay(text, ParaProps { align: Some(Align::Right), ..ind });
    near(l.lines[0].left, 36.0);
    near(l.lines[1].left, 36.0);

    // The text after a tab sits to the left of the text before it, at 144pt from the right.
    let tabs = Some(Arc::from([TabStop { pos: 2880, align: TabAlign::Left, leader: TabLeader::None }]));
    let p = place("aa\tbb", ParaProps { tabs, ..Default::default() });
    let l = &p.layout;
    near(l.xs[1] + l.advs[1], 468.0);
    near(l.xs[4] + l.advs[4], 324.0);
    assert_eq!(p.hit(0, p.x + l.xs[4] + 0.1, false), 4);
    assert_eq!(p.hit(0, p.x + l.xs[0] + 0.1, false), 0);
}

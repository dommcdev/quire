//! What's wider than its line starts at the line's edge, however the paragraph is aligned (measured
//! in Word).
use quire_layout::{Engine, Item};
use quire_model::*;

/// How far the picture `width` points wide is from the left of the 468pt wide column.
fn at(width: i64, align: Align, edit: impl Fn(&mut ParaProps)) -> f32 {
    let picture = Image { media: "a".into(), cx: width * 12_700, cy: 254_000, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: None, source_xml: None };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Image(picture), &Default::default());
    p.props.align = Some(align);
    edit(&mut p.props);
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let l = Engine::new().layout(&doc);
    let Item::Para(p) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else { unreachable!() };
    p.x + p.layout.lines[0].left - 72.0
}

#[test]
fn wide_pictures_start_at_the_edge() {
    for (align, narrow) in [(Align::Left, 0.0), (Align::Center, 34.0), (Align::Right, 68.0), (Align::Justify, 0.0)] {
        assert!((at(400, align, |_| {}) - narrow).abs() < 0.1, "{align:?}");
        assert!(at(500, align, |_| {}).abs() < 0.1, "{align:?}");
        assert!((at(460, align, |p| p.indent_left = Some(400)) - 20.0).abs() < 0.1, "{align:?}");
        assert!((at(500, align, |p| p.indent_left = Some(-400)) + 20.0).abs() < 0.1, "{align:?}");
    }
}

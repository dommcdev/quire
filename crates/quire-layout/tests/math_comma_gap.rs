use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const EM: f32 = 20.0;

fn width(xml: &str) -> f32 {
    let props = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some((EM * 2.0) as u16), ..Default::default() });
    let mut p = Paragraph::new("q z", props.clone());
    p.insert_object(2, Inline::Opaque(format!("<m:oMath>{xml}</m:oMath>").into()), &props);
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let Some(Item::Para(pp)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!("no text") };
    let ObjBox::Math { w, .. } = &pp.layout.shaped.objects[0] else { panic!("no equation") };
    *w
}

fn run(t: &str) -> String {
    format!("<m:r><m:t>{t}</m:t></m:r>")
}

#[test]
fn two_spaces_after_a_math_comma_are_two_ems() {
    // Word, 20pt: the gap grows from 3.33pt to 40pt, in one run or across runs.
    let single = width(&run("x, y"));
    for xml in [run("x,  y"), run("x,") + &run("  ") + &run("y")] {
        assert!((width(&xml) - single - 36.67).abs() < 0.15);
    }
    assert!(width(&run("x,   y")) < single + 15.0);
    assert!(width(&run("x;  y")) < single + 15.0);
}

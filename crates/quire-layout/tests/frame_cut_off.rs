//! A text frame of an exact height is cut off there, its borders included (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn clips(rule: &str, borders: bool, space: u32) -> Vec<Option<[f32; 4]>> {
    let mut p = Paragraph::new("one two three four five six seven eight nine ten eleven", Arc::default());
    p.props.extra = Some(format!(r#"<w:framePr w:w="1500" w:h="600" w:hRule="{rule}" w:hSpace="{space}" w:hAnchor="page" w:vAnchor="page" w:x="2000" w:y="3000"/>"#).into());
    if borders {
        let side = Some(Border::single(4, Rgb::BLACK));
        p.props.borders = Some(Borders { left: side, right: side, top: side, bottom: side, ..Default::default() });
    }
    let doc = Document { body: vec![Block::para(p), Block::para(Paragraph::new("text", Arc::default()))], ..Default::default() };
    let l = Engine::new().layout(&doc);
    let items = &l.pages[0].items;
    // The frame's text and lines are all between the two.
    let at: Vec<usize> = (0..items.len()).filter(|&i| matches!(items[i], Item::Clip(_))).collect();
    if let [from, to] = at[..] {
        let inside = |it: &Item| matches!(it, Item::Line { .. }) || matches!(it, Item::Para(pp) if pp.path[0] == 0);
        assert!(items.iter().enumerate().all(|(i, it)| matches!(it, Item::Clip(_)) || inside(it) == (from < i && i < to)));
    }
    items.iter().filter_map(|it| if let Item::Clip(area) = it { Some(*area) } else { None }).collect()
}

#[test]
fn an_exact_frame_is_cut_off() {
    let near = |got: Option<[f32; 4]>, want: [f32; 4]| assert!(got.is_some_and(|g| g.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.3)), "{got:?} instead of {want:?}");
    let [area, None] = clips("exact", false, 0)[..] else { panic!("not cut off once") };
    near(area, [100.0, 150.0, 75.0, 30.0]);
    // With room for its borders (half a point, and 1.5 from the text).
    let [area, None] = clips("exact", true, 0)[..] else { panic!("not cut off once") };
    near(area, [98.0, 150.0, 79.0, 30.0]);
    // The space beside it counts, too.
    let [area, None] = clips("exact", true, 400)[..] else { panic!("not cut off once") };
    near(area, [78.0, 150.0, 119.0, 30.0]);
    assert!(clips("atLeast", true, 0).is_empty());
}

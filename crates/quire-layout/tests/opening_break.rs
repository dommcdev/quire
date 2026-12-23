//! A page or column break opening a paragraph stands on a bare line of its own: the list label,
//! first-line indent and borders go with the text after it. Measured in Word (modes 11, 14, 15).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn lay(brk: char, compat_mode: u8, props: ParaProps) -> DocLayout {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = compat_mode;
    Arc::make_mut(&mut d.final_section).columns = 2;
    let mut before = Paragraph::new("before", Arc::default());
    before.props.space_after = Some(160);
    let mut p = Paragraph::new(&format!("{brk}after"), Arc::default());
    p.props = ParaProps { space_before: Some(1200), shading: Some(Some(Rgb(0x00FF00))), ..props };
    d.body = vec![Block::para(before), Block::para(p)];
    Engine::new().layout(&d)
}

/// The part of the broken paragraph on the last column: its x and y in the text area, and layout.
fn after(l: &DocLayout) -> (f32, f32, Arc<ParaLayout>) {
    let page = l.pages.last().unwrap();
    let Some(Item::Para(pp)) = page.items.iter().rfind(|i| matches!(i, Item::Para(_))) else { panic!("no paragraph") };
    let li = pp.lines.start as usize;
    assert_eq!(li, 1);
    (pp.layout.lines[li].left, pp.line_top(li) - page.margin_top, pp.layout.clone())
}

#[test]
fn text_after_an_opening_break_is_the_first_line() {
    let near = |a: f32, b: f32| assert!((a - b).abs() < 0.1, "{a} is not {b}");
    for brk in [COLUMN_BREAK, PAGE_BREAK] {
        // Space before (60pt) is dropped from Word 2013; earlier it's kept, less the 8pt after
        // the previous paragraph.
        for (mode, y) in [(11, 52.0), (14, 52.0), (15, 0.0)] {
            let l = lay(brk, mode, ParaProps { indent_first: Some(1134), ..Default::default() });
            let (x, top, _) = after(&l);
            near(x, 56.7);
            near(top, y);
        }
    }
}

#[test]
fn an_opening_break_is_shaded_but_not_bordered() {
    let line = Some(Border::single(24, Rgb::BLACK));
    let borders = Some(Borders { top: line, bottom: line, left: line, right: line, ..Default::default() });
    let l = lay(PAGE_BREAK, 15, ParaProps { borders, ..Default::default() });
    let count = |p: usize| {
        let items = &l.pages[p].items;
        (items.iter().filter(|i| matches!(i, Item::Rect { .. })).count(), items.iter().filter(|i| matches!(i, Item::Line { .. })).count())
    };
    assert_eq!(count(0), (1, 0));
    assert_eq!(count(1), (1, 4));
}

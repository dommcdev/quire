//! The space before of a new section's first paragraph is less the space after of the empty paragraph
//! that ends the section above, never that of the text before it, whether or not that empty paragraph
//! finds room on its page. Measured in Word (modes 14 and 15) on pages with 156 points for text.

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn paragraph(text: &str, before: i32, after: i32) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    let props = &mut p.props;
    (props.space_before, props.space_after) = (Some(before * 20), Some(after * 20));
    props.line = Some(LineSpacing::Exact(400));
    p
}

fn section() -> Section {
    Section { page_w: 8000, page_h: 6000, margin_top: 1440, margin_bottom: 1440, ..Default::default() }
}

/// How far down its page the text after a section break is that asks for 100 points before it.
fn down(mut above: Vec<Paragraph>, mark_text: &str, mark_after: i32) -> f32 {
    let mut mark = paragraph(mark_text, 0, mark_after);
    mark.section = Some(Arc::new(section()));
    above.extend([mark, paragraph("next", 100, 0)]);
    let last = above.len() as u32 - 1;
    let doc = Document { body: above.into_iter().map(Block::para).collect(), final_section: section().into(), ..Default::default() };
    let l = Engine::new().layout(&doc);
    let page = l.pages.last().unwrap();
    page.items.iter().find_map(|i| if let Item::Para(p) = i { (p.path[0] == last).then_some(p.oy - 72.0) } else { None }).unwrap()
}

#[test]
fn only_the_section_marks_own_space_after_counts() {
    let text = |lines: usize, after| (1..=lines).map(|i| paragraph("a", 0, if i == lines { after } else { 0 })).collect::<Vec<_>>();
    let cases = [
        // The mark has room.
        (text(1, 30), "", 0, 100.0),
        (text(1, 30), "", 20, 80.0),
        // It hasn't.
        (text(1, 200), "", 0, 100.0),
        (text(1, 200), "", 30, 70.0),
        (text(7, 40), "", 20, 80.0),
        // It's after a page break, or has it.
        (vec![paragraph("a\u{c}", 0, 40)], "", 20, 80.0),
        (text(1, 40), "\u{c}", 20, 80.0),
    ];
    for (k, (above, mark, after, expected)) in cases.into_iter().enumerate() {
        let got = down(above, mark, after);
        assert!((got - expected).abs() < 0.1, "case {k}: {got}, not {expected}");
    }
}

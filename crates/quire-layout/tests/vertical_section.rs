use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn vertical_body_runs_down_from_top_and_advances_left() {
    // Word, Letter with a 50pt top margin: text starts at y=50, and the two
    // 24pt exact lines have left edges at x=513.56 and x=489.56.
    for dir in ["rl", "tbRl"] {
        let mut doc = Document::default();
        let section = Arc::make_mut(&mut doc.final_section);
        section.margin_top = 1000;
        section.extra = Some(format!("<w:textDirection w:val=\"{dir}\"/>").into());
        doc.body = ["First", "Second"]
            .map(|text| {
                let mut p = Paragraph::new(text, Arc::default());
                p.props.line = Some(LineSpacing::Exact(480));
                p.props.space_after = Some(0);
                Block::para(p)
            })
            .into();
        let layout = Engine::new().layout(&doc);
        let page = &layout.pages[0];
        assert!(page.vertical);
        let [Item::Para(a), Item::Para(b)] = page.items.as_slice() else {
            panic!("expected two lines")
        };
        assert_eq!(a.x, 50.0);
        assert_eq!(a.layout.width, 670.0);
        assert_eq!(b.line_top(0) - a.line_top(0), 24.0);
    }
}

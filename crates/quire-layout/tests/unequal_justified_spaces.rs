use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn unequal_spaces_grow_proportionally_until_half_their_width() {
    // Word PDF: origin of the b after three 10 pt spaces and before three
    // 22 pt spaces. The first line is compressed, stretched, then stretched
    // beyond the proportional limit. Values include the 72 pt page margin.
    let mut engine = Engine::new();
    for (twips, expected) in [(3825, 122.90), (3996, 125.54), (4610, 138.86)] {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = 15;
        let chars = CharProps {
            fonts: Fonts::all("Arial"),
            size: Some(24),
            kern: Some(0),
            ..Default::default()
        };
        let mut p = Paragraph::new(
            "one two six big red sun today extraordinary",
            Arc::new(chars),
        );
        p.format_range(0, 12, &|c| c.size = Some(20));
        p.format_range(12, 24, &|c| c.size = Some(44));
        p.props.align = Some(Align::Justify);
        p.props.indent_right = Some(9360 - twips);
        doc.body = vec![Block::para(p)];
        let layout = engine.layout(&doc);
        let Item::Para(pp) = &layout.pages[0].items[0] else {
            panic!()
        };
        let actual = pp.x + pp.layout.xs[12];
        assert!(
            (actual - expected).abs() < 0.25,
            "{twips}: {actual} vs {expected}"
        );
    }
}

//! Measured in Word modes 11, 14 and 15, with 8 pt remaining on the first page.

use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn displayed_equation_keeps_excess_space_before_on_next_page() {
    let mut engine = Engine::new();
    for (prefix, after, expected) in [("", 0, 20.0), ("", 5, 15.0), ("", 15, 5.0), ("mix", 0, 0.0)]
    {
        let style = Arc::new(CharProps {
            fonts: Fonts::all("Times New Roman"),
            size: Some(20),
            ..Default::default()
        });
        let mut first = Paragraph::new("first", style.clone());
        first.props.line = Some(LineSpacing::Exact(640 * 20));
        first.props.space_after = Some(after * 20);
        let mut eq = Paragraph::new(prefix, style.clone());
        eq.props.space_before = Some(400);
        let xml = "<m:oMathPara><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></m:oMathPara>";
        eq.insert_object(prefix.len(), Inline::Opaque(xml.into()), &style);
        let section = Section {
            page_h: 15840,
            margin_top: 1440,
            margin_bottom: 1440,
            ..Default::default()
        };
        let doc = Document {
            body: vec![Block::para(first), Block::para(eq)],
            final_section: section.into(),
            ..Default::default()
        };
        let layout = engine.layout(&doc);
        let y = layout.pages[1]
            .items
            .iter()
            .find_map(|i| {
                if let Item::Para(p) = i {
                    Some(p.oy)
                } else {
                    None
                }
            })
            .unwrap();
        assert!(
            (y - 72.0 - expected).abs() < 0.1,
            "{prefix:?}, after {after}: y={y}"
        );
    }
}

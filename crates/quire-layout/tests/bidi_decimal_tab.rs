use quire_layout::{Engine, Item};
use quire_model::{Block, CharProps, Document, Fonts, Paragraph, TabAlign, TabLeader, TabStop};
use std::sync::Arc;

#[test]
fn rtl_decimal_tabs_anchor_the_left_edge_of_the_point() {
    // Word 11/14/15 compatibility, 468 pt column at x=72, 90 pt stop:
    // the point in 12.3 is at x=450.17, and 123 ends at x=450.3.
    let mut engine = Engine::new();
    for (label, value, digits) in [
        ("אב", "12.3", 2),
        ("سم", "1.23", 1),
        ("AB", "123", 3),
        ("אב", "12%", 2),
    ] {
        let mut doc = Document::default();
        let chars = CharProps {
            fonts: Fonts::all("Arial"),
            size: Some(24),
            ..Default::default()
        };
        let mut p = Paragraph::new(&format!("{label}\t{value}"), Arc::new(chars));
        p.props.bidi = Some(true);
        p.props.indent_left = Some(600);
        p.props.tabs = Some(Arc::from([TabStop {
            pos: 1800,
            align: TabAlign::Decimal,
            leader: TabLeader::None,
        }]));
        doc.body = vec![Block::para(p)];
        let layout = engine.layout(&doc);
        let Item::Para(pp) = &layout.pages[0].items[0] else {
            panic!()
        };
        let k = pp
            .layout
            .shaped
            .clusters
            .iter()
            .position(|c| c.end as usize == label.len() + 1 + digits)
            .unwrap();
        let x = pp.layout.xs[k] + pp.layout.advs[k];
        assert!((x - 378.0).abs() < 0.5, "{value}: {x}");
    }
}

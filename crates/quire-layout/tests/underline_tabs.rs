use quire_layout::{Engine, Item, underline_spans};
use quire_model::{Block, CharProps, Document, Paragraph, TabAlign, TabLeader, TabStop, Underline};
use std::sync::Arc;

#[test]
fn underline_reaches_tab_stop_even_at_line_end() {
    let mut engine = Engine::new();
    for (underline, leader) in [(Underline::Single, TabLeader::None), (Underline::Double, TabLeader::Dot), (Underline::Words, TabLeader::None)] {
        let mut doc = Document::default();
        let mut p = Paragraph::new("\t", Arc::new(CharProps { underline: Some(underline), ..Default::default() }));
        p.props.tabs = Some(Arc::from([TabStop { pos: 2880, align: TabAlign::Left, leader }]));
        doc.body = vec![Block::para(p)];
        let layout = engine.layout(&doc);
        let Item::Para(pp) = &layout.pages[0].items[0] else { panic!() };
        let pl = &pp.layout;
        let spans: Vec<_> = pl.frags.iter().flat_map(|f| underline_spans(pl, f, underline)).collect();
        // Word modes 14 and 15: right edge x=216.04 pt from a 72 pt margin.
        if underline == Underline::Words {
            assert!(spans.is_empty());
        } else {
            assert_eq!(spans, [(0.0, 144.0)]);
        }
    }
}

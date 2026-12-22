use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

/// Character-spaced dots elsewhere, before or in another document, don't change a leader's length.
#[test]
fn tab_leader_width_follows_its_own_letter_spacing() {
    let dots = |spacing: Option<i32>, eng: &mut Engine| {
        let mut p = Paragraph::new("A\tB", Arc::new(CharProps { spacing, ..Default::default() }));
        p.props.tabs = Some(vec![TabStop { pos: 9000, align: TabAlign::Right, leader: TabLeader::Dot }].into());
        let mut d = Document::default();
        d.body = vec![Block::Para(Arc::new(p))];
        eng.clear_cache();
        let l = eng.layout(&d);
        let Item::Para(pp) = &l.pages[0].items[0] else { panic!() };
        pp.layout.leaders[0].text.len()
    };
    let alone = dots(None, &mut Engine::new());
    let mut eng = Engine::new();
    assert!(dots(Some(40), &mut eng) < alone);
    assert_eq!(dots(None, &mut eng), alone);
}

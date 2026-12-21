use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

#[test]
fn center_tab_shifts_left_at_right_indent() {
    let mut d = Document::default();
    Arc::make_mut(&mut d.final_section).margin_left = 1584;
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Arial");
    st.default_chars.size = Some(22);
    d.styles_changed();
    let mut p = Paragraph::new(
        &format!("\t{}Sample 105 Example", " ".repeat(105)),
        Arc::default(),
    );
    p.props.indent_right = Some(360);
    p.props.tabs = Some(Arc::from([TabStop {
        pos: 4680,
        align: TabAlign::Center,
        leader: TabLeader::None,
    }]));
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else {
        panic!()
    };
    assert_eq!(pp.layout.lines.len(), 1);
    // Word compatibility modes 12 and 15: Example ends at x=522.20 pt.
    assert!((79.2 + pp.layout.lines[0].right - 522.2).abs() < 0.5);
}

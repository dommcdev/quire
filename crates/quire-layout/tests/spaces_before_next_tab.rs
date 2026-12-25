use quire_layout::{Engine, Item};
use quire_model::{Block, CharProps, Document, Paragraph, TabAlign, TabLeader, TabStop};
use std::sync::Arc;

/// Where the "a" of `text` starts, with a stop of this kind at 144 pt.
fn start(text: &str, align: TabAlign) -> f32 {
    let mut doc = Document::default();
    let mut p = Paragraph::new(text, Arc::new(CharProps { size: Some(40), ..Default::default() }));
    p.props.tabs = Some(Arc::from([(2880, align), (4320, TabAlign::Left)].map(|(pos, align)| TabStop { pos, align, leader: TabLeader::None })));
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let Item::Para(pp) = &layout.pages[0].items[0] else { panic!() };
    pp.layout.xs[1]
}

/// Measured in Word, modes 11, 14 and 15: "ab", "ab " and "ab   " in 20 pt Times start at the same
/// place at right and center stops, and 5 and 15 pt further left at a decimal one.
#[test]
fn spaces_before_a_tab_or_the_end_do_not_count() {
    for end in ["\tzz", ""] {
        for align in [TabAlign::Right, TabAlign::Center] {
            let plain = start(&format!("\tab{end}"), align);
            for spaces in [" ", "   "] {
                assert!((start(&format!("\tab{spaces}{end}"), align) - plain).abs() < 0.01, "{align:?} {spaces:?} {end:?}");
            }
            // A no-break space does.
            assert!(start(&format!("\tab\u{a0}{end}"), align) < plain - 1.0);
        }
        let [none, one, three] = ["", " ", "   "].map(|s| start(&format!("\tab{s}{end}"), TabAlign::Decimal));
        assert!(none - one > 3.0 && (none - three - 3.0 * (none - one)).abs() < 0.05);
    }
}

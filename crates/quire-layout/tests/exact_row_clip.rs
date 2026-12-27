use quire_layout::{Engine, Item, empty_clip};
use quire_model::*;
use std::sync::Arc;

#[test]
fn exact_row_clips_between_top_inset_and_specified_bottom() {
    // Word: a 17 pt exact row with 5 pt above the text and a 1 pt stroke
    // at either edge has 11 pt of text room, regardless of bottom margin.
    for bottom in [0, 50, 180] {
        let mut table = Table::new(1, 1, 4800, Arc::default());
        let line = Some(Border {
            style: BorderStyle::Single,
            size: 8,
            ..Border::NONE
        });
        table.props.borders = Some(Borders {
            top: line,
            bottom: line,
            ..Default::default()
        });
        table.props.cell_margins = Margins {
            top: Some(100),
            bottom: Some(bottom),
            ..Default::default()
        };
        table.rows[0].props.height = Some((340, HeightRule::Exact));
        table.rows[0].cells[0].blocks = ["Hgpy", "Bravo", "Charlie", "Delta"]
            .map(|s| Block::para(Paragraph::new(s, Arc::default())))
            .into();
        let doc = Document {
            body: vec![Block::Table(Arc::new(table))],
            ..Default::default()
        };
        let layout = Engine::new().layout(&doc);
        let [_, y, _, h] = layout.pages[0]
            .items
            .iter()
            .find_map(|it| match it {
                Item::Clip(Some(area)) => Some(*area),
                _ => None,
            })
            .unwrap();
        assert_eq!((y, h), (78.0, 11.0));
    }
}

#[test]
fn one_twip_of_text_room_can_cross_a_printed_dot() {
    // A one-twip clip at 84 pt vanishes in Word's PDF. One twip lower,
    // its bottom rounds to the next dot and the text is present.
    assert!(empty_clip([72.0, 84.0, 240.0, 0.05]));
    assert!(!empty_clip([72.0, 84.05, 240.0, 0.05]));
    assert!(!empty_clip([72.0, 84.0, 240.0, 0.1]));
    // After a 488-twip exact line and a 46-twip inset, Word's rounded
    // line height puts the top just below a half dot. Two twips show.
    let line = (488.0_f32 * 4096.0 / 20.0).round() / 4096.0;
    assert!(!empty_clip([72.0, 84.0 + line + 2.3, 240.0, 0.1]));
}

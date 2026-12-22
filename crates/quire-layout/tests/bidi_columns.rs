use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

#[test]
fn bidi_columns_keep_widths_in_reading_order() {
    let mut d = Document::default();
    d.body = vec![Block::para(Paragraph::new(
        &format!("First{COLUMN_BREAK}Second"),
        Arc::default(),
    ))];
    let mut engine = Engine::new();
    for (bidi, expected) in [(true, [390.07, 72.02]), (false, [72.02, 258.05])] {
        let s = Arc::make_mut(&mut d.final_section);
        s.bidi = Some(bidi);
        s.columns = 2;
        s.column_widths = vec![(3000, 720), (5640, 0)];
        s.column_sep = true;
        let layout = engine.layout(&d);
        let items = &layout.pages[0].items;
        let xs: Vec<_> = items
            .iter()
            .filter_map(|it| match it {
                Item::Para(p) => Some(p.x),
                _ => None,
            })
            .collect();
        assert_eq!(xs.len(), 2);
        for (x, word) in xs.iter().zip(expected) {
            assert!((x - word).abs() < 0.1, "{xs:?}");
        }
        let gap = if bidi { 372.0 } else { 240.0 };
        assert!(items
            .iter()
            .any(|it| matches!(it, Item::Line { x, .. } if (*x - gap).abs() < 0.1)));
    }
}

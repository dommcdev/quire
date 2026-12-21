use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

#[test]
fn table_border_strokes_and_gaps() {
    // Word PDF, 6pt thickThin top borders, measured to the nearest 0.12pt.
    for (name, first, gap, second) in [
        ("thickThinSmallGap", 0.72, 0.72, 6.0),
        ("thickThinMediumGap", 3.0, 3.0, 6.0),
        ("thickThinLargeGap", 0.72, 6.0, 1.44),
    ] {
        let mut d = Document::default();
        let mut t = Table::new(1, 1, 2400, Arc::default());
        let mut top = Border::single(48, Rgb::BLACK);
        top.style = BorderStyle::parse(name);
        assert_eq!(top.style.as_ooxml(), name);
        t.props.borders = Some(Borders {
            top: Some(top),
            ..Default::default()
        });
        d.body = vec![Block::Table(Arc::new(t))];
        let layout = Engine::new().layout(&d);
        let lines: Vec<_> = layout.pages[0]
            .items
            .iter()
            .filter_map(|it| match it {
                Item::Line { y, h, .. } => Some((*y, *h)),
                _ => None,
            })
            .collect();
        assert_eq!(lines.len(), 2);
        assert!((lines[0].1 - first).abs() < 0.12);
        assert!((lines[1].0 - lines[0].0 - lines[0].1 - gap).abs() < 0.12);
        assert!((lines[1].1 - second).abs() < 0.12);
    }
}

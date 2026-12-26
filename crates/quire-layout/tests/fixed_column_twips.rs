use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn fixed_columns_share_rounding_difference_from_the_left() {
    // In Word 'internat' at 11 pt in Arial fits at 734 twips, not at 733.
    // At 2200 twips the first cell fits it; at 2201 only the other two do.
    let mut engine = Engine::new();
    for (width, margin, kind, expected) in [
        (2199, 0, WidthType::Dxa, [7, 7, 7]),
        (2200, 0, WidthType::Dxa, [8, 7, 7]),
        (2201, 0, WidthType::Dxa, [7, 8, 8]),
        (2202, 0, WidthType::Dxa, [8, 8, 8]),
        // With three equal percentages expanded to 1667/5000 each, the
        // same usable width switches to the last cell at the larger total.
        (2200, 0, WidthType::Pct, [8, 7, 7]),
        (2800, 100, WidthType::Pct, [7, 7, 8]),
    ] {
        let mut t = Table::new(1, 3, 2400, Arc::default());
        t.props.borders = None;
        t.props.fixed_layout = true;
        t.props.width = TblWidth {
            w: width,
            kind: WidthType::Dxa,
        };
        t.props.cell_margins = Margins {
            left: Some(margin),
            right: Some(margin),
            ..Default::default()
        };
        let props = Arc::new(CharProps {
            fonts: Fonts::all("Arial"),
            size: Some(22),
            ..Default::default()
        });
        for c in &mut t.rows[0].cells {
            c.props.width = TblWidth { w: 800, kind };
            c.blocks = vec![Block::para(Paragraph::new("international", props.clone()))];
        }
        let mut doc = Document {
            body: vec![Block::Table(Arc::new(t))],
            ..Default::default()
        };
        Arc::make_mut(&mut doc.settings).compat_mode = 15;
        let layout = engine.layout(&doc);
        let ends: Vec<_> = layout.pages[0]
            .items
            .iter()
            .filter_map(|item| {
                let Item::Para(p) = item else { return None };
                Some(p.layout.lines[0].bytes.end)
            })
            .collect();
        assert_eq!(ends, expected, "{width} twips");
    }
}

use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn separated_strokes_leave_room_for_the_word_and_the_unwrapped_line() {
    let mut engine = Engine::new();
    let font = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(22),
        ..Default::default()
    });
    // Word PDF origins of Alpha and Bravo, in points, with one-point borders.
    for (first, spacing, pad, alpha, bravo) in [
        (600, 40, 0, 77.54, 111.62),
        (0, 40, 0, 77.54, 136.10),
        (0, 0, 0, 73.58, 103.70),
        (0, 0, 108, 78.38, 119.42),
        (0, 1, 0, 73.58, 103.82),
    ] {
        let mut t = Table::new(1, 3, 6000, Arc::default());
        t.props.fixed_layout = false;
        t.props.width = TblWidth {
            kind: WidthType::Auto,
            w: 0,
        };
        t.props.cell_margins.left = Some(pad);
        t.props.cell_margins.right = Some(pad);
        t.props.cell_spacing = Some(spacing);
        let stroke = Some(Border::single(8, Rgb(0)));
        t.props.borders = Some(Borders {
            left: stroke,
            right: stroke,
            inside_v: stroke,
            ..Default::default()
        });
        for (cell, text) in t.rows[0].cells.iter_mut().zip([
            if spacing == 40 { "Alpha beta" } else { "Alpha" },
            "Bravo",
            "Charlie",
        ]) {
            cell.props.width = TblWidth {
                kind: WidthType::Auto,
                w: 0,
            };
            cell.blocks = vec![Block::para(Paragraph::new(text, font.clone()))];
        }
        if first > 0 {
            t.rows[0].cells[0].props.width = TblWidth {
                kind: WidthType::Dxa,
                w: first,
            };
        }
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = 15;
        doc.body = vec![Block::Table(Arc::new(t))];
        let layout = engine.layout(&doc);
        let mut origins = layout.pages[0].items.iter().filter_map(|item| match item {
            Item::Para(p) => Some(p.x),
            _ => None,
        });
        for expected in [alpha, bravo] {
            let x = origins.next().unwrap();
            assert!(
                (x - expected).abs() < 0.15,
                "spacing={spacing}, pad={pad}: {x} vs {expected}"
            );
        }
    }
}

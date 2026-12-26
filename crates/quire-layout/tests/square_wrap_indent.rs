use quire_layout::{Band, Engine, Item, para::break_lines};
use quire_model::*;
use std::sync::Arc;

#[test]
fn square_wrap_checks_column_gap_then_indented_word_fit() {
    let style = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(22),
        ..Default::default()
    });
    let p = Paragraph::new("Hi longer words here.", style);
    let doc = Document {
        body: vec![Block::para(p)],
        ..Default::default()
    };
    let layout = Engine::new().layout(&doc);
    let Item::Para(pp) = &layout.pages[0].items[0] else {
        panic!()
    };
    let pl = &pp.layout;
    // Word mode 15: Arial 11 pt “Hi” drops 40 pt at 207 twips and fits at 208,
    // provided the column has at least 360 twips free on the chosen side.
    for (raw, room, drop) in [
        (4500, 207, true),
        (4500, 208, false),
        (359, 240, true),
        (360, 240, false),
    ] {
        for left in [true, false] {
            let mut geom = pl.geom.clone();
            geom.legacy = false;
            let indent = units::twips_to_pt(raw - room);
            let gap = units::twips_to_pt(raw);
            let mut band = Band {
                top: 0.0,
                bottom: 40.0,
                left: 0.0,
                right: 468.0,
                largest_only: false,
                poly: false,
            };
            if left {
                geom.left = indent;
                band.left = gap;
            } else {
                geom.right = indent;
                band.right -= gap;
            }
            let wrapped = break_lines(pl.shaped.clone(), geom, 468.0, None, &[band]);
            assert_eq!(
                wrapped.lines[0].gap,
                if drop { 40.0 } else { 0.0 },
                "{raw} {room} {left}"
            );
        }
    }
}

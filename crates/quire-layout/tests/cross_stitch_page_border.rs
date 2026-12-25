use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn cross_stitch_uses_border_ink_and_printer_dot_pitch() {
    // Word on Letter, 24 pt inset. The 5 pt count agrees in modes 11, 14 and 15.
    let mut engine = Engine::new();
    for (size, count, color, ink) in [
        (5, 502, Color::Rgb(Rgb(0x00B050)), 0x00B050FF),
        (12, 210, Color::Auto, 0x000000FF),
        (20, 122, Color::Rgb(Rgb(0xFF0000)), 0xFF0000FF),
    ] {
        let mut doc = Document::default();
        let section = Arc::make_mut(&mut doc.final_section);
        (section.page_w, section.page_h) = (12240, 15840);
        let side = Some(Border {
            style: BorderStyle::parse("crossStitch"),
            size,
            space: 24,
            color,
        });
        section.page_borders = Some(PageBorders {
            borders: Borders {
                top: side,
                left: side,
                bottom: side,
                right: side,
                ..Default::default()
            },
            offset_from: PageBorderOffset::Page,
            ..Default::default()
        });
        let layout = engine.layout(&doc);
        let tiles: Vec<_> = layout.pages[0]
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Shape { drawing, .. } => Some(drawing),
                _ => None,
            })
            .collect();
        assert_eq!(tiles.len(), count);
        let stitch = &tiles[0].parts[1];
        assert_eq!((stitch.line, stitch.line_w), (Some(ink), 0.14));
    }
}

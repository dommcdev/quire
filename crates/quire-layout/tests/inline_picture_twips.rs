use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn inline_picture_height_uses_whole_twips() {
    let mut engine = Engine::new();
    let font = Arc::new(CharProps {
        fonts: Fonts::all("Calibri"),
        size: Some(28),
        ..Default::default()
    });
    for mode in [11, 14, 15] {
        // Word: leave 100 pt for the picture and 17.1 pt for one line of 14 pt Calibri.
        for (extra, pages) in [(0, 1), (634, 1), (635, 2)] {
            let mut doc = Document::default();
            Arc::make_mut(&mut doc.settings).compat_mode = mode;
            let para = |text, line| {
                let mut p = Paragraph::new(text, font.clone());
                p.mark = font.clone();
                p.props.line = Some(line);
                p.props.space_after = Some(0);
                p
            };
            let first = para("A", LineSpacing::Exact(12960 - 2000 - 342));
            let mut pic = para("", LineSpacing::Multiple(1.0));
            let image = Image {
                media: "test.png".into(),
                cx: 127000,
                cy: 1270000 + extra,
                alt: None,
                crop: [0.0; 4],
                adjust: Default::default(),
                anchor: None,
                source_xml: None,
            };
            pic.insert_object(0, Inline::Image(image), &font);
            let last = para("X", LineSpacing::Multiple(1.0));
            doc.body = vec![Block::para(first), Block::para(pic), Block::para(last)];
            assert_eq!(
                engine.layout(&doc).pages.len(),
                pages,
                "mode {mode}, extra {extra}"
            );
        }
    }
}

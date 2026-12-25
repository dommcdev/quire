use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn a_mark_on_lam_alef_takes_no_extra_room_when_drawn() {
    let mut eng = Engine::new();
    if !["Arial", "Noto Sans Arabic"]
        .iter()
        .any(|f| eng.shaper.fonts.is_installed(f))
    {
        return;
    }
    // Word at 14pt: the words on either side stay put when the mark is added.
    for (font, width) in [("Simplified Arabic", 11.82), ("Traditional Arabic", 9.90)] {
        let props = Arc::new(CharProps {
            fonts: Fonts::all(font),
            size: Some(28),
            cs_size: Some(28),
            rtl: Some(true),
            ..Default::default()
        });
        for text in ["بلا", "بلاً"] {
            let mut para = Paragraph::new(text, props.clone());
            para.props.bidi = Some(true);
            let out = eng.layout(&Document {
                body: vec![Block::para(para)],
                ..Default::default()
            });
            let Item::Para(p) = &out.pages[0].items[0] else {
                panic!()
            };
            let shaped = &p.layout.shaped;
            let style = &shaped.styles[shaped.clusters[0].style as usize];
            let drawn: f32 = eng
                .shaper
                .glyph_runs(text, style)
                .iter()
                .flat_map(|r| &r.glyphs)
                .map(|g| g.3)
                .sum();
            assert!((drawn - width).abs() < 0.1, "{font} {text}: {drawn}");
        }
    }
}

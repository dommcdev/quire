use quire_layout::Engine;
use quire_model::*;

#[test]
fn greek_and_cyrillic_advances_match_words_faces() {
    let mut engine = Engine::new();
    let doc = Document::default();
    // Word mode 15: distance to an Arial marker after twelve 20 pt letters.
    // Meddon's Ω and π overlap the marker on the same baseline.
    for (font, face, letter, word) in [
        ("Meddon", 0, "Ω", 0.0),
        ("Meddon", 3, "π", 0.0),
        ("Meddon", 0, "μ", 205.586),
        ("Nunito ExtraLight", 0, "А", 171.986),
        ("Nunito Sans ExtraLight", 2, "Ж", 222.866),
        ("IBM Plex Serif", 0, "є", 126.506),
        ("IBM Plex Serif", 1, "Є", 163.346),
        ("IBM Plex Serif", 2, "Α", 141.266),
        ("IBM Plex Serif", 2, "π", 135.026),
        ("IBM Plex Serif", 3, "Є", 149.786),
    ] {
        let props = CharProps {
            fonts: Fonts::all(font),
            size: Some(40),
            kern: Some(0),
            bold: Some(face & 1 != 0),
            italic: Some(face & 2 != 0),
            ..Default::default()
        };
        let (style, _) = engine.shaper.draw_style(&doc, None, &props);
        let text = letter.repeat(12);
        let width = engine.shaper.measure(&text, &style);
        assert!((width - word).abs() < 0.2, "{font} {letter}: {width}");
        let drawn: f32 = engine
            .shaper
            .glyph_runs(&text, &style)
            .iter()
            .flat_map(|run| &run.glyphs)
            .map(|g| g.3)
            .sum();
        assert!((drawn * style.scale_x - width).abs() < 0.01);
    }
}

use quire_layout::Engine;
use quire_model::*;

#[test]
fn cyrillic_uses_the_native_face_even_when_greek_needs_cambria() {
    // Advance to the following Arial marker after twelve 20 pt letters in Word.
    let mut engine = Engine::new();
    let doc = Document::default();
    for (font, face, width) in [
        ("IBM Plex Serif", 0, 236.066),
        ("IBM Plex Serif", 1, 259.246),
        ("IBM Plex Serif", 2, 221.666),
        ("IBM Plex Serif", 3, 241.946),
        ("Gabriela", 0, 243.866),
        ("Lobster", 1, 186.866),
        ("Lora", 2, 225.506),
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
        let text = "Ж".repeat(12);
        let actual = engine.shaper.measure(&text, &style);
        assert!((actual - width).abs() < 0.15, "{font} {face}: {actual}");
        let printed: f32 = engine
            .shaper
            .glyph_runs(&text, &style)
            .iter()
            .flat_map(|run| &run.glyphs)
            .map(|g| g.3)
            .sum();
        assert!((actual - printed * style.scale_x).abs() < 0.01);
    }
}

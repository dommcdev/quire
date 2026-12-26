use quire_layout::Engine;
use quire_model::*;

#[test]
fn greek_letters_present_in_a_face_keep_its_advance() {
    // Distance to an Arial marker after twelve 20 pt letters in Word.
    // These faces use Cambria for most of the rest of the alphabet.
    let mut engine = Engine::new();
    let doc = Document::default();
    for (name, face, letter, width) in [
        ("Josefin Sans Bold", 0, "Δ", 176.306),
        ("Mitr SemiBold", 2, "Ω", 177.746),
        ("Niagara Engraved", 3, "μ", 92.156),
        ("Aleo", 0, "π", 157.586),
        ("Aleo", 1, "π", 152.906),
        ("Aleo", 2, "π", 159.026),
        ("Aleo", 3, "π", 166.226),
    ] {
        let props = CharProps {
            fonts: Fonts::all(name),
            size: Some(40),
            kern: Some(0),
            bold: Some(face & 1 != 0),
            italic: Some(face & 2 != 0),
            ..Default::default()
        };
        let (style, _) = engine.shaper.draw_style(&doc, None, &props);
        let text = letter.repeat(12);
        let measured = engine.shaper.measure(&text, &style);
        assert!((measured - width).abs() < 0.15, "{name} {face}: {measured}");
        let drawn: f32 = engine
            .shaper
            .glyph_runs(&text, &style)
            .iter()
            .flat_map(|run| &run.glyphs)
            .map(|g| g.3)
            .sum();
        assert!((measured - drawn * style.scale_x).abs() < 0.01);
    }
}

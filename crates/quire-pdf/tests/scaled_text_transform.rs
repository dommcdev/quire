use quire_layout::Engine;
use quire_model::*;

#[test]
fn printed_character_width_uses_whole_printer_dots() {
    let mut engine = Engine::new();
    let doc = Document::default();
    // Tf and Tm operands in Word's exported PDF.
    for (half_points, width, em, scale) in [
        (22, 75, 11.04, 0.73171),
        (22, 90, 11.04, 0.87805),
        (22, 150, 11.04, 1.4878),
        (27, 75, 13.56, 0.74),
        (27, 125, 13.56, 1.24),
        // No explicit scaling, or narrower than one printer dot.
        (22, 100, 11.0, 1.0),
        (22, 1, 11.0, 0.01),
    ] {
        let props = CharProps {
            fonts: Fonts::all("Arial"),
            size: Some(half_points),
            scale: Some(width),
            ..Default::default()
        };
        let (style, _) = engine.shaper.draw_style(&doc, None, &props);
        let (printed, sx) = quire_pdf::printed_transform(&style, style.size);
        assert!((printed - em).abs() < 0.001);
        assert!((sx - scale).abs() < 0.00005);
    }
}

use quire_layout::Engine;
use quire_model::{CharProps, Document, Fonts};

#[test]
fn expanded_arial_tracks_the_printed_em_only_in_pdf() {
    let mut engine = Engine::new();
    let doc = Document::default();
    let text = "little green leaves move gently in the morning";
    let props = CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(27),
        scale: Some(150),
        spacing: Some(12),
        ..Default::default()
    };
    let (mut style, _) = engine.shaper.draw_style(&doc, None, &props);
    let (print, step) = quire_pdf::expanded_text(&style, text).unwrap();
    let runs = engine.shaper.glyph_runs(text, &print);
    let last = runs.last().unwrap().glyphs.last().unwrap();
    // Mode 15 Word PDF: 13.56 pt at 150%, from the initial l to the final g.
    assert!((step - 0.02034).abs() < 0.00001);
    assert!((last.1 * style.scale_x - (493.3064 - 72.024)).abs() < 0.25);
    for twips in [-7, 0, 1, 2] {
        style.letter_spacing = twips as f32 / 20.0 / style.scale_x;
        assert!(quire_pdf::expanded_text(&style, text).is_none());
    }
}

use quire_layout::Engine;
use quire_model::{CharProps, Document, Fonts, VertAlign};

#[test]
fn script_size_and_baseline_follow_the_requested_font() {
    let mut engine = Engine::new();
    let doc = Document::default();
    // Word PDF sizes and baseline differences against an adjacent normal run.
    for (font, points, align, size, shift) in [
        ("Arial", 11, VertAlign::Sub, 6.96, -0.96),
        ("Arial", 11, VertAlign::Super, 6.96, 3.96),
        ("Times New Roman", 15, VertAlign::Super, 9.48, 5.52),
        ("Cambria", 24, VertAlign::Super, 15.48, 6.0),
        ("Calibri", 24, VertAlign::Super, 15.48, 8.04),
        ("Aptos", 20, VertAlign::Sub, 12.0, -1.56),
    ] {
        let props = CharProps {
            fonts: Fonts::all(font),
            size: Some(points * 2),
            vert_align: Some(align),
            ..Default::default()
        };
        let (style, _) = engine.shaper.draw_style(&doc, None, &props);
        assert!((style.size - size).abs() < 0.07, "{font}: {}", style.size);
        assert!((style.shift - shift).abs() < 0.3, "{font}: {}", style.shift);
    }
}

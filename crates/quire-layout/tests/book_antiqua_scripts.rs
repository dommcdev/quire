use quire_layout::Engine;
use quire_model::{CharProps, Document, Fonts, VertAlign};

#[test]
fn book_antiqua_script_metrics_depend_on_the_face() {
    let mut engine = Engine::new();
    let doc = Document::default();
    // Word mode 15 PDF, measured against adjacent baseline text. At 36 pt
    // only bold italic clears the quarter-em threshold for superscripts.
    for (points, bold, italic, align, size, shift) in [
        (14, true, true, VertAlign::Super, 9.0, 3.48),
        (14, true, false, VertAlign::Sub, 9.0, -0.96),
        (14, false, true, VertAlign::Sub, 9.0, -1.56),
        (36, false, false, VertAlign::Super, 21.48, 14.04),
        (36, true, true, VertAlign::Super, 23.52, 9.0),
    ] {
        let props = CharProps {
            fonts: Fonts::all("Book Antiqua"),
            size: Some(points * 2),
            bold: Some(bold),
            italic: Some(italic),
            vert_align: Some(align),
            ..Default::default()
        };
        let (style, _) = engine.shaper.draw_style(&doc, None, &props);
        assert!((style.size - size).abs() < 0.07, "{}", style.size);
        assert!((style.shift - shift).abs() < 0.1, "{}", style.shift);
    }
}

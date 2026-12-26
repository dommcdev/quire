use quire_layout::Engine;
use quire_model::{CharProps, Document, Fonts, VertAlign};

#[test]
fn script_offsets_fit_the_hinted_line_in_half_points() {
    let mut engine = Engine::new();
    let doc = Document::default();
    // Word PDF: A, superscript U, B, subscript D, C. The differences from
    // the normal baseline needn't increase with size (Arial 9.5 -> 10pt).
    for (font, half_points, size, rise, drop) in [
        ("Arial", 19, 6.0, 3.5, 0.5),
        ("Arial", 20, 6.5, 3.0, 0.5),
        ("Arial", 23, 7.5, 3.5, 1.0),
        ("Times New Roman", 28, 9.0, 5.0, 1.5),
        ("Calibri", 25, 8.0, 4.5, 1.5),
        ("Courier New", 22, 7.0, 3.5, 1.0),
        ("Garamond", 24, 7.0, 4.5, 1.0),
        ("Garamond", 25, 8.0, 3.0, 1.0),
    ] {
        for (align, shift) in [(VertAlign::Super, rise), (VertAlign::Sub, -drop)] {
            let props = CharProps {
                fonts: Fonts::all(font),
                size: Some(half_points),
                vert_align: Some(align),
                ..Default::default()
            };
            let (style, _) = engine.shaper.draw_style(&doc, None, &props);
            assert_eq!(
                (style.size, style.shift),
                (size, shift),
                "{font} {half_points}"
            );
        }
    }
}

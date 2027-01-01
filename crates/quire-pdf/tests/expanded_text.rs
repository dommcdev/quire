use quire_layout::Engine;
use quire_layout::print::Advances;
use quire_model::{CharProps, Document, Fonts};

/// From the initial l to the final g in Word's PDF: 13.56 pt Arial at 150%, 0.6 pt apart.
#[test]
fn wider_and_expanded_letters_are_printed_where_word_has_them() {
    let mut engine = Engine::new();
    let text = "little green leaves move gently in the morning";
    let props = CharProps { fonts: Fonts::all("Arial"), size: Some(27), scale: Some(150), spacing: Some(12), ..Default::default() };
    let (style, _) = engine.shaper.draw_style(&Document::default(), None, &props);
    let runs = engine.shaper.glyph_runs(text, &style);
    let advances = style.alone(text, &runs, Advances::Own).unwrap();
    let dots: i32 = advances[..advances.len() - 1].iter().sum();
    // (A reader of the PDF finds each letter a thousandth of its size nearer: `TJ` cuts it off.)
    let read = f64::from(dots) * 0.12 - 45.0 * 0.02034;
    assert!((read - (493.3064 - 72.024)).abs() < 0.06);
}

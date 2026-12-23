//! Where the ink of symbol fonts' glyphs goes, measured in Word.
use quire_model::symbols::{symbol_ink, symbol_to_unicode};

#[test]
fn ink_by_code_and_by_character() {
    let near = |ink: Option<[f32; 4]>, word: [f32; 4]| ink.unwrap().iter().zip(word).all(|(a, b)| (a - b).abs() < 0.01);
    for c in ['\u{F0E7}', '\u{E7}', '🡸'] {
        assert!(near(symbol_ink("Wingdings", c), [0.086, 0.983, 0.722, 0.0]));
    }
    assert!(near(symbol_ink("symbol", '\u{F0B7}'), [0.05, 0.407, 0.46, 0.103]));
    assert_eq!(symbol_ink("Symbol", ' '), None);
    assert_eq!(symbol_ink("Arial", 'a'), None);
}

#[test]
fn the_two_phis() {
    // The straight one is on f, the curly one on j.
    assert_eq!(symbol_to_unicode("Symbol", 'f'), Some('ϕ'));
    assert_eq!(symbol_to_unicode("Symbol", 'j'), Some('φ'));
}

//! Fonts this computer may have but Word doesn't (Noto Sans Symbols, FreeSans, ...) give way to what
//! Word sets their text in. Measured in Word, in modes 11, 14 and 15, also for bullets and in tables.
use parley::fontique::{Blob, FontInfoOverride};
use quire_layout::{Engine, fonts::BUNDLED};
use quire_model::*;
use std::sync::Arc;

/// The family text in `font` is set in on a computer that has it, where the font table lists it.
fn family(font: &str, roman: bool, alt: Option<&str>, embedded: bool) -> &'static str {
    let mut eng = Engine::new();
    let own = FontInfoOverride { family_name: Some(font), ..Default::default() };
    eng.shaper.fonts.fcx.collection.register_fonts(Blob::new(Arc::new(BUNDLED[0])), Some(own));
    let mut d = Document { listed_fonts: Arc::new(vec![ListedFont { name: font.into(), roman, charset: 0 }]), ..Default::default() };
    d.font_alts = Arc::new(alt.map(|a| (font.into(), a.into())).into_iter().collect());
    if embedded {
        d.embedded_fonts = Arc::new(vec![EmbeddedFont { family: font.into(), data: Arc::from(BUNDLED[0]) }]);
    }
    let props = CharProps { fonts: Fonts::all(font), ..Default::default() };
    eng.shaper.draw_style(&d, None, &props).0.family
}

fn plain(font: &str) -> &'static str {
    Engine::new().shaper.fonts.resolve(font)
}

#[test]
fn they_give_way_to_the_alternative_or_stand_in() {
    for font in ["Noto Sans Symbols", "Noto Color Emoji", "FreeSans", "Nimbus Roman", "Adwaita Sans"] {
        assert_eq!(family(font, false, Some("Times New Roman"), false), plain("Times New Roman"), "{font}");
        assert_eq!(family(font, false, None, false), plain("Calibri"), "{font}");
        assert_eq!(family(font, true, Some("Zzq Missing"), false), plain("Cambria"), "{font}");
    }
}

#[test]
fn fonts_word_has_or_the_document_brings_stay() {
    for font in ["Noto Sans", "Noto Serif", "Noto Sans Math", "Noto Traditional Nushu"] {
        assert_eq!(family(font, false, Some("Times New Roman"), false), font);
    }
    assert_eq!(family("Noto Sans Symbols", false, Some("Times New Roman"), true), "Noto Sans Symbols");
}

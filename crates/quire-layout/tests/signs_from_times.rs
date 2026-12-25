//! Signs a document's embedded font lacks are Times New Roman's in Word, and so is their line height.
use quire_layout::{BUNDLED, Engine, Item};
use quire_model::numbering::{AbstractNum, Level, Num, NumFormat};
use quire_model::*;
use std::sync::Arc;

fn engine_and_font() -> (Engine, EmbeddedFont) {
    // Caladea, which has none of the signs.
    let caladea = BUNDLED.iter().find(|b| b.windows(7).any(|w| w == b"Caladea")).unwrap();
    (Engine::new(), EmbeddedFont { family: "Quire Signs".into(), data: Arc::from(&caladea[..]) })
}

/// Measured in Word (modes 11, 14 and 15) with Noto Sans Symbols, Poppins and Roboto embedded, at 12 pt.
#[test]
fn signs_an_embedded_font_lacks_are_times_new_romans() {
    let (mut eng, font) = engine_and_font();
    let mut width = |text: &str, name: &str| {
        let run = CharProps { fonts: Fonts::all(name), size: Some(24), ..Default::default() };
        let d = Document { body: vec![Block::para(Paragraph::new(text, Arc::new(run)))], embedded_fonts: Arc::new(vec![font.clone()]), ..Default::default() };
        eng.layout(&d).pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].right) } else { None }).unwrap()
    };
    for (text, word) in [("●●", 14.45), ("▪▪", 8.45), ("■■", 14.45), ("□□", 14.45), ("○○", 14.45)] {
        let got = width(text, "Quire Signs");
        assert!((got - word).abs() < 0.2, "{text}: {got}, Word {word}");
    }
    // Calibri takes its box from Arial, where it is as wide.
    let got = width("■■", "Calibri");
    assert!((got - 14.45).abs() < 0.2, "Calibri: {got}");
}

/// Such a bullet is as high as Times New Roman's text, so it doesn't push down its line as its font would.
#[test]
fn a_bullet_its_font_lacks_has_times_new_romans_height() {
    let (mut eng, font) = engine_and_font();
    let mut label = |name: &str| {
        let mut level = Level::new(0, NumFormat::Bullet, "●", 720, 360);
        level.chars.fonts = Fonts::all(name);
        let mut d = Document { embedded_fonts: Arc::new(vec![font.clone()]), ..Default::default() };
        let numbering = Arc::make_mut(&mut d.numbering);
        numbering.abstracts.push(AbstractNum { id: 0, levels: vec![level], multi_level_type: None, style_link: None, num_style_link: None, source_xml: None });
        numbering.nums.push(Num { id: 1, abstract_id: 0, overrides: Vec::new() });
        let mut p = Paragraph::new("Text", Arc::default());
        p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
        p.mark = Arc::new(CharProps { size: Some(24), ..Default::default() });
        d.body = vec![Block::para(p)];
        let l = eng.layout(&d);
        let Item::Para(p) = &l.pages[0].items[0] else { panic!("expected a paragraph") };
        let label = &p.layout.label.as_ref().unwrap().0;
        (label.width, label.ascent)
    };
    let (times, embedded) = (label("Times New Roman"), label("Quire Signs"));
    assert_eq!(times, embedded);
    assert!((embedded.0 - 7.25).abs() < 0.1, "{}", embedded.0);
}

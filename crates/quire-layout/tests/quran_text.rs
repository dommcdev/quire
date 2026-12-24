//! Text of the Quran, measured in Word: Arabic fonts keep the height of their own lines when Arial
//! stands in for them, and the marks an older Arial lacks take no room and no other font's line.
use std::sync::Arc;

use quire_layout::{Engine, Item, ParaLayout};
use quire_model::*;

fn layout(text: &str, font: &str) -> Arc<ParaLayout> {
    let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all(font), size: Some(28), cs_size: Some(28), rtl: Some(true), ..Default::default() }));
    p.props.bidi = Some(true);
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let out = Engine::new().layout(&doc);
    out.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap()
}

#[test]
fn arabic_fonts_keep_their_line_heights() {
    // Of 14pt text, in the default lines set to 1.15.
    for (font, height) in [("Traditional Arabic", 20.9), ("Simplified Arabic", 23.2), ("Sakkal Majalla", 19.6)] {
        let (l, height) = (layout("الأعراف", font), height * 1.15);
        assert!((l.lines[0].height - height).abs() < 0.2, "{font}: {}", l.lines[0].height);
    }
}

#[test]
fn quran_marks_take_no_room() {
    for font in ["Arial", "Times New Roman"] {
        let (marked, plain) = (layout("ٱلۡمُحۡسِنِينَ", font), layout("المُحسِنِينَ", font));
        let width = |l: &ParaLayout| l.advs.iter().sum::<f32>();
        assert!((width(&marked) - width(&plain)).abs() < 0.1, "{font}: {} {}", width(&marked), width(&plain));
        assert_eq!(marked.lines[0].height, plain.lines[0].height, "{font}");
    }
}

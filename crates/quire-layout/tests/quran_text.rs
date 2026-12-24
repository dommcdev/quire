//! Text of the Quran, measured in Word: Arabic fonts keep the height of their own lines when Arial
//! stands in for them, and the marks an older Arial lacks take no room and no other font's line.
use std::sync::Arc;

use quire_layout::{Engine, FontSystem, Item, ParaLayout};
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
    let mut fonts = FontSystem::new();
    if !["Arial", "Noto Sans Arabic"].iter().any(|f| fonts.is_installed(f)) {
        eprintln!("skipped: no font for Arabic is installed");
        return;
    }
    for font in ["Arial", "Times New Roman"] {
        let (marked, plain) = (layout("ٱلۡمُحۡسِنِينَ", font), layout("المُحسِنِينَ", font));
        let width = |l: &ParaLayout| l.advs.iter().sum::<f32>();
        assert!((width(&marked) - width(&plain)).abs() < 0.1, "{font}: {} {}", width(&marked), width(&plain));
        assert_eq!(marked.lines[0].height, plain.lines[0].height, "{font}");
    }
}

#[test]
fn arabic_letters_have_their_fonts_widths_as_they_join() {
    // Widths at 20pt in Word, over 20: words of one letter on its own, then joined ones and lam-alef.
    let width = |t: &str, f: &str| layout(t, f).advs.iter().sum::<f32>() / 14.0;
    for (text, em) in [("ء", 0.2995), ("آ", 0.2345), ("ـأـ", 0.2195 + 0.108)] {
        assert!((width(text, "Traditional Arabic") - em).abs() < 0.003, "{text}: {}", width(text, "Traditional Arabic"));
    }
    // (At 12pt in Word: في is 3.22 + 7.06 wide and الأ 2.48 + 6.53.)
    for (text, pt) in [("في", 10.28), ("الأ", 9.01), ("فِي", 10.28)] {
        assert!((width(text, "Arabic Transparent") * 12.0 - pt).abs() < 0.04, "{text}: {}", width(text, "Arabic Transparent") * 12.0);
    }
    // A non-breaking hyphen next to it is no trouble.
    layout("في\u{2011}في", "Simplified Arabic");
}

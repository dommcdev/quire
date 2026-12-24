//! MS PMincho, MS PGothic and MS UI Gothic, whose kana, punctuation and full-width letters each have a
//! width of their own (measured in Word).
use std::sync::Arc;

use quire_layout::{Engine, Item, ParaLayout};
use quire_model::*;

/// How wide the letters of `text` are, in thousandths of an em.
fn widths(text: &str, font: &str) -> Vec<i32> {
    let p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all(font), size: Some(200), ..Default::default() }));
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let out = Engine::new().layout(&doc);
    let l: Arc<ParaLayout> = out.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap();
    l.advs.iter().map(|a| (a * 10.0).round() as i32).collect()
}

fn close(font: &str, text: &str, want: &[i32]) {
    let got = widths(text, font);
    assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() <= 1), "{font}: {got:?}");
}

#[test]
fn letters_have_their_own_widths() {
    for font in ["MS PMincho", "ＭＳ Ｐ明朝"] {
        close(font, "あ漢（、１", &[883, 1000, 500, 664, 621]);
    }
    for font in ["MS PGothic", "ＭＳ Ｐゴシック"] {
        close(font, "あ漢（、１", &[941, 1000, 500, 664, 684]);
    }
    close("MS UI Gothic", "あ漢（、１", &[816, 1000, 500, 664, 684]);
    close("MS Mincho", "あ漢（", &[1000; 3]);
    // Their spaces, Western and East Asian.
    close("MS PMincho", "A A", &[664, 305, 664]);
    close("MS PGothic", "漢　漢", &[1000, 664, 1000]);
}

#[test]
fn symbols_are_an_em_wide() {
    for font in ["MS PMincho", "MS PGothic", "MS Mincho"] {
        close(font, "○①●", &[1000; 3]);
    }
    close("Century", "●", &[604]);
}

//! Word's own hyphenation of English words where it isn't that of the TeX patterns. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// `word` as hyphenated in narrow columns, each place tried on its own.
fn hyphenated(word: &str) -> String {
    let mut points = vec![];
    let lay = |text: &str, width: Option<f32>| {
        let mut d = Document { body: vec![Block::para(Paragraph::new(text, Arc::default()))], ..Default::default() };
        let settings = Arc::make_mut(&mut d.settings);
        settings.auto_hyphenation = true;
        settings.hyphenation_zone = Some(1);
        if let Some(w) = width {
            let s = Arc::make_mut(&mut d.final_section);
            s.margin_right = s.page_w - s.margin_left - (w * 20.0).ceil() as i32;
        }
        let l = Engine::new().layout(&d);
        l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap()
    };
    for k in 2..word.len() {
        // Room for "a ", `k` letters and the hyphen.
        let room = lay(&format!("a {}-", &word[..k]), None).right;
        let line = lay(&format!("a {word}"), Some(room + 0.3));
        if line.hyphen {
            points.push(line.bytes.end as usize - 2);
        }
    }
    let mut out = String::new();
    for (i, c) in word.char_indices() {
        if points.contains(&i) {
            out.push('-');
        }
        out.push(c);
    }
    out
}

#[test]
fn english_words_break_where_word_breaks_them() {
    for word in ["ec-static", "pro-tag-o-nists", "rea-son-a-ble", "ser-vice", "serv-ers", "in-for-mation", "stand-ard", "ra-ther", "namespace", "cen-tu-ries", "dif-fer-ent"] {
        assert_eq!(hyphenated(&word.replace('-', "")), word);
    }
}

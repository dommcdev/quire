//! Line and paragraph separators in text are letters that don't end the line: blank ones, half as wide
//! as MS Gothic is high, or in some fonts their own sign or box; and Noto Sans has the widths of Word's version (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn layout(text: &str, font: &str) -> Arc<ParaLayout> {
    let props = Arc::new(CharProps { fonts: Fonts::all(font), size: Some(24), ..Default::default() });
    let mut p = Paragraph::new(text, props);
    p.props.indent_right = Some(6000);
    p.props.line = Some(LineSpacing::Multiple(1.0));
    let d = Document { body: vec![Block::para(p)], ..Default::default() };
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap()
}

/// How far the last letter of `text` is from the first.
fn reach(text: &str, font: &str) -> f32 {
    let l = layout(text, font);
    assert_eq!(l.lines.len(), 1);
    l.xs[l.shaped.clusters.len() - 1] - l.xs[0]
}

#[test]
fn separators_are_blank_letters() {
    for c in ['\u{2028}', '\u{2029}'] {
        for (font, wide) in [("Arial", 12.0), ("Calibri", 12.0), ("Times New Roman", 24.0), ("Cambria", 15.8), ("Georgia", 24.0), ("Segoe UI", 0.0)] {
            let more = reach(&format!("a{c}{c}b"), font) - reach("ab", font);
            assert!((more - wide).abs() < 0.05, "{font}: {more}");
        }
        // The word goes on past them, and the line has the height of their font.
        let words = layout(&format!("aaaaaaaa bbbbbb{c}bbbbbb{c}bbbbbb"), "Arial");
        assert_eq!(words.lines.len(), 2);
        assert_eq!(words.shaped.clusters[words.lines[1].clusters.start as usize].start, 9);
        assert!((words.lines[1].height - words.lines[0].height - 1.5).abs() < 0.3, "{} {}", words.lines[0].height, words.lines[1].height);
    }
}

#[test]
fn a_fonts_own_box_makes_no_line_higher() {
    for font in ["Cambria", "Times New Roman"] {
        assert_eq!(layout("ab\u{2028}", font).lines[0].height, layout("ab", font).lines[0].height, "{font}");
    }
}

#[test]
fn noto_sans_is_words() {
    let digits = reach("00000", "Noto Sans");
    assert!((digits - 4.0 * 12.0 * 1128.0 / 2048.0).abs() < 0.05, "{digits}");
    let quotes = reach("“““", "Noto Sans");
    assert!((quotes - 2.0 * 12.0 * 1023.0 / 2048.0).abs() < 0.05, "{quotes}");
}

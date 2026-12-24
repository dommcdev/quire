//! Arial Narrow's own letter widths and line height where Arial, or a font like it, stands in for
//! it, and justified lines of documents without a compatibility mode. Measured in Word.
use quire_layout::{Engine, Item, LineBox};
use quire_model::*;
use std::sync::Arc;

fn lines(font: &str, text: &str, f: impl Fn(&mut Document, &mut Paragraph)) -> Vec<LineBox> {
    let run = CharProps { fonts: Fonts::all(font), size: Some(40), ..Default::default() };
    let mut p = Paragraph::new(text, Arc::new(run));
    p.props.line = Some(LineSpacing::Multiple(1.0));
    let mut d = Document::default();
    f(&mut d, &mut p);
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines.clone()) } else { None }).unwrap()
}

fn width(font: &str, text: &str) -> f32 {
    let l = &lines(font, text, |_, _| {})[0];
    l.right - l.left
}

#[test]
fn arial_narrow_has_its_own_widths() {
    // (Without a font like Arial to stand in, all letters are as much narrower.)
    if (width("Arial", "nnnn") - 4.0 * 20.0 * 1139.0 / 2048.0).abs() > 0.1 {
        return;
    }
    for (text, units) in [("n", 934.0), ("CG", 1213.0 + 1307.0), ("I", 466.0), ("n n", 934.0 * 2.0 + 465.0)] {
        let w = width("Arial Narrow", text);
        assert!((w - 20.0 * units / 2048.0).abs() < 0.05, "{text} {w} {units}");
    }
    let height = lines("Arial Narrow", "n", |_, _| {})[0].height;
    assert!((height - 20.0 * (1916.0 + 434.0) / 2048.0).abs() < 0.01, "{height}");
}

#[test]
fn justified_spaces_give_way_only_from_word_2013() {
    let text = "some words of a line that is justified to both sides";
    let full = width("Arial", text);
    let first = |f: fn(&mut Settings)| {
        let l = lines("Arial", text, |d, p| {
            p.props.align = Some(Align::Justify);
            f(Arc::make_mut(&mut d.settings));
            // A little too narrow for all of it.
            let s = Arc::make_mut(&mut d.final_section);
            s.margin_right = s.page_w - s.margin_left - (full * 20.0) as i32 + 100;
        });
        l.len()
    };
    assert_eq!(first(|s| s.compat_mode = 15), 1);
    assert_eq!(first(|s| s.compat_mode = 12), 2);
    // As DOCX files without a mode are read.
    assert_eq!(first(|s| (s.compat_mode, s.no_compat_mode) = (15, true)), 2);
}

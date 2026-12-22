//! A character border takes room on every side of its text (all numbers measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn border(size: u16, space: u16, style: BorderStyle) -> Arc<CharProps> {
    Arc::new(CharProps { border: Some(Border { style, size, space, color: Color::Auto }), ..Default::default() })
}

fn layout(runs: &[(&str, Arc<CharProps>)]) -> Arc<ParaLayout> {
    let mut p = Paragraph::new("", Arc::default());
    for (text, props) in runs {
        p.insert_str(p.text.len(), text, props);
    }
    let mut d = Document { body: vec![Block::para(p)], ..Default::default() };
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Liberation Serif");
    st.default_chars.size = Some(22);
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    d.styles_changed();
    let l = Engine::new().layout(&d);
    l.pages[0]
        .items
        .iter()
        .find_map(|i| match i {
            Item::Para(p) => Some(p.layout.clone()),
            _ => None,
        })
        .unwrap()
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.06, "{a} is not {b}");
}

/// The end of the line's text, and the line's height, over the same text without borders.
fn room(runs: &[(&str, Arc<CharProps>)]) -> (f32, f32) {
    let plain: Vec<_> = runs.iter().map(|(t, _)| (*t, Arc::default())).collect();
    let (a, b) = (layout(runs), layout(&plain));
    let end = |p: &ParaLayout| p.frags.iter().map(|f| f.x + f.w).fold(0.0, f32::max);
    (end(&a) - end(&b), a.lines[0].height - b.lines[0].height)
}

#[test]
fn border_and_its_space_push_text_away() {
    let b = border(24, 4, BorderStyle::Single);
    let (w, h) = room(&[("Aa", Arc::default()), ("Bord", b.clone()), ("Cc", Arc::default())]);
    near(w, 14.0);
    near(h, 14.0);
    // Neighbours with the same border share a box; another border makes its own.
    let bold = Arc::new(CharProps { bold: Some(false), ..(*b).clone() });
    near(room(&[("Aa", b.clone()), ("Bb", bold), ("Cc", Arc::default())]).0, 14.0);
    near(room(&[("Aa", b), ("Bb", border(12, 0, BorderStyle::Single)), ("Cc", Arc::default())]).0, 17.0);
    // No border, no room.
    near(room(&[("Aa", border(24, 4, BorderStyle::None))]).0, 0.0);
}

#[test]
fn double_border_and_shadow_take_more() {
    // A double border is three times its width.
    near(room(&[("Bord", border(12, 0, BorderStyle::Double)), ("Cc", Arc::default())]).0, 9.0);
    let mut c = (*border(12, 0, BorderStyle::Single)).clone();
    c.border_shadow = Some(true);
    let runs = [("Bord", Arc::new(c)), ("Cc", Arc::default())];
    let (w, h) = room(&runs);
    near(w, 6.0);
    near(h, 6.0);
    // Four sides and the shadow's two.
    assert_eq!(char_border_edges(&layout(&runs), 0).len(), 6);
}

#[test]
fn border_opening_with_a_space_leaves_the_line_height() {
    let (w, h) = room(&[("Aa", Arc::default()), (" bcd", border(24, 4, BorderStyle::Single)), ("Cc", Arc::default())]);
    near(w, 14.0);
    near(h, 0.0);
}

#[test]
fn shading_stays_inside_the_border_and_highlight_fills_it() {
    let height = |c: CharProps| {
        let l = layout(&[("Bord", Arc::new(c))]);
        highlight_box(&l, &l.frags[0]).unwrap().3
    };
    let b = (*border(12, 4, BorderStyle::Single)).clone();
    let shaded = height(CharProps { shading: Some(Rgb(0xFFFF99)), ..b.clone() });
    near(height(CharProps { highlight: Some(Highlight::Rgb(Rgb(0xFFFF00))), ..b }) - shaded, 11.0);
}

//! Word lays the endnote separator out as an ordinary paragraph (numbers measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// `lines` body paragraphs in 12pt Times New Roman, then one endnote of two paragraphs.
fn doc(lines: usize) -> Document {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Times New Roman");
    st.default_chars.size = Some(24);
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    st.default_para.space_before = Some(0);
    st.default_para.space_after = Some(0);
    d.styles_changed();
    d.body = (0..lines).map(|_| Block::para(Paragraph::new("Body", Arc::default()))).collect();
    let note = ["Note", "Second"].map(|t| Block::para(Paragraph::new(t, Arc::default())));
    d.endnotes = Arc::new(vec![Note { id: 1, blocks: note.to_vec(), mark: None }]);
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    d
}

/// Each page's separator (x, y, width, thickness) and the tops of its endnote paragraphs.
fn notes(d: &Document) -> Vec<(Vec<[f32; 4]>, Vec<f32>)> {
    Engine::new()
        .layout(d)
        .pages
        .iter()
        .map(|p| {
            let line = |i: &Item| if let Item::Line { x, y, w, h, .. } = i { Some([*x, *y, *w, *h]) } else { None };
            let top = |i: &Item| match i {
                Item::Para(pp) if matches!(pp.story, Story::Endnote(_)) => Some(pp.oy),
                _ => None,
            };
            (p.items.iter().filter_map(line).collect(), p.items.iter().filter_map(top).collect())
        })
        .collect()
}

/// The separator sits at Times New Roman's own strikeout position, so these Word numbers only
/// hold with the real font (Liberation Serif's is 0.7pt lower).
fn has_times() -> bool {
    let ok = FontSystem::new().is_installed("Times New Roman");
    if !ok {
        eprintln!("skipped: Times New Roman is not installed");
    }
    ok
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.25, "{a} vs {b}");
}

#[test]
fn separator_takes_its_paragraphs_height_and_position() {
    if !has_times() {
        return;
    }
    let mut d = doc(1);
    let p = &notes(&d)[0];
    let [x, y, w, h] = p.0[0];
    for (got, word) in [(x, 72.0), (y, 93.86), (w, 144.0), (h, 0.6), (p.1[0], 99.6)] {
        near(got, word);
    }

    // Its space before is dropped, its space after and alignment count.
    let Block::Para(sep) = &mut Arc::make_mut(&mut d.endnote_separators)[0][0] else { unreachable!() };
    let sep = Arc::make_mut(sep);
    sep.props.space_before = Some(400);
    sep.props.space_after = Some(400);
    sep.props.align = Some(Align::Center);
    let p = &notes(&d)[0];
    near(p.0[0][0], 234.0);
    near(p.0[0][1], 93.86);
    near(p.1[0], 119.6);
}

#[test]
fn notes_run_over_beneath_the_continuation_separator() {
    if !has_times() {
        return;
    }
    // 44 lines leave room for the separator and the note's first line.
    let p = notes(&doc(44));
    assert_eq!((p[0].1.len(), p[1].1.len()), (1, 1));
    near(p[0].0[0][1], 687.34);
    near(p[1].0[0][1], 80.06);
    near(p[1].0[0][2], 468.0);
    near(p[1].1[0], 85.8);

    // 45 leave room for the separator only: it goes along with the note.
    let p = notes(&doc(45));
    assert!(p[0].0.is_empty() && p[0].1.is_empty());
    near(p[1].0[0][2], 144.0);
}

//! Rows of only vertically merged cells with `w:hideMark` are as high as an empty paragraph with the
//! document defaults' spacing and the default style's font: that style's own spacing doesn't count.
//! Measured in Word (modes 11, 14 and 15).
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// How high such a row is, with these document defaults and default style.
fn row(defaults: ParaProps, para: ParaProps, size: Option<u16>) -> f32 {
    let small = Arc::new(CharProps { size: Some(8), ..Default::default() });
    let single = ParaProps { space_before: Some(0), space_after: Some(0), line: Some(LineSpacing::Multiple(1.0)), ..Default::default() };
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars = CharProps { fonts: Fonts::all("Carlito"), size: Some(22), ..Default::default() };
    st.default_para = defaults;
    let normal = st.styles.iter_mut().find(|s| s.kind == StyleKind::Paragraph && s.is_default).unwrap();
    (normal.para, normal.chars) = (para, CharProps { size, ..Default::default() });
    let mut t = Table::new(5, 1, 3000, Arc::default());
    t.props.borders = None;
    for (ri, row) in t.rows.iter_mut().enumerate() {
        let cell = &mut row.cells[0];
        let inside = (1..4).contains(&ri);
        let mut p = Paragraph::new(if inside { "" } else { "x" }, small.clone());
        (p.mark, p.props) = (small.clone(), single.clone());
        cell.blocks = vec![Block::para(p)];
        if inside {
            cell.props.v_merge = if ri == 1 { VMerge::Restart } else { VMerge::Continue };
            cell.props.hide_mark = true;
        }
    }
    d.body = vec![Block::Table(Arc::new(t))];
    d.styles_changed();
    let l = Engine::new().layout(&d);
    let tops: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { (p.layout.shaped.text == "x").then(|| p.line_top(0)) } else { None }).collect();
    (tops[1] - tops[0] - 4.9) / 3.0
}

#[test]
fn merged_rows_take_their_spacing_from_the_document_defaults() {
    let spaced = |before, after, line: f32| ParaProps { space_before: Some(before), space_after: Some(after), line: Some(LineSpacing::Multiple(line / 240.0)), ..Default::default() };
    let auto = ParaProps { before_auto: Some(true), after_auto: Some(true), ..spaced(100, 100, 240.0) };
    for (what, height, word) in [
        ("spacing in the defaults", row(spaced(0, 160, 259.0), ParaProps::default(), None), 22.5),
        ("and none in the style", row(spaced(0, 160, 259.0), spaced(0, 0, 240.0), None), 22.5),
        ("spacing in the style", row(ParaProps::default(), spaced(0, 200, 276.0), None), 13.4),
        ("space before", row(spaced(200, 0, 240.0), ParaProps::default(), None), 23.4),
        ("automatic space", row(auto, ParaProps::default(), None), 13.4),
        ("the style's size", row(ParaProps::default(), ParaProps::default(), Some(40)), 24.4),
    ] {
        assert!((height - word).abs() < 0.15, "{what}: {height}, Word {word}");
    }
}

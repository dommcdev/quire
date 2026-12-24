//! Romanian text: letters with a comma below in fonts without them, and which words justified lines
//! squeeze in, both measured in Word.
use quire_layout::{Engine, Item, ParaLayout};
use quire_model::*;
use std::sync::Arc;

fn lay_out(text: &str, room: f32, align: Align) -> Arc<ParaLayout> {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let sect = Arc::make_mut(&mut doc.final_section);
    let full = sect.page_w - sect.margin_left - sect.margin_right;
    let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all("Times New Roman"), size: Some(24), ..Default::default() }));
    p.props.align = Some(align);
    p.props.indent_right = Some(full - (room * 20.0).round() as i32);
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap()
}

#[test]
fn letters_with_a_comma_below_are_as_wide_as_with_a_cedilla() {
    let l = lay_out("șțȘȚ", 300.0, Align::Left);
    for (adv, em) in l.advs.iter().zip([0.389, 0.278, 0.556, 0.611]) {
        assert!((adv - em * 12.0).abs() < 0.03, "{:?}", l.advs);
    }
}

#[test]
fn a_cedilla_stands_in_only_where_the_font_lacks_the_comma() {
    let l = lay_out("aș", 300.0, Align::Left);
    let mut st = l.shaped.styles[0].clone();
    st.cedillas = true;
    assert_eq!(st.drawn("Știți aşa"), "Ştiţi aşa");
    st.cedillas = false;
    assert_eq!(st.drawn("Știți aşa"), "Știți aşa");
}

#[test]
fn spaces_are_not_squeezed_by_a_hair_more_than_half_of_what_they_would_be_stretched() {
    let kept = format!("0000 {}", "aaa ".repeat(19));
    let text = format!("{kept}lui");
    let width = |t: &str| {
        let l = lay_out(t, 450.0, Align::Left);
        l.lines[0].right - l.lines[0].left
    };
    let (with, without) = (width(&text), width(kept.trim_end()));
    let stays = |more: f32| {
        let room = (with / 20.0 + without / 38.0 - more) / (1.0 / 20.0 + 1.0 / 38.0);
        lay_out(&format!("{text} zz zz zz zz zz zz"), room, Align::Justify).lines[0].clusters.end as usize >= text.len()
    };
    assert!(stays(-0.004));
    assert!(!stays(0.006));
}

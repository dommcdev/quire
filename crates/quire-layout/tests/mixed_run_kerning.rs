use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn lines(lead: &str, width: i32, first: bool, second: bool) -> Vec<String> {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let props = |kern| {
        Arc::new(CharProps {
            fonts: Fonts::all("Calibri"),
            size: Some(20),
            kern: Some(if kern { 2 } else { 0 }),
            ..Default::default()
        })
    };
    let text = format!("{lead}AV AV AV Z more");
    let mut p = Paragraph::new(&text, props(first));
    p.runs = vec![
        Run {
            end: lead.len() as u32,
            props: props(first),
        },
        Run {
            end: text.len() as u32,
            props: props(second),
        },
    ];
    let s = &doc.final_section;
    p.props.indent_right = Some(s.page_w - s.margin_left - s.margin_right - width);
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let Item::Para(p) = &layout.pages[0].items[0] else {
        panic!()
    };
    p.layout
        .lines
        .iter()
        .map(|line| {
            let r = &line.clusters;
            text[r.start as usize..r.end as usize].trim_end().to_owned()
        })
        .collect()
}

#[test]
fn word_fits_matching_runs_with_the_first_runs_kerning_on_each_line() {
    // Word mode 15, 10 pt Calibri. At 1030 twips Z fits only with kerning.
    assert_eq!(lines("ii ", 1030, true, false)[0], "ii AV AV AV Z");
    assert_eq!(lines("ii ", 1022, true, false)[0], "ii AV AV AV");
    assert_eq!(lines("ii ", 1030, false, true)[0], "ii AV AV AV");
    // At 900 twips the second run begins on the next line and sets its own kerning.
    assert_eq!(lines("iiiiiiiiiiiiii ", 900, true, false)[1], "AV AV AV");
    assert_eq!(lines("iiiiiiiiiiiiii ", 900, false, true)[1], "AV AV AV Z");
}

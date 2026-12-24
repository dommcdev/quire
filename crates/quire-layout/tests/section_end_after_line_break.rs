//! Before Word 2013 the mark of a paragraph that ends a section takes no line after a line break, nor
//! has the paragraph its space after. Andalus and the "PT Bold" fonts are set in Arial. Measured in
//! Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn para(text: &str, before: i32) -> Paragraph {
    let run = CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() };
    let mut p = Paragraph::new(text, Arc::new(run));
    p.props = ParaProps { line: Some(LineSpacing::Multiple(1.0)), space_before: Some(before), space_after: Some(160), ..Default::default() };
    p
}

/// How far the next section's first line is below the last paragraph's.
fn step(text: &str, mode: u8, ends: bool, before: i32) -> f32 {
    let mut d = Document::default();
    let section = Arc::new(Section { start: SectionStart::Continuous, ..Default::default() });
    let mut top = para(text, 0);
    top.section = ends.then(|| section.clone());
    d.body = vec![Block::para(top), Block::para(para("End", before))];
    d.final_section = section;
    let settings = Arc::make_mut(&mut d.settings);
    (settings.compat_mode, settings.no_compat_mode) = (mode, false);
    let l = Engine::new().layout(&d);
    let y: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.oy + p.layout.lines[0].baseline) } else { None }).collect();
    y[1] - y[0]
}

#[test]
fn a_sections_end_after_a_line_break_takes_no_room() {
    for (text, mode, ends, before, want) in [
        ("Top\n", 14, true, 0, 13.8),
        ("Top\n\n", 14, true, 0, 27.6),
        ("Top\n", 14, true, 400, 25.8),
        ("Top\n ", 14, true, 0, 35.6),
        ("Top", 14, true, 0, 21.8),
        ("Top\n", 14, false, 0, 35.6),
        ("Top\n", 15, true, 0, 35.6),
    ] {
        let got = step(text, mode, ends, before);
        assert!((got - want).abs() < 0.1, "{text:?} {mode} {ends} {before}: {got} for {want}");
    }
}

#[test]
fn arabic_display_fonts_are_set_in_arial() {
    for (name, want) in [("Andalus", "Arial"), ("PT Bold Heading", "Arial"), ("PT Simple Bold Ruled", "Arial"), ("Monotype Koufi", "Cambria")] {
        assert_eq!(quire_model::fonts::stand_in(name, None), want, "{name}");
    }
}

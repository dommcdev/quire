//! The mark of a section's end after a line break needs no room at the bottom of a page, with widow
//! control or without. Measured in Word.
use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

fn para(text: &str, line: LineSpacing, widow: bool) -> Paragraph {
    let run = CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() };
    let mut p = Paragraph::new(text, Arc::new(run));
    p.props = ParaProps { line: Some(line), space_before: Some(0), space_after: Some(0), widow_control: Some(widow), ..Default::default() };
    p
}

/// How many pages a section and the next one take, when the first's last paragraph starts `room`
/// twips above the bottom of its page.
fn pages(text: &str, room: i32, widow: bool, mode: u8) -> usize {
    let sect = Section { start: SectionStart::NextPage, ..Default::default() };
    let height = sect.page_h - sect.margin_top - sect.margin_bottom;
    let single = LineSpacing::Multiple(1.0);
    let mut last = para(text, single, widow);
    last.section = Some(Arc::new(sect.clone()));
    let mut d = Document { body: vec![Block::para(para("Top", LineSpacing::Exact(height - room), widow)), Block::para(last), Block::para(para("End", single, widow))], ..Default::default() };
    d.final_section = Arc::new(sect);
    let settings = Arc::make_mut(&mut d.settings);
    (settings.compat_mode, settings.no_compat_mode) = (mode, false);
    Engine::new().layout(&d).pages.len()
}

#[test]
fn the_mark_stays_with_the_break() {
    for mode in [14, 15] {
        for widow in [true, false] {
            for (text, room, want) in [("\n", 330, 2), ("X\n", 330, 2), ("X", 330, 2), ("\n\n", 620, 2), ("\n", 100, 3), ("X\n", 100, 3), ("\n\n", 330, 3)] {
                assert_eq!(pages(text, room, widow, mode), want, "{text:?} {room} {widow} {mode}");
            }
        }
        assert_eq!(pages("X\n ", 330, true, mode), 3);
    }
}

//! Footnotes snap to the section's line grid; one that runs over ends flush with the bottom margin,
//! leaves room for the space after the text above it, and fills whole pages if it's long (all
//! measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const BOTTOM: f32 = 720.0;

/// 11pt text with 10pt after each paragraph, and 10pt notes with none.
fn doc(refs: usize, more: usize, notes: &[usize], mode: u8) -> Document {
    let chars = |size| Arc::new(CharProps { size: Some(size), ..Default::default() });
    let para = |text: &str, size, after| {
        let mut p = Paragraph::new(text, chars(size));
        p.mark = chars(size);
        p.props.space_after = Some(after);
        p
    };
    let mut first = para("Body", 22, 200);
    for id in (1..=refs as u32).rev() {
        first.insert_object(4, Inline::FootnoteRef(id), &Arc::default());
    }
    let body = std::iter::once(first).chain((0..more).map(|i| para(&format!("More {i}"), 22, 200))).map(Block::para).collect();
    let notes = notes.iter().zip(1..).map(|(&n, id)| Note { id, mark: None, blocks: vec![Block::para(para(&"word ".repeat(n), 20, 0))] });
    let mut d = Document { body, footnotes: Arc::new(notes.collect()), ..Default::default() };
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Liberation Serif");
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    st.default_para.space_before = Some(0);
    d.styles_changed();
    Arc::make_mut(&mut d.settings).compat_mode = mode;
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    d
}

/// The lines of note `id` on `page`: the first's top, the last's bottom and how many.
fn note_lines(page: &Page, id: u32) -> Option<(f32, f32, usize)> {
    page.items.iter().find_map(|i| match i {
        Item::Para(p) if p.story == Story::Footnote(id) => {
            let last = p.lines.end as usize - 1;
            Some((p.line_top(p.lines.start as usize), p.line_top(last) + p.layout.lines[last].height, p.lines.len()))
        }
        _ => None,
    })
}

fn body_paras(page: &Page) -> usize {
    page.items.iter().filter(|i| matches!(i, Item::Para(p) if p.story == Story::Body)).count()
}

#[test]
fn notes_snap_to_the_line_grid() {
    let mut d = doc(2, 0, &[1, 1], 15);
    Arc::make_mut(&mut d.final_section).extra = Some(r#"<w:docGrid w:type="lines" w:linePitch="312"/>"#.into());
    let l = Engine::new().layout(&d);
    let [one, two] = [1, 2].map(|id| note_lines(&l.pages[0], id).unwrap());
    assert!((two.0 - one.0 - 15.6).abs() < 0.05 && (two.1 - BOTTOM).abs() < 0.05, "{one:?} {two:?}");
}

#[test]
fn a_split_note_ends_at_the_bottom_margin() {
    let l = Engine::new().layout(&doc(1, 0, &[1400], 15));
    let (top, bottom, _) = note_lines(&l.pages[0], 1).unwrap();
    assert!((bottom - BOTTOM).abs() < 0.05, "{bottom}");
    // Below the text (12.6pt) and its space after come the separator (12.6pt) and the note.
    let above = top - 72.0 - 12.6 - 10.0 - 12.6;
    assert!((-0.2..11.6).contains(&above), "{above}");
}

#[test]
fn a_long_note_fills_pages() {
    let l = Engine::new().layout(&doc(1, 30, &[3500], 15));
    let bodies: Vec<usize> = l.pages.iter().map(body_paras).collect();
    // The text goes on below the page the note takes whole.
    assert_eq!(bodies[..2], [1, 0], "{bodies:?}");
    assert!(note_lines(&l.pages[1], 1).unwrap().2 > 50);
    assert!(bodies.len() <= 6 && bodies.iter().sum::<usize>() == 31, "{bodies:?}");
}

#[test]
fn from_2013_only_a_lines_last_note_runs_over() {
    let first = |mode| {
        let mut d = doc(0, 2, &[1400, 5], mode);
        let mut p = Paragraph::new("Refs", Arc::default());
        for id in [2, 1] {
            p.insert_object(4, Inline::FootnoteRef(id), &Arc::default());
        }
        d.body[1] = Block::para(p);
        body_paras(&Engine::new().layout(&d).pages[0])
    };
    assert_eq!((first(14), first(15)), (2, 1));
}

#[test]
fn from_2013_the_space_after_text_fits_above_notes() {
    // 27 paragraphs of 22.6pt leave the 28th room for its line above the separator and the note,
    // but not for the space after it.
    let count = |mode| {
        let mut d = doc(1, 40, &[1], mode);
        Arc::make_mut(&mut d.final_section).page_h += 100;
        body_paras(&Engine::new().layout(&d).pages[0])
    };
    assert_eq!((count(14), count(15)), (28, 27));
}

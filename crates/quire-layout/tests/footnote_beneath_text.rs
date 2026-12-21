//! `w:sectPr/w:footnotePr/w:pos="beneathText"` places footnotes directly below body text
//! (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn calibri_doc(compat_mode: u8, beneath_text: bool) -> Document {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Calibri");
    st.default_chars.size = Some(22);
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    st.default_para.space_before = Some(0);
    st.default_para.space_after = Some(0);
    Arc::make_mut(&mut d.settings).compat_mode = compat_mode;
    d.styles_changed();
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    if beneath_text {
        s.footnote_pr = Some(NoteProps { pos: Some("beneathText".into()), ..Default::default() });
    }
    d
}

fn para_with_refs(text: &str, fn_id: Option<u32>, en_id: Option<u32>) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    if let Some(id) = fn_id {
        let at = p.len();
        p.insert_object(at, Inline::FootnoteRef(id), &Arc::default());
    }
    if let Some(id) = en_id {
        let at = p.len();
        p.insert_object(at, Inline::EndnoteRef(id), &Arc::default());
    }
    p
}

fn story_top(page: &Page, story: Story) -> f32 {
    page.items
        .iter()
        .find_map(|i| match i {
            Item::Para(pp) if pp.story == story => Some(pp.oy),
            _ => None,
        })
        .expect("missing story on page")
}

fn sep_lines(page: &Page) -> Vec<[f32; 4]> {
    page.items
        .iter()
        .filter_map(|i| match i {
            Item::Line { x, y, w, h, .. } => Some([*x, *y, *w, *h]),
            _ => None,
        })
        .collect()
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.35, "{a} vs {b}");
}

#[test]
fn beneath_text_positions_footnote_below_body_and_honors_spacing() {
    let mut d = calibri_doc(15, true);
    d.body = vec![Block::para(para_with_refs("Body", Some(1), None))];
    d.footnotes = Arc::new(vec![Note { id: 1, mark: None, blocks: vec![Block::para(Paragraph::new("Note", Arc::default()))] }]);

    let layout = Engine::new().layout(&d);
    let p = &layout.pages[0];
    let seps = sep_lines(p);
    assert_eq!(seps.len(), 1);
    // Word: 11pt Calibri line height 13.44pt -> body 72..85.44, sep line ~93.14, note top ~98.88.
    near(seps[0][0], 72.0);
    near(seps[0][1], 93.14);
    near(seps[0][2], 144.0);
    let base_note_y = story_top(p, Story::Footnote(1));
    near(base_note_y, 98.88);

    // Space after on the last body paragraph pushes the beneathText footnote down by that exact amount.
    if let Block::Para(bp) = &mut d.body[0] {
        Arc::make_mut(bp).props.space_after = Some(480); // 24pt
    }
    let layout2 = Engine::new().layout(&d);
    near(story_top(&layout2.pages[0], Story::Footnote(1)), base_note_y + 24.0);

    // Footnote separator paragraph's space before and after both count (measured in Word).
    if let Block::Para(bp) = &mut d.body[0] {
        Arc::make_mut(bp).props.space_after = Some(0);
    }
    let Block::Para(sep) = &mut Arc::make_mut(&mut d.footnote_separators)[0][0] else { unreachable!() };
    let sep = Arc::make_mut(sep);
    sep.props.space_before = Some(240); // 12pt
    sep.props.space_after = Some(240); // 12pt
    let layout3 = Engine::new().layout(&d);
    near(sep_lines(&layout3.pages[0])[0][1], 93.14 + 12.0);
    near(story_top(&layout3.pages[0], Story::Footnote(1)), base_note_y + 24.0);
}

#[test]
fn beneath_text_and_endnotes_order_depends_on_compat_mode() {
    for (compat, fn_first) in [(14, true), (15, false)] {
        let mut d = calibri_doc(compat, true);
        d.body = vec![Block::para(para_with_refs("Body", Some(1), Some(1)))];
        d.footnotes = Arc::new(vec![Note { id: 1, mark: None, blocks: vec![Block::para(Paragraph::new("Fn", Arc::default()))] }]);
        d.endnotes = Arc::new(vec![Note { id: 1, mark: None, blocks: vec![Block::para(Paragraph::new("En", Arc::default()))] }]);

        let layout = Engine::new().layout(&d);
        let p = &layout.pages[0];
        let fn_y = story_top(p, Story::Footnote(1));
        let en_y = story_top(p, Story::Endnote(1));
        if fn_first {
            // Word (compat < 15): footnotes come immediately below body, endnotes below footnotes.
            near(fn_y, 98.88);
            near(en_y, 125.76);
        } else {
            // Word (compat >= 15): endnotes come immediately below body, beneathText footnotes below endnotes.
            near(en_y, 98.88);
            near(fn_y, 125.76);
        }
    }
}

#[test]
fn beneath_text_follows_page_starting_section() {
    let mut d = calibri_doc(15, false);
    let mut s1 = (*d.final_section).clone();
    s1.footnote_pr = Some(NoteProps { pos: Some("beneathText".into()), ..Default::default() });
    let mut p1 = para_with_refs("SectOne", Some(1), None);
    p1.section = Some(Arc::new(s1));
    let p2 = para_with_refs("SectTwo", Some(2), None);
    d.body = vec![Block::para(p1), Block::para(p2)];
    d.footnotes = Arc::new(vec![
        Note { id: 1, mark: None, blocks: vec![Block::para(Paragraph::new("Fn1", Arc::default()))] },
        Note { id: 2, mark: None, blocks: vec![Block::para(Paragraph::new("Fn2", Arc::default()))] },
    ]);

    // Next-page section break: page 1 uses beneathText, page 2 uses pageBottom.
    let layout = Engine::new().layout(&d);
    assert_eq!(layout.pages.len(), 2);
    near(story_top(&layout.pages[0], Story::Footnote(1)), 98.88);
    assert!(story_top(&layout.pages[1], Story::Footnote(2)) > 700.0);

    // Continuous section break on same page: section 1 (starting the page) wins for all footnotes.
    Arc::make_mut(&mut d.final_section).start = SectionStart::Continuous;
    let layout_cont = Engine::new().layout(&d);
    assert_eq!(layout_cont.pages.len(), 1);
    near(story_top(&layout_cont.pages[0], Story::Footnote(1)), 112.32);
    near(story_top(&layout_cont.pages[0], Story::Footnote(2)), 125.76);
}

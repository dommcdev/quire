//! Word draws note separators on the 600 dpi dot grid from the separator run's OS/2
//! strikeout metrics (measured on `own-pages/lab` n0_basic and n1_note_line200).

use std::sync::Arc;

use quire_layout::{Engine, Item, ObjBox};
use quire_model::*;
use quire_place::pdf::Page;

fn separator_edges(font: &str, size: u16, sep_line: i32) -> [f32; 4] {
    let style = Arc::new(CharProps {
        fonts: Fonts::all(font),
        size: Some(size),
        ..Default::default()
    });
    let body_line = |text: &str, note: bool| {
        let mut p = Paragraph::new(text, style.clone());
        p.props.space_before = Some(0);
        p.props.space_after = Some(0);
        p.props.line = Some(LineSpacing::Exact(300));
        if note {
            p.insert_object(p.len(), Inline::FootnoteRef(1), &style);
        }
        Block::para(p)
    };
    let mut note = Paragraph::new("N", style.clone());
    note.props.space_before = Some(0);
    note.props.space_after = Some(0);
    note.props.line = Some(LineSpacing::Exact(300));
    let mut doc = Document {
        body: vec![
            body_line("B0", false),
            body_line("B1", true),
            body_line("B2", false),
            body_line("B3", false),
        ],
        footnotes: Arc::new(vec![Note {
            id: 1,
            mark: None,
            blocks: vec![Block::para(note)],
        }]),
        ..Default::default()
    };
    let sep = &mut Arc::make_mut(&mut doc.footnote_separators)[0];
    let Block::Para(p) = &mut sep[0] else {
        unreachable!()
    };
    let p = Arc::make_mut(p);
    p.props.space_before = Some(0);
    p.props.space_after = Some(0);
    p.props.line = Some(LineSpacing::Exact(sep_line));
    p.objects.clear();
    p.insert_object(0, Inline::Opaque("<w:separator/>".into()), &style);
    let layout = Engine::new().layout(&doc);
    let page = Page::new(12240.0, 15840.0);
    let dot = |pt: f32| quire_place::dots(quire_place::from_points(pt));
    let len = |pt: f32| (f64::from(pt) / quire_place::DOT).round() as i32;
    for item in &layout.pages[0].items {
        if let Item::Line {
            x,
            y,
            w,
            h,
            grid: true,
            ..
        } = item
        {
            let (x0, y0) = (dot(*x), dot(*y));
            return page.bar_f32([x0, x0 + len(*w), y0, y0 + len(*h)]);
        }
    }
    panic!("no separator line");
}

#[test]
fn note_separator_rule_uses_whole_dot_strikeout_metrics() {
    // Calibri 11 (default separator run): 6 dots thick, 23 dots above baseline.
    // Word subtracts top-down f32 endpoints (700.056_f32 - 699.336_f32 = 0.72003).
    assert_eq!(
        separator_edges("Calibri", 22, 300),
        [72.024, 91.944, 144.02, 0.72003]
    );
    // Arial 10: 4 dots thick, 21 dots above baseline. Exact 200-twip separator line.
    assert_eq!(separator_edges("Arial", 20, 300), [72.024, 91.944, 144.02, 0.48004]);
    assert_eq!(separator_edges("Arial", 20, 200), [72.024, 90.864, 144.02, 0.47998]);
}

#[test]
fn note_mark_uses_native_script_advance() {
    // Word `sup2_Arial_13`: Arial 13 pt superscript note mark (8.5 pt effective) is 40 dots
    // wide, so "N0" starts 40 dots after the line's left edge.
    let style = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(26),
        ..Default::default()
    });
    let sup = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(26),
        vert_align: Some(VertAlign::Super),
        ..Default::default()
    });
    let mut body = Paragraph::new("B", style.clone());
    body.insert_object(body.len(), Inline::FootnoteRef(1), &sup);
    let mut note = Paragraph::new("N0", style);
    note.insert_object(0, Inline::FootnoteRef(1), &sup);
    let doc = Document {
        body: vec![Block::para(body)],
        footnotes: Arc::new(vec![Note {
            id: 1,
            mark: None,
            blocks: vec![Block::para(note)],
        }]),
        ..Default::default()
    };
    let layout = Engine::new().layout(&doc);
    let pp = layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Para(pp) if pp.story == Story::Footnote(1) => Some(pp.clone()),
            _ => None,
        })
        .expect("footnote paragraph");
    let line = pp.layout.printed(0);
    assert_eq!(line.glyphs.first().map(|g| g.x), Some(40));
}

#[test]
fn note_mark_letters_are_not_kerned() {
    // Word, Arial 14 pt body: the superscript mark "11" (9 pt effective) takes 42 dots
    // a digit, as "12" to "22" do, not the kerned 36 dots of ordinary text.
    let style = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(28),
        ..Default::default()
    });
    let sup = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(28),
        vert_align: Some(VertAlign::Super),
        ..Default::default()
    });
    let mut body = Paragraph::new("B", style.clone());
    body.insert_object(body.len(), Inline::FootnoteRef(1), &sup);
    let doc = Document {
        body: vec![Block::para(body)],
        footnotes: Arc::new(vec![Note {
            id: 1,
            mark: Some("11".into()),
            blocks: vec![Block::para(Paragraph::new("N", style))],
        }]),
        ..Default::default()
    };
    let layout = Engine::new().layout(&doc);
    let pp = layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Para(pp) => Some(pp.clone()),
            _ => None,
        })
        .expect("body paragraph");
    let line = pp.layout.printed(0);
    assert_eq!(line.fields.first().map(|f| f.advances.as_slice()), Some([42, 42].as_slice()));
}

#[test]
fn footnote_numbering_ignores_document_settings() {
    let style = Arc::new(CharProps::default());
    let sup = Arc::new(CharProps {
        vert_align: Some(VertAlign::Super),
        ..Default::default()
    });
    let mut body = Paragraph::new("B", style.clone());
    body.insert_object(body.len(), Inline::FootnoteRef(1), &sup);
    let mut note = Paragraph::new("N", style);
    note.insert_object(0, Inline::FootnoteRef(1), &sup);
    let mut doc = Document {
        body: vec![Block::para(body)],
        footnotes: Arc::new(vec![Note {
            id: 1,
            mark: None,
            blocks: vec![Block::para(note)],
        }]),
        ..Default::default()
    };
    let st = Arc::make_mut(&mut doc.settings);
    st.footnote_start = 5;
    st.footnote_fmt = Some(quire_model::numbering::NumFormat::UpperRoman);
    let layout = Engine::new().layout(&doc);
    let pp = layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Para(pp) if pp.story == Story::Footnote(1) => Some(pp.clone()),
            _ => None,
        })
        .expect("footnote paragraph");
    let labels: Vec<_> = pp
        .layout
        .shaped
        .objects
        .iter()
        .filter_map(|o| match o {
            ObjBox::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, ["1"]);
}

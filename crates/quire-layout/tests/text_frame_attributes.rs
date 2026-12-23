//! Which `w:framePr` attributes make a text frame and where it goes (numbers measured in Word, on
//! a Letter page with 1in margins and 12pt Times New Roman, 10pt after each paragraph).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn para(text: &str, frame: Option<&str>) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.extra = frame.map(|a| format!("<w:framePr {a}/>").into());
    p
}

/// `Before`, the framed paragraph(s), then `After`.
fn doc(framed: Vec<Paragraph>) -> Document {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Times New Roman");
    st.default_chars.size = Some(24);
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    st.default_para.space_before = Some(0);
    st.default_para.space_after = Some(200);
    d.styles_changed();
    d.body = [vec![para("Before", None)], framed, vec![para("After", None)]].concat().into_iter().map(Block::para).collect();
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    d
}

/// The top left corner of body paragraph `i`'s text.
fn at(d: &Document, i: u32) -> (f32, f32) {
    let l = Engine::new().layout(d);
    let Some(pp) = l.pages[0].items.iter().find_map(|it| match it {
        Item::Para(pp) if pp.path[..] == [i] => Some(pp),
        _ => None,
    }) else {
        panic!("paragraph {i} isn't on the page")
    };
    (pp.x + pp.layout.lines[0].left, pp.oy)
}

fn near(got: (f32, f32), word: (f32, f32), what: &str) {
    assert!((got.0 - word.0).abs() < 0.7 && (got.1 - word.1).abs() < 0.7, "{what}: {got:?} vs {word:?}");
}

#[test]
fn attributes_without_geometry_leave_the_paragraph_in_the_text() {
    for a in [r##"fillcolor="#FCE94F""##, r#"w:wrap="auto""#, r#"w:wrap="notBeside""#, r#"w:hAnchor="text""#, r#"w:vAnchor="margin""#, r#"w:x="0""#, r#"w:hSpace="180""#, r#"w:wrap="auto" w:xAlign="left" w:yAlign="inline""#] {
        let d = doc(vec![para("Frame", Some(a))]);
        near(at(&d, 1), (72.0, 95.8), a);
        near(at(&d, 2), (72.0, 119.6), a);
    }
}

#[test]
fn frames_default_to_the_column_and_margin_and_in_line() {
    for (a, word) in [
        (r#"w:w="2000""#, (72.0, 95.8)),
        (r#"w:w="2000" w:vAnchor="page""#, (72.0, 95.8)),
        (r#"w:w="2000" w:y="3000""#, (72.0, 222.0)),
        (r#"w:w="2000" w:vAnchor="page" w:y="3000""#, (72.0, 150.0)),
        (r#"w:w="2000" w:vAnchor="text" w:y="400""#, (72.0, 115.8)),
        (r#"w:w="2000" w:hAnchor="page" w:xAlign="right""#, (512.0, 95.8)),
        (r#"w:w="2000" w:hAnchor="page" w:x="3000" w:xAlign="center""#, (150.0, 95.8)),
        (r#"w:w="2000" w:xAlign="center" w:x="0""#, (72.0, 95.8)),
        (r#"w:xAlign="center""#, (290.7, 95.8)),
    ] {
        let mut d = doc(vec![para("Frame", Some(a))]);
        // (From Word 2013 on only a text anchor is in line: see drop_cap_frames.rs.)
        Arc::make_mut(&mut d.settings).compat_mode = 14;
        near(at(&d, 1), word, a);
    }
}

#[test]
fn a_paragraphs_attributes_add_to_its_styles() {
    let mut framed = para("Frame", Some(r#"w:wrap="notBeside""#));
    framed.props.style = Some("Framed".into());
    let mut d = doc(vec![framed]);
    let mut style = Style::para("Framed", "Framed");
    style.para.extra = Some(r#"<w:framePr w:w="2000" w:vAnchor="page" w:hAnchor="page" w:x="3000" w:y="3000"/>"#.into());
    Arc::make_mut(&mut d.styles).upsert(style);
    d.styles_changed();
    near(at(&d, 1), (150.0, 150.0), "style's position");
}

#[test]
fn borders_reach_the_frames_bottom() {
    let mut framed = para("Frame", Some(r#"w:w="3000" w:h="1000" w:hRule="exact" w:x="2000" w:y="2000""#));
    let line = Border { style: BorderStyle::Single, size: 4, space: 1, color: Color::Auto };
    framed.props.borders = Some(Borders { bottom: Some(line), ..Default::default() });
    let l = Engine::new().layout(&doc(vec![framed]));
    let bottom = l.pages[0].items.iter().find_map(|i| if let Item::Line { y, h, .. } = i { Some(y + h) } else { None }).unwrap();
    assert!((bottom - 222.0).abs() < 0.5, "{bottom}");
}

//! Word's drop caps are text frames like any other, and what goes for one goes for all: numbers
//! measured in Word on a Letter page with 1in margins, a 55pt Times New Roman `L` (33.6pt wide)
//! on a 41.35pt line after `Before`, 8pt after each paragraph.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const DROP: &str = r#"w:dropCap="drop" w:lines="3" w:wrap="around" w:vAnchor="text" w:hAnchor="text""#;

fn para(text: &str, size: u16) -> Paragraph {
    Paragraph::new(text, Arc::new(CharProps { size: Some(size), ..Default::default() }))
}

/// `before` paragraphs, the cap in a frame with `attrs`, then text in `props`.
fn doc(compat: u8, before: usize, attrs: &str, props: ParaProps) -> Document {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Times New Roman");
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    st.default_para.space_before = Some(0);
    st.default_para.space_after = Some(160);
    d.styles_changed();
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    let mut cap = para("L", 110);
    cap.props.line = Some(LineSpacing::Exact(827));
    cap.props.extra = Some(format!("<w:framePr {attrs}/>").into());
    let mut text = para(&"orem ipsum dolor sit amet ".repeat(12), 24);
    text.props = props;
    let mut body = vec![para("Before", 24); before];
    body.extend([cap, text]);
    d.body = body.into_iter().map(Block::para).collect();
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    d
}

/// The page, left edge and top of body paragraph `i`'s first two lines.
fn lines(d: &Document, i: u32) -> (usize, [f32; 2], f32) {
    let l = Engine::new().layout(d);
    for (n, page) in l.pages.iter().enumerate() {
        for it in &page.items {
            if let Item::Para(pp) = it
                && pp.path[..] == [i]
            {
                let ls = &pp.layout.lines;
                return (n, [pp.x + ls[0].left, pp.x + ls.get(1).unwrap_or(&ls[0]).left], pp.oy);
            }
        }
    }
    panic!("paragraph {i} isn't laid out")
}

fn near(got: f32, word: f32, what: &str) {
    assert!((got - word).abs() < 0.15, "{what}: {got} vs {word}");
}

fn indent(left: i32, first: i32) -> ParaProps {
    ParaProps { indent_left: Some(left), indent_first: Some(first), ..Default::default() }
}

#[test]
fn text_starts_at_the_caps_edge_plus_its_h_space() {
    for (attrs, cap, text) in [
        (DROP.to_owned(), 72.0, 105.62),
        (format!(r#"{DROP} w:hSpace="720""#), 72.0, 141.62),
        // From the page without an offset: in the margin beside the text.
        (DROP.replace("hAnchor=\"text", "hAnchor=\"page"), 38.4, 72.0),
        (DROP.replace("hAnchor=\"text", "hAnchor=\"page") + r#" w:hSpace="288""#, 24.0, 72.0),
    ] {
        let d = doc(15, 1, &attrs, ParaProps::default());
        near(lines(&d, 1).1[0], cap, &attrs);
        near(lines(&d, 2).1[0], text, &attrs);
        near(lines(&d, 2).1[1], text, &attrs);
    }
}

#[test]
fn indents_beside_a_frame() {
    // Before Word 2013 a hanging first line's indent counts from the frame's edge.
    for (compat, left, first, word) in [
        (15, 720, -360, [105.62, 108.0]),
        (14, 720, -360, [123.62, 108.0]),
        (15, 1440, -360, [126.0, 144.0]),
        (14, 1440, -360, [159.62, 144.0]),
        (15, 360, 360, [123.62, 105.62]),
        (14, 360, 360, [123.62, 105.62]),
        (14, 720, 0, [108.0, 108.0]),
    ] {
        let got = lines(&doc(compat, 1, DROP, indent(left, first)), 2).1;
        near(got[0], word[0], &format!("{compat} {left} {first}, line 1"));
        near(got[1], word[1], &format!("{compat} {left} {first}, line 2"));
    }
}

#[test]
fn a_frame_without_a_text_anchor_is_in_line_only_before_word_2013() {
    let attrs = r#"w:dropCap="drop" w:lines="3" w:wrap="around" w:hAnchor="text""#;
    near(lines(&doc(15, 1, attrs, ParaProps::default()), 1).2, 72.0, "2013");
    assert!(lines(&doc(14, 1, attrs, ParaProps::default()), 1).2 > 90.0);
}

#[test]
fn a_cap_that_does_not_fit_takes_its_text_to_the_next_page() {
    // 648pt between the margins, 21.8pt a paragraph: 27 leave 59pt, 28 leave 38pt.
    for (before, page) in [(27, 0), (28, 1)] {
        let d = doc(15, before, DROP, ParaProps::default());
        let i = before as u32;
        assert_eq!((lines(&d, i).0, lines(&d, i + 1).0), (page, page), "after {before} paragraphs");
    }
}

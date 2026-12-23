//! Objects placed relative to the line they're anchored in (`relativeFrom="line"`), and the lines
//! that go beside them (numbers measured in Word: a 50 by 40pt shape anchored in the second line
//! of a paragraph after six others, in 12pt Times New Roman).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn doc(anchor: Anchor, text: [&str; 2]) -> Document {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Times New Roman");
    st.default_chars.size = Some(24);
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    st.default_para.space_before = Some(0);
    st.default_para.space_after = Some(0);
    d.styles_changed();
    let mut p = Paragraph::new(&text.concat(), Arc::default());
    let img = Image { media: "".into(), cx: 635_000, cy: 508_000, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None };
    p.insert_object(text[0].len(), Inline::Image(img), &Arc::default());
    d.body = (0..6).map(|_| Block::para(Paragraph::new("Pad", Arc::default()))).chain([Block::para(p)]).collect();
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    d
}

/// The shape's top on the page, and how many lines the anchor paragraph's first text piece fills.
fn place(d: &Document) -> (f32, f32) {
    let l = Engine::new().layout(d);
    let items = &l.pages[0].items;
    let y = items.iter().find_map(|i| if let Item::Image { y, .. } = i { Some(*y) } else { None }).expect("shape");
    let first = items.iter().filter_map(|i| if let Item::Para(pp) = i { Some(pp) } else { None }).find(|pp| pp.path[..] == [6]).unwrap();
    (y, first.layout.lines[0].bytes.end as f32)
}

#[test]
fn aligned_to_the_top_of_the_anchor_line() {
    let in_mode = |mode, rel_y, align_y, y| {
        let mut d = doc(Anchor { wrap: Wrap::None, rel_y, align_y, y, ..Default::default() }, ["One\nTwo", " tail\nThree"]);
        Arc::make_mut(&mut d.settings).compat_mode = mode;
        place(&d).0
    };
    let at = |rel_y, align_y, y| in_mode(14, rel_y, align_y, y);
    for (got, word) in [
        (at(AnchorRel::Line, None, 0), 168.6),
        (at(AnchorRel::Line, None, 127_000), 178.6),
        (at(AnchorRel::Line, Some(PosAlign::Start), 0), 168.6),
        (at(AnchorRel::Line, Some(PosAlign::Center), 0), 148.6),
        (at(AnchorRel::Line, Some(PosAlign::End), 0), 128.6),
        // A paragraph has nothing to align to but its top.
        (at(AnchorRel::Paragraph, Some(PosAlign::Center), 0), 154.8),
        (at(AnchorRel::Paragraph, Some(PosAlign::End), 0), 154.8),
        // From Word 2013 on it's aligned within the 13.8pt line instead.
        (in_mode(15, AnchorRel::Line, Some(PosAlign::Start), 0), 168.6),
        (in_mode(15, AnchorRel::Line, Some(PosAlign::Center), 0), 155.5),
        (in_mode(15, AnchorRel::Line, Some(PosAlign::End), 0), 142.4),
    ] {
        assert!((got - word).abs() < 0.1, "{got} vs {word}");
    }
}

#[test]
fn a_line_goes_beside_an_object_that_ends_at_its_top() {
    let words = "word ".repeat(60);
    let first_line = |y| {
        let anchor = Anchor { wrap: Wrap::Square, rel_y: AnchorRel::Paragraph, x: 2_540_000, y, dist: [0; 4], ..Default::default() };
        place(&doc(anchor, ["", &words])).1
    };
    let (touching, a_twip_above, far) = (first_line(-508_000), first_line(-508_000 - 635), first_line(-5_080_000 / 4));
    assert_eq!(a_twip_above, far);
    assert!(touching < far, "{touching} vs {far}");
}

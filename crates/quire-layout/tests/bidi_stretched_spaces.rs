//! Justified right-to-left lines and right-to-left paragraph marks, against Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn lay(text: &str, props: ParaProps, mark: CharProps) -> Arc<ParaLayout> {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts { cs: Some(FontRef::Name("Caladea".into())), ..Fonts::all("Carlito") };
    (st.default_chars.size, st.default_chars.cs_size) = (Some(22), Some(44));
    let mut p = Paragraph::new(text, Arc::new(CharProps { rtl: Some(true), ..Default::default() }));
    p.mark = Arc::new(mark);
    p.props = props;
    d.body = vec![Block::para(p)];
    d.styles_changed();
    let l = Engine::new().layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else { panic!("expected a paragraph") };
    pp.layout.clone()
}

/// A stretched space drawn with the word before it would have its room on the word's right.
#[test]
fn stretched_spaces_are_drawn_apart() {
    let props = ParaProps { bidi: Some(true), align: Some(Align::Justify), ..Default::default() };
    let l = lay(&"אבגדה וזח ".repeat(20), props, CharProps::default());
    assert!(l.lines.len() > 1);
    let words: Vec<_> = l.frags.iter().filter(|f| f.line == 0).map(|f| &l.shaped.text[f.bytes.start as usize..f.bytes.end as usize]).filter(|t| !t.trim().is_empty()).collect();
    assert!(words.len() > 3 && words.iter().all(|t| !t.contains(' ')), "{words:?}");
}

/// An empty paragraph with a right-to-left mark is as high as its complex script font and size make it.
#[test]
fn right_to_left_marks_take_the_complex_script_font() {
    let height = |mark: CharProps| lay("", ParaProps::default(), mark).height;
    let rtl = height(CharProps { rtl: Some(true), ..Default::default() });
    let same = height(CharProps { fonts: Fonts::all("Caladea"), size: Some(44), ..Default::default() });
    assert!((rtl - same).abs() < 0.01 && rtl > 1.5 * height(CharProps::default()), "{rtl} {same}");
}

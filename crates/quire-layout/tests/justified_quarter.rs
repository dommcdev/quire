use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn justified_spaces_stop_at_exactly_one_quarter() {
    // Word, Times New Roman 12pt: 12 spaces give 9pt. The line needs
    // 9.0078125pt at 187pt, so the last word fits only one twip later.
    let text = format!("{}12345678 follow words here", "i1 ".repeat(12));
    for (mode, twips, fits) in [(15, 3740, false), (15, 3741, true), (14, 3741, false)] {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        let chars = CharProps { fonts: Fonts::all("Times New Roman"), size: Some(24), ..Default::default() };
        let mut p = Paragraph::new(&text, Arc::new(chars));
        p.props.align = Some(Align::Justify);
        p.props.indent_right = Some(9360 - twips);
        doc.body = vec![Block::para(p)];
        let layout = Engine::new().layout(&doc);
        let Item::Para(pp) = &layout.pages[0].items[0] else { panic!() };
        let end = pp.layout.lines[0].bytes.end as usize;
        assert_eq!(text[..end].contains("12345678"), fits, "mode {mode}, {twips} twips: {end}");
    }
}

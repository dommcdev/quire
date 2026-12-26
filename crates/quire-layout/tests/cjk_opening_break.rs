use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn full_width_openers_can_start_a_line_after_letters_or_digits() {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let fonts = Fonts::all("MS Mincho");
    Arc::make_mut(&mut doc.styles).default_chars.fonts = fonts.clone();
    let style = Arc::new(CharProps {
        fonts,
        size: Some(24),
        ..Default::default()
    });
    let s = &doc.final_section;
    let full = s.page_w - s.margin_left - s.margin_right;
    let mut engine = Engine::new();
    // Word, 12 pt MS Mincho: 日 is 240 twips, Latin letters and digits are 120.
    // At 720 twips the pair fits exactly; a closing mark keeps it on line two.
    for pair in ["AB", "12"] {
        for (mark, width, end) in [
            ('「', 719, 2),
            ('「', 720, 4),
            ('（', 721, 4),
            ('【', 959, 4),
            ('）', 721, 2),
        ] {
            let mut p = Paragraph::new(&format!("日日{pair}{mark}本日"), style.clone());
            p.props.auto_space_de = Some(false);
            p.props.auto_space_dn = Some(false);
            p.props.indent_right = Some(full - width);
            doc.body = vec![Block::para(p)];
            let layout = engine.layout(&doc);
            let first = layout.pages[0].items.iter().find_map(|i| match i {
                Item::Para(p) => Some(p.layout.lines[0].clusters.end),
                _ => None,
            });
            assert_eq!(first, Some(end), "{pair}{mark} at {width} twips");
        }
    }
}

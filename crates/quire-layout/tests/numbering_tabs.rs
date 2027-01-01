use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

#[test]
fn direct_doc_tab_can_bypass_the_hanging_indent() {
    // Word puts item 5's text one 36 pt tab beyond its marker, despite
    // the 18 pt hanging indent (legacy DOC, mode 11).
    let mut doc = Document::default();
    let settings = Arc::make_mut(&mut doc.settings);
    settings.compat_mode = 11;
    settings.default_tab = 720;
    settings.no_indent_number_tab = true;
    Arc::make_mut(&mut doc.preserved).format = SourceFormat::Doc;

    let mut level = numbering::Level::new(0, NumFormat::Decimal, "%1", 1800, 360);
    level.start = 5;
    let num_id = Arc::make_mut(&mut doc.numbering).add_levels(vec![level]);
    let style = Arc::new(CharProps {
        fonts: Fonts::all("Times New Roman"),
        size: Some(24),
        ..Default::default()
    });
    let mut paragraph = Paragraph::new("Item", style);
    paragraph.props.numbering = Some(Some(NumRef { num_id, level: 0 }));
    paragraph.props.tabs = Some(Arc::from([1440, 2160].map(|pos| TabStop {
        pos,
        align: TabAlign::Left,
        leader: TabLeader::None,
    })));
    doc.body.push(Block::para(paragraph));

    let layout = Engine::new().layout(&doc);
    let label = layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Para(p) => p.layout.label.as_ref().map(|(label, _)| label),
            _ => None,
        })
        .unwrap();
    assert_eq!(&*label.text, "5");
    assert!(
        (label.span - 36.0).abs() < 0.006,
        "label span {}",
        label.span
    );
}

fn label_style(format: NumFormat, level: impl FnOnce(&mut numbering::Level)) -> quire_layout::DrawStyle {
    let mut doc = Document::default();
    let mut lv = numbering::Level::new(0, format, "o", 720, 360);
    level(&mut lv);
    let num_id = Arc::make_mut(&mut doc.numbering).add_levels(vec![lv]);
    let mut paragraph = Paragraph::new("Item", Arc::new(CharProps::default()));
    paragraph.mark = Arc::new(CharProps { bold: Some(true), italic: Some(true), ..Default::default() });
    paragraph.props.numbering = Some(Some(NumRef { num_id, level: 0 }));
    doc.body.push(Block::para(paragraph));
    let layout = Engine::new().layout(&doc);
    let label = |item: &Item| match item {
        Item::Para(p) => p.layout.label.as_ref().map(|(label, _)| label.style.clone()),
        _ => None,
    };
    layout.pages[0].items.iter().find_map(label).unwrap()
}

/// Word prints a bullet upright and light under a bold italic mark (`b1b9c39ee234`, `af5275318898`),
/// unless its level says otherwise (`74bc0f73e457`). A number takes both from the mark.
#[test]
fn a_bullet_is_bold_only_by_its_level() {
    let look = |st: quire_layout::DrawStyle| (st.bold, st.italic);
    assert_eq!(look(label_style(NumFormat::Bullet, |_| ())), (false, false));
    assert_eq!(look(label_style(NumFormat::Bullet, |l| l.chars.bold = Some(true))), (true, false));
    assert_eq!(look(label_style(NumFormat::Decimal, |_| ())), (true, true));
}

/// Wingdings draws `▪` small at A0 and as Word's default square bullet at A7, 937 units wide. The code in
/// the file counts, in a list (`620bcc1e435f`) as in text.
#[test]
fn a_symbol_keeps_its_own_code() {
    let square = Some('\u{F0A7}');
    assert_eq!(label_style(NumFormat::Bullet, |l| (l.text, l.symbol) = ("▪".into(), Some(("Wingdings".into(), "\u{F0A7}".into())))).code, square);
    let width = |code| {
        let symbol = Some(Arc::new(Symbol { font: "Wingdings".into(), code, text: false }));
        let props = CharProps { fonts: Fonts::all("Wingdings"), size: Some(20), symbol, ..Default::default() };
        let mut doc = Document::default();
        doc.body = vec![Block::para(Paragraph::new("▪", Arc::new(props)))];
        let layout = Engine::new().layout(&doc);
        let adv = |item: &Item| if let Item::Para(p) = item { Some(p.layout.shaped.clusters[0].adv) } else { None };
        layout.pages[0].items.iter().find_map(adv).unwrap()
    };
    assert!((width(0xF0A7) - 9.37 / 2.048).abs() < 0.01, "{}", width(0xF0A7));
    assert!((width(0xF0A0) - 6.41 / 2.048).abs() < 0.01, "{}", width(0xF0A0));
}

/// A `w:sym` is on the printer's dots like the letters around it (`fdo78384`: an arrow at 72.024 pt).
/// Without its font a stand-in is drawn, which isn't.
#[test]
fn a_symbol_in_text_is_printed_like_a_letter() {
    let symbol = Some(Arc::new(Symbol { font: "Wingdings".into(), code: 0xF0E7, text: false }));
    let arrow = symbols::symbol_to_unicode("Wingdings", '\u{F0E7}').unwrap().to_string();
    let mut doc = Document::default();
    doc.body = vec![Block::para(Paragraph::new(&arrow, Arc::new(CharProps { fonts: Fonts::all("Wingdings"), size: Some(144), symbol, ..Default::default() })))];
    let mut engine = Engine::new();
    let layout = engine.layout(&doc);
    let Some(Item::Para(p)) = layout.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!() };
    assert_eq!(p.layout.printed(0).is_placed(0..1), engine.shaper.fonts.is_installed("Wingdings"));
}

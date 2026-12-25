use quire_layout::{Engine, Item, ParaPlace};
use quire_model::*;
use std::sync::Arc;

fn font(name: &str) -> CharProps {
    let name = Some(FontRef::Name(name.into()));
    CharProps { fonts: Fonts { ascii: name.clone(), h_ansi: name.clone(), east_asia: name, ..Default::default() }, size: Some(20), ..Default::default() }
}

fn lines(doc: &Document) -> Vec<ParaPlace> {
    let layout = Engine::new().layout(doc);
    layout.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.clone()) } else { None }).collect()
}

/// A paragraph of 10pt letters in lines 20 em wide and `extra` more.
fn paragraph(text: &str, align: Align, extra: i32, compress: bool, hang: bool) -> Document {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compress_punctuation = compress;
    Arc::make_mut(&mut doc.styles).default_chars.fonts.east_asia = Fonts::all("MS Mincho").east_asia;
    let s = Arc::make_mut(&mut doc.final_section);
    let room = s.page_w - s.margin_left - s.margin_right;
    let props = ParaProps {
        align: Some(align),
        indent_right: Some(room - 4000 - extra),
        extra: (!hang).then(|| "<w:overflowPunct w:val=\"0\"/>".into()),
        ..Default::default()
    };
    let mut p = Paragraph::new(text, Arc::new(CharProps { kern: Some(2), ..font("Yu Mincho") }));
    p.props = props.into();
    doc.body = vec![Block::para(p)].into();
    doc
}

/// Letters on the first line, and where the letter `at` and the one after it start.
fn first_line(doc: &Document, at: usize) -> (usize, f32) {
    let p = &lines(doc)[0];
    let l = &p.layout.lines[0];
    (l.clusters.len(), p.layout.xs[at + 1] - p.layout.xs[at])
}

fn marked(at: &[usize]) -> String {
    (0..30).map(|i| if at.contains(&i) { '、' } else { 'あ' }).collect()
}

/// Without a font for Japanese the letters aren't a character wide.
fn has_font() -> bool {
    (first_line(&paragraph(&marked(&[]), Align::Left, 0, false, true), 0).1 - 10.0).abs() < 0.01
}

#[test]
fn neighbouring_punctuation_closes_up() {
    if !has_font() {
        return;
    }
    let at = |text: &str, i: usize| first_line(&paragraph(text, Align::Left, 0, false, true), i).1;
    assert!((at("あ、」ああ", 1) - 5.0).abs() < 0.01);
    assert!((at("あ「（ああ", 1) - 5.0).abs() < 0.01);
    assert!((at("あ、ああ", 1) - 10.0).abs() < 0.01);
}

#[test]
fn justified_lines_squeeze_punctuation_for_another_letter() {
    if !has_font() {
        return;
    }
    let of = |at: &[usize], align, extra, compress| first_line(&paragraph(&marked(at), align, extra, compress, true), 5);
    // Word: 2 marks give up 3.5pt each for a letter where 3pt are free, none when it's 1pt.
    let (n, adv) = of(&[5, 9], Align::Justify, 60, true);
    assert_eq!(n, 21);
    assert!((adv - 6.5).abs() < 0.05, "{adv}");
    assert_eq!(of(&[5, 9], Align::Justify, 20, true).0, 20);
    assert_eq!(of(&[5, 9], Align::Justify, 60, false).0, 20);
    assert_eq!(of(&[5, 9], Align::Left, 60, true).0, 20);
}

#[test]
fn a_mark_hangs_past_the_edge_unless_that_is_off() {
    if !has_font() {
        return;
    }
    let of = |hang| first_line(&paragraph(&marked(&[20]), Align::Justify, 40, true, hang), 5).0;
    assert_eq!(of(true), 21);
    assert_eq!(of(false), 19);
}

#[test]
fn east_asian_letters_stand_upright_in_vertical_text() {
    let doc = |dir: &str| {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.final_section).extra = Some(format!("<w:textDirection w:val=\"{dir}\"/>").into());
        let mut big = font("Arial");
        big.size = Some(40);
        let mut p = Paragraph::new("漢字Abc", Arc::new(font("Arial")));
        p.runs.push(Run { end: p.text.len() as u32 + 3, props: Arc::new(big) });
        p.text.push_str("Big");
        doc.body = vec![Block::para(p)].into();
        doc
    };
    let upright = |dir| {
        let p = lines(&doc(dir)).remove(0);
        p.layout.frags.iter().map(|f| (p.layout.shaped.styles[f.style as usize].upright, f.rise)).collect::<Vec<_>>()
    };
    let turned = upright("tbRl");
    assert_eq!(turned.iter().map(|f| f.0).collect::<Vec<_>>(), [true, false, false]);
    // The middles of small letters are at the middle of the big ones, 0.3465 em above Arial's baseline.
    assert!(turned[1].1 > 3.0 && turned[1].1 < 4.0, "{turned:?}");
    assert!(upright("btLr").iter().all(|&(up, rise)| !up && rise == 0.0));
}

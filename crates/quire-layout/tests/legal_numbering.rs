//! Legal list numbering (`w:isLgl`) and the height of empty numbered paragraphs, measured in Word.

use std::sync::Arc;

use quire_layout::*;
use quire_model::numbering::*;
use quire_model::*;

/// A list whose second level, legal or not, shows both numbers.
fn list(first: NumFormat, second: NumFormat, legal: bool) -> Numbering {
    let mut lower = Level::new(1, second, "Sect %1.%2", 0, 0);
    lower.is_legal = legal;
    Numbering {
        abstracts: vec![AbstractNum { id: 1, levels: vec![Level::new(0, first, "CH %1", 0, 0), lower], multi_level_type: None, style_link: None, num_style_link: None, source_xml: None }],
        nums: vec![Num { id: 1, abstract_id: 1, overrides: Vec::new() }],
        ..Default::default()
    }
}

fn second_label(first: NumFormat, second: NumFormat, legal: bool) -> String {
    let n = list(first, second, legal);
    let mut c = Counter::default();
    c.next(&n, NumRef { num_id: 1, level: 0 });
    c.next(&n, NumRef { num_id: 1, level: 1 }).unwrap()
}

#[test]
fn legal_numbering_keeps_leading_zeros_and_missing_numbers() {
    use NumFormat::*;
    assert_eq!(second_label(UpperRoman, DecimalZero, true), "Sect 1.01");
    assert_eq!(second_label(UpperRoman, DecimalZero, false), "Sect I.01");
    assert_eq!(second_label(LowerLetter, UpperRoman, true), "Sect 1.1");
    assert_eq!(second_label(None, UpperRoman, true), "Sect .1");
}

#[test]
fn an_empty_numbered_paragraph_is_as_tall_as_one_with_text() {
    let heights = |label: Option<u16>| {
        let mut numbering = list(NumFormat::Decimal, NumFormat::Decimal, false);
        numbering.abstracts[0].levels[0].chars.size = label;
        let para = |text| {
            let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all("Calibri"), size: Some(24), ..Default::default() }));
            p.props.line = Some(LineSpacing::Multiple(1.5));
            p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
            Block::para(p)
        };
        let d = Document { body: vec![para(""), para("a")], numbering: Arc::new(numbering), ..Default::default() };
        let l = Engine::new().layout(&d);
        let h: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].height) } else { None }).collect();
        [h[0], h[1]]
    };
    let [empty, text] = heights(None);
    assert!((empty - 21.97).abs() < 0.1 && (empty - text).abs() < 0.01, "{empty} vs {text}");
    // Proportional spacing scales a bigger label only where there's no text beside it.
    let [empty, text] = heights(Some(56));
    assert!(empty > text + 5.0, "{empty} vs {text}");
}

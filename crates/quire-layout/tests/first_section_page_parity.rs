use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn first_section_even_or_odd_start_bumps_page_number_and_parity() {
    let mut eng = Engine::new();

    // 1. First section with w:type="evenPage" and w:mirrorMargins: Word renders 1 page
    // numbered 2 (not a blank page 1), swapping left/right margins (0 / 2418 twips -> 120.9pt).
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).mirror_margins = true;
    doc.final_section = Arc::new(Section {
        start: SectionStart::EvenPage,
        page_w: 11906,
        page_h: 16838,
        margin_left: 0,
        margin_right: 2418,
        ..Section::default()
    });
    doc.body.push(Block::para(Paragraph::new("Hello", Arc::default())));
    let lay = eng.layout(&doc);
    assert_eq!(lay.pages.len(), 1);
    assert_eq!(lay.pages[0].number, 2);
    assert!((lay.pages[0].margin_left - 120.9).abs() < 0.05);
    let x = lay.pages[0]
        .items
        .iter()
        .find_map(|it| if let Item::Para(pp) = it { Some(pp.x) } else { None })
        .unwrap();
    assert!((x - 120.9).abs() < 0.05, "expected mirrored x=120.9, got {x}");

    // 2. Explicit odd pgNumType start=3 with evenPage bumps to 4 (measured in Word).
    let mut doc3 = doc.clone();
    Arc::make_mut(&mut doc3.final_section).page_num_start = Some(3);
    let lay3 = eng.layout(&doc3);
    assert_eq!(lay3.pages.len(), 1);
    assert_eq!(lay3.pages[0].number, 4);
    assert!((lay3.pages[0].margin_left - 120.9).abs() < 0.05);

    // 3. Explicit even pgNumType start=2 with oddPage bumps to 3 and uses odd margins.
    let mut doc_odd = doc.clone();
    {
        let s = Arc::make_mut(&mut doc_odd.final_section);
        s.start = SectionStart::OddPage;
        s.page_num_start = Some(2);
    }
    let lay_odd = eng.layout(&doc_odd);
    assert_eq!(lay_odd.pages.len(), 1);
    assert_eq!(lay_odd.pages[0].number, 3);
    assert!((lay_odd.pages[0].margin_left - 0.0).abs() < 0.05);

    // 4. With evenAndOddHeaders, page 1 (number 2, even) picks the even footer and mirrored
    // margins, while page 2 (number 3, odd) picks the odd/default footer at odd margins.
    let mut doc_eo = doc.clone();
    Arc::make_mut(&mut doc_eo.settings).even_and_odd_headers = true;
    {
        let hfs = Arc::make_mut(&mut doc_eo.header_footers);
        hfs.push(HeaderFooter {
            kind: HfKind::Footer,
            blocks: vec![Block::para(Paragraph::new("OddFooter", Arc::default()))],
        });
        hfs.push(HeaderFooter {
            kind: HfKind::Footer,
            blocks: vec![Block::para(Paragraph::new("EvenFooter", Arc::default()))],
        });
    }
    Arc::make_mut(&mut doc_eo.final_section).footers = HfRefs { default: Some(0), even: Some(1), first: None };
    let mut p2 = Paragraph::new("Second", Arc::default());
    p2.props.page_break_before = Some(true);
    doc_eo.body.push(Block::para(p2));
    let lay_eo = eng.layout(&doc_eo);
    assert_eq!(lay_eo.pages.len(), 2);
    assert_eq!(lay_eo.pages[0].number, 2);
    assert_eq!(lay_eo.pages[0].footer, Some(1));
    assert_eq!(lay_eo.pages[1].number, 3);
    assert_eq!(lay_eo.pages[1].footer, Some(0));
    assert!((lay_eo.pages[1].margin_left - 0.0).abs() < 0.05);
}

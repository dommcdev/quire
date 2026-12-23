//! With different odd and even pages, an even page is blank where the header or footer has no even
//! kind (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

#[test]
fn an_even_page_without_its_own_header_is_blank() {
    let headers = |even: bool| -> Vec<bool> {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).even_and_odd_headers = true;
        let hf = |t: &str| HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(Paragraph::new(t, Arc::default()))] };
        Arc::make_mut(&mut doc.header_footers).extend([hf("odd"), hf("even")]);
        Arc::make_mut(&mut doc.final_section).headers = HfRefs { default: Some(0), first: None, even: even.then_some(1) };
        doc.body = (0..3)
            .map(|_| {
                let mut p = Paragraph::new("text", Arc::default());
                p.props.page_break_before = Some(true);
                Block::para(p)
            })
            .collect();
        Engine::new().layout(&doc).pages.iter().map(|p| !p.hf_items.is_empty()).collect()
    };
    assert_eq!(headers(false), [true, false, true]);
    assert_eq!(headers(true), [true, true, true]);
}

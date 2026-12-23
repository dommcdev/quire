use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

/// Word PDF probes with PAGE fields in two single-paragraph sections. The extra
/// side is entirely blank even with a footer on both even and odd pages.
#[test]
fn facing_pages_keep_restarted_numbers_on_their_side() {
    let mut doc = Document::default();
    let para = |s: &str| Paragraph::new(s, Arc::default());
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter {
        kind: HfKind::Footer,
        blocks: vec![Block::para(para("Footer"))],
    });
    let mut eng = Engine::new();
    for (even_odd, mirror, first, restart, start, expected) in [
        (true, false, 1, 1, SectionStart::NextPage, vec![1, 2, 1]),
        (false, true, 1, 1, SectionStart::NextPage, vec![1, 2, 1]),
        (false, false, 1, 1, SectionStart::NextPage, vec![1, 1]),
        (true, false, 1, 2, SectionStart::NextPage, vec![1, 2]),
        (true, false, 1, 3, SectionStart::NextPage, vec![1, 2, 3]),
        (true, false, 2, 1, SectionStart::NextPage, vec![2, 1]),
        (true, false, 2, 2, SectionStart::NextPage, vec![2, 3, 2]),
        (true, false, 1, 1, SectionStart::EvenPage, vec![1, 2]),
        (true, false, 1, 2, SectionStart::OddPage, vec![1, 2, 3]),
        (false, false, 1, 2, SectionStart::OddPage, vec![1, 3]),
        (true, false, 1, 1, SectionStart::Continuous, vec![1]),
    ] {
        let settings = Arc::make_mut(&mut doc.settings);
        settings.even_and_odd_headers = even_odd;
        settings.mirror_margins = mirror;
        let mut a = para("A");
        a.section = Some(Arc::new(Section {
            page_num_start: Some(first),
            footers: HfRefs {
                default: Some(0),
                even: Some(0),
                first: None,
            },
            ..Default::default()
        }));
        doc.body = vec![Block::para(a), Block::para(para("B"))];
        doc.final_section = Arc::new(Section {
            start,
            page_num_start: Some(restart),
            ..Default::default()
        });
        let pages = eng.layout(&doc).pages;
        assert_eq!(
            pages.iter().map(|p| p.number).collect::<Vec<_>>(),
            expected,
            "{first} -> {restart}, {start:?}"
        );
        assert_eq!(pages.last().unwrap().footer, Some(0));
        if pages.len() == 3 {
            assert_eq!(pages[1].footer, None);
            assert!(pages[1].items.is_empty() && pages[1].hf_items.is_empty());
            assert_eq!(pages[2].section, 1);
        }
    }
}

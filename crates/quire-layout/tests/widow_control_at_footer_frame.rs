//! Before Word 2013 there's no widow or orphan control where a page number's frame reaches up from
//! the footer to the text's last line on the page (measured in Word).
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// Whether a page break leaves a line of a paragraph alone, with a frame `y` twips from the footer.
fn leaves_a_line_alone(compat: u16, y: i32) -> bool {
    let mut number = Paragraph::new("1", Arc::default());
    number.props.extra = Some(format!(r#"<w:framePr w:wrap="around" w:vAnchor="text" w:hAnchor="page" w:x="5000" w:y="{y}"/>"#).into());
    let para = |lines: usize| Block::para(Paragraph::new(&"some words ".repeat(lines * 8), Arc::default()));
    let mut doc = Document { body: (0..100).map(|i| para(5 + i % 4)).collect(), ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = compat as _;
    doc.header_footers = Arc::new(vec![HeaderFooter { kind: HfKind::Footer, blocks: vec![Block::para(number), Block::para(Paragraph::new("", Arc::default()))] }]);
    let sect = Arc::make_mut(&mut doc.final_section);
    sect.footers.default = Some(0);
    // The footer starts right below the text.
    sect.footer_dist = sect.margin_bottom - 200;
    let out = Engine::new().layout(&doc);
    out.pages.iter().flat_map(|p| &p.items).any(|i| matches!(i, Item::Para(p) if p.story == Story::Body && p.lines.len() == 1))
}

#[test]
fn lines_stay_alone_beside_a_frame_up_to_word_2010() {
    assert!(leaves_a_line_alone(14, -300));
    assert!(!leaves_a_line_alone(15, -300));
}

#[test]
fn not_with_the_frame_in_the_footer_or_far_up() {
    assert!(!leaves_a_line_alone(14, 1));
    assert!(!leaves_a_line_alone(14, -3000));
}

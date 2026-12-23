//! A paragraph whose mark is hidden (a style separator) runs into the next one in table cells and
//! headers as in the body, whatever fields it has. Each line has the spacing of the paragraph it
//! ends in, and before a table there's no space after. Measured in Word.

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn paragraph(text: &str, run_in: bool, line: f32, after: i32) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props = ParaProps { space_before: Some(0), space_after: Some(after), line: Some(LineSpacing::Multiple(line)), ..p.props };
    p.mark = Arc::new(CharProps { hidden: run_in.then_some(true), ..Default::default() });
    p
}

fn paras(layout: &quire_layout::DocLayout) -> Vec<(Vec<u32>, String, f32, f32)> {
    let page = &layout.pages[0];
    let items = page.items.iter().chain(&page.hf_items);
    items.filter_map(|i| if let Item::Para(p) = i { Some((p.path.to_vec(), p.layout.shaped.text.clone(), p.top(), p.bottom())) } else { None }).collect()
}

fn cell(blocks: Vec<Paragraph>) -> Block {
    let mut t = Table::new(1, 1, 6000, Arc::default());
    t.rows[0].cells[0].blocks = blocks.into_iter().map(Block::para).collect();
    Block::Table(Arc::new(t))
}

#[test]
fn cells_and_headers_run_paragraphs_together() {
    let mut first = paragraph("one ", true, 1.0, 0);
    first.insert_object(4, Inline::Field(Field { kind: FieldKind::Other, instr: "ADDIN X".into(), result: "x".into(), form: None }), &Arc::default());
    let blocks = vec![first, paragraph("two", false, 2.0, 0), paragraph("three", false, 1.0, 0)];
    let mut doc = Document { body: vec![cell(blocks.clone()), Block::para(paragraph("end", false, 1.0, 0))], ..Default::default() };
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks: blocks.into_iter().map(Block::para).collect() });
    Arc::make_mut(&mut doc.final_section).headers.default = Some(0);
    let layout = Engine::new().layout(&doc);
    let all = paras(&layout);
    for at in [vec![0, 0, 0], vec![]] {
        let own = |k: u32| [&at[..], &[k]].concat();
        let get = |k: u32| all.iter().find(|p| p.0 == own(k) && p.1 != "end" && !p.1.is_empty() && (at.is_empty() || p.0.len() == 4));
        let (one, three) = (get(0).unwrap(), get(2).unwrap());
        assert!(one.1.starts_with("one ") && one.1.ends_with("two"), "{:?}", one.1);
        assert!(get(1).is_none());
        // The second paragraph's double spacing.
        assert!(((one.3 - one.2) - 2.0 * (three.3 - three.2)).abs() < 0.1);
    }
    // A caret in either paragraph is in the joined line.
    let pos = |k: u32, offset| Pos { story: Story::Body, path: [0, 0, 0, k].as_slice().into(), offset };
    let (a, b) = (layout.caret(&pos(0, 0), None).unwrap(), layout.caret(&pos(1, 1), None).unwrap());
    assert!(b.1 > a.1 && (a.2 - b.2).abs() < 0.1);
}

#[test]
fn no_space_after_before_a_table() {
    let y = |run_in| {
        let doc = Document { body: vec![Block::para(paragraph("one", run_in, 1.0, 400)), cell(vec![paragraph("in", false, 1.0, 0)])], ..Default::default() };
        paras(&Engine::new().layout(&doc)).iter().find(|p| p.1 == "in").unwrap().2
    };
    assert!((y(false) - y(true) - 20.0).abs() < 0.1);
}

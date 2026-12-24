//! Fonts embedded in a document are only that document's: what's laid out after it doesn't have them.
use quire_layout::{BUNDLED, Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn the_next_document_does_not_have_the_last_ones_fonts() {
    // Carlito under another name of the same length, in both encodings of its name table.
    let mut data = BUNDLED[0].to_vec();
    for (from, to) in [("Carlito", "Quiretf")].iter().flat_map(|(a, b)| [(a.as_bytes().to_vec(), b.as_bytes().to_vec()), (a.bytes().flat_map(|c| [0, c]).collect(), b.bytes().flat_map(|c| [0, c]).collect())]) {
        let at: Vec<usize> = data.windows(from.len()).enumerate().filter(|(_, w)| *w == from).map(|(i, _)| i).collect();
        for i in at {
            data[i..i + to.len()].copy_from_slice(&to);
        }
    }
    let doc = |fonts: Vec<EmbeddedFont>| {
        let run = CharProps { fonts: Fonts::all("Quiretf"), size: Some(40), ..Default::default() };
        Document { body: vec![Block::para(Paragraph::new("wide letters", Arc::new(run)))], embedded_fonts: Arc::new(fonts), ..Default::default() }
    };
    let (without, with) = (doc(Vec::new()), doc(vec![EmbeddedFont { family: "Quiretf".into(), data: data.into() }]));
    let mut eng = Engine::new();
    let mut width = |d: &Document| eng.layout(d).pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].right) } else { None }).unwrap();
    let (before, embedded, after) = (width(&without), width(&with), width(&without));
    assert_ne!(before, embedded);
    assert_eq!(before, after);
    assert_eq!(width(&with), embedded);
}

//! A damaged embedded font can ask for glyphs it doesn't have: nothing is drawn for them, and the rest is exported.
use quire_model::*;
use std::sync::Arc;

#[test]
fn a_document_whose_font_lacks_its_glyphs_is_exported() {
    let mut data = quire_layout::BUNDLED[4].to_vec();
    let entry = |d: &[u8], tag: &[u8]| 12 + 16 * d[12..].chunks(16).position(|e| e.starts_with(tag)).unwrap();
    // Three glyphs are left, but letters still ask for the others.
    let maxp = entry(&data, b"maxp");
    let at = u32::from_be_bytes(data[maxp + 8..maxp + 12].try_into().unwrap()) as usize;
    data[at + 4..at + 6].copy_from_slice(&[0, 3]);
    let loca = entry(&data, b"loca");
    data[loca + 12..loca + 16].copy_from_slice(&16u32.to_be_bytes());
    let run = |font: &str| Arc::new(CharProps { fonts: Fonts::all(font), ..Default::default() });
    let doc = Document {
        body: vec![Block::para(Paragraph::new("letters", run("Quiretf"))), Block::para(Paragraph::new("letters", run("Carlito")))],
        embedded_fonts: Arc::new(vec![EmbeddedFont { family: "Quiretf".into(), data: data.into() }]),
        ..Default::default()
    };
    let mut eng = quire_layout::Engine::new();
    let layout = eng.layout(&doc);
    quire_pdf::export(&doc, &layout, &mut eng).unwrap();
}

//! Word finds an embedded font by the name the document gives it, which can differ from the font's own
//! first name: a Chinese font's is often a Latin one (measured in Word).
use quire_layout::{BUNDLED, Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn an_embedded_font_goes_by_the_documents_name_for_it() {
    let run = |font: &str| Arc::new(CharProps { fonts: Fonts::all(font), size: Some(40), ..Default::default() });
    let doc = |font: &str, embedded_fonts: Vec<EmbeddedFont>| Document { body: vec![Block::para(Paragraph::new("wide letters", run(font)))], embedded_fonts: Arc::new(embedded_fonts), ..Default::default() };
    let mut eng = Engine::new();
    let mut width = |d: &Document| eng.layout(d).pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].right) } else { None }).unwrap();
    // Caladea, which is wider than what an unknown font gets.
    let caladea = BUNDLED.iter().find(|b| b.windows(7).any(|w| w == b"Caladea")).unwrap();
    let font = EmbeddedFont { family: "方正仿宋_Q".into(), data: Arc::from(&caladea[..]) };
    let (without, with) = (width(&doc("方正仿宋_Q", vec![])), width(&doc("方正仿宋_Q", vec![font.clone()])));
    assert_ne!(without, with);
    // The app's fonts go by the name in the file.
    let renamed = EmbeddedFont { data: font.renamed().into(), ..font };
    assert_eq!(width(&doc("方正仿宋_Q", vec![renamed])), with);
}

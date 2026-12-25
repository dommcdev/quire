//! Word sets text in a document's embedded font only when it doesn't have a font of that name itself.
use parley::fontique::{Blob, FontInfoOverride};
use quire_layout::{BUNDLED, Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// Carlito under another name of the same length, in both encodings of its name table.
fn carlito_as(name: &str) -> EmbeddedFont {
    let mut data = BUNDLED[0].to_vec();
    let wide = |s: &str| s.bytes().flat_map(|c| [0, c]).collect::<Vec<u8>>();
    for (from, to) in [(b"Carlito".to_vec(), name.as_bytes().to_vec()), (wide("Carlito"), wide(name))] {
        let at: Vec<usize> = data.windows(from.len()).enumerate().filter(|(_, w)| *w == from).map(|(i, _)| i).collect();
        for i in at {
            data[i..i + to.len()].copy_from_slice(&to);
        }
    }
    EmbeddedFont { family: name.into(), data: data.into() }
}

/// Measured in Word (modes 11, 14 and 15) with Carlito embedded under each name: "wwwwmmmm" at 20 pt is
/// Georgia's 129.5 pt wide in Georgia, and Carlito's 121.0 (121.4 in mode 15) in a name Word doesn't know. Times New Roman,
/// Verdana, Cambria, Aptos and Comic Sans MS keep their own widths and line heights too.
#[test]
fn an_embedded_font_only_stands_in_for_one_word_lacks() {
    let mut eng = Engine::new();
    // Have this machine have Georgia, whatever its fonts: Caladea stands for it.
    let face = FontInfoOverride { family_name: Some("Georgia"), ..Default::default() };
    eng.shaper.fonts.fcx.collection.register_fonts(Blob::new(Arc::new(BUNDLED[4])), Some(face));
    let mut line = |name: &str, fonts: Vec<EmbeddedFont>| {
        let run = CharProps { fonts: Fonts::all(name), size: Some(40), ..Default::default() };
        let d = Document { body: vec![Block::para(Paragraph::new("wwwwmmmm", Arc::new(run)))], embedded_fonts: Arc::new(fonts), ..Default::default() };
        let out = eng.layout(&d);
        let line = out.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some((p.layout.lines[0].right, p.layout.lines[0].height)) } else { None }).unwrap();
        (line, eng.shaper.fonts.fcx.collection.family_by_name(name).map_or(0, |f| f.fonts().len()))
    };
    let both = || vec![carlito_as("Georgia"), carlito_as("Quiretf")];
    let (georgia, unknown) = (line("Georgia", Vec::new()), line("Quiretf", Vec::new()));
    assert_eq!(line("Georgia", both()), georgia);
    let embedded = line("Quiretf", both());
    assert_eq!((unknown.1, embedded.1), (0, 1));
    assert!((embedded.0.0 - 121.0).abs() < 0.1, "{embedded:?}");
}

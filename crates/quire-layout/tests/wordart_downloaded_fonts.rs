//! Word sets VML WordArt in a font it would have to download only when the document has text or a
//! paragraph mark in it, as bold and italic; otherwise it's in Arial. Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn chars(font: &str) -> CharProps {
    CharProps { fonts: Fonts::all(font), size: Some(72), ..Default::default() }
}

/// The outlines of WordArt in `font`, in a document that ends with paragraph `last`.
fn outlines(font: &str, last: Paragraph) -> Vec<Vec<[f32; 2]>> {
    let path = TextPath { lines: Geom::Paths(vec![(1.0, 1.0, "M 0 0 L 1 0 M 0 1 L 1 1".into(), false, true)]), fit: false, trim: false, align: Align::Center, spacing: 1.0 };
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Paths(Vec::new()),
        fill: Some(0xFF),
        line: None,
        line_w: 0.0,
        image: None,
        text: vec![Block::para(Paragraph::new("Rag", Arc::new(chars(font))))],
        insets: [0.0; 4],
        v_align: VAlign::Center,
        fit_text: true,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects { text_path: Some(Arc::new(path)), ..Default::default() },
    };
    let d = Drawing { cx: units::pt_to_emu(120.0), cy: units::pt_to_emu(60.0), anchor: None, parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "<w:pict/>".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    let doc = Document { body: vec![Block::para(p), Block::para(last)], ..Default::default() };
    let l = Engine::new().layout(&doc);
    let Some(Item::Shape { drawing, .. }) = l.pages[0].items.iter().find(|i| matches!(i, Item::Shape { .. })) else { panic!("no shape") };
    geom::part_paths(&drawing.parts[0], 120.0, 60.0).into_iter().flatten().map(|c| c.points).collect()
}

#[test]
fn wordart_alone_downloads_no_font() {
    let font = "EB Garamond";
    let arial = outlines("Arial", Paragraph::default());
    assert!(outlines(font, Paragraph::default()) == arial);
    let bold = CharProps { bold: Some(true), ..chars(font) };
    assert!(outlines(font, Paragraph::new("a", Arc::new(bold))) == arial);
    let text = outlines(font, Paragraph::new("a", Arc::new(chars(font))));
    let mark = outlines(font, Paragraph { mark: Arc::new(chars(font)), ..Default::default() });
    assert!(text == mark);
    // Those that come with Windows stay.
    assert!(outlines("Times New Roman", Paragraph::default()) != arial);
}

#[test]
fn downloaded_fonts() {
    use quire_model::fonts::downloaded;
    for f in ["Noto Sans", "Poppins", "Rockwell", "Aptos Display", "Lato"] {
        assert!(downloaded(f), "{f}");
    }
    for f in ["Arial", "Segoe Print", "Impact", "Garamond", "Sitka Text", "No Such Font"] {
        assert!(!downloaded(f), "{f}");
    }
}

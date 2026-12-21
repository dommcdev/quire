use quire_model::{Document, Rgb};
use std::sync::Arc;

#[test]
fn hidden_page_color_still_prints() {
    // Word PDF probes in compatibility modes 12, 14 and 15 all gave #FF0000
    // with displayBackgroundShape absent, explicitly off, or on.
    let mut doc = Document::default();
    let settings = Arc::make_mut(&mut doc.settings);
    settings.background = Some(Rgb(0xFF0000));
    settings.hide_background = true;
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "color.docx").unwrap();
    assert_eq!(back.settings.page_color(), None);
    assert_eq!(back.settings.print_page_color(), Some(Rgb(0xFF0000)));
}

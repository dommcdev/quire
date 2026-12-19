use quire_formats::{open, save, SaveFormat};
use quire_model::Document;

#[test]
fn imported_font_substitutions_survive_docx_conversion() {
    let mut doc = Document::default();
    doc.font_alts = vec![
        ("OpenSymbol".into(), "Segoe UI Symbol".into()),
        ("A & B".into(), "Calibri".into()),
    ]
    .into();
    let expected = doc.font_alts.clone();
    for _ in 0..2 {
        doc = open(&save(&doc, SaveFormat::Docx).unwrap(), "lists.docx").unwrap();
        assert_eq!(doc.font_alts, expected);
    }
}

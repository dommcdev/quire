use quire_model::{fonts::stand_in, ListedFont};

#[test]
fn greek_and_cyrillic_charset_override_weak_font_names() {
    // Faces embedded by Word in the probe PDFs, including a run in a table.
    let face = |name: &str, charset, roman| {
        stand_in(
            name,
            Some(&ListedFont {
                name: name.into(),
                charset,
                roman,
            }),
        )
    };
    for charset in [0xA1, 0xCC] {
        assert_eq!(face("TimesNewRomanPSMT", charset, false), "Calibri");
        assert_eq!(face("Times Bar", charset, true), "Cambria");
        assert_eq!(face("Arial Foo", charset, false), "Arial");
    }
    assert_eq!(face("Times New Roman CYR", 0xCC, false), "Times New Roman");
    assert_eq!(face("Helvetica Foo", 0xCC, false), "Arial");
    assert_eq!(face("Helvetica Foo", 0xA1, false), "Calibri");
    for charset in [0, 0xA2, 0xBA, 0xEE] {
        assert_eq!(face("Times Foo", charset, false), "Times New Roman");
    }
}

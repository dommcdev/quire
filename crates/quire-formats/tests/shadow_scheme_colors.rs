use quire_model::Story;
use std::io::{Cursor, Write};

#[test]
fn drawingml_scheme_colors_keep_the_text_shadow() {
    // Word spaces 20pt Calibri baselines 39.12pt apart with this shadow,
    // whether the colour is explicit RGB or a scheme colour (modes 11, 14, 15).
    let colors = [
        ("dk1", 0),
        ("lt1", 1),
        ("dk2", 2),
        ("lt2", 3),
        ("hlink", 10),
        ("folHlink", 11),
    ];
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"><w:body>"#).unwrap();
    for (name, _) in colors {
        write!(
            zip,
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Calibri"/><w:sz w:val="40"/>
            <w14:shadow w14:blurRad="38100" w14:dist="19050" w14:dir="2700000">
            <w14:schemeClr w14:val="{name}"/></w14:shadow></w:rPr><w:t>Sample</w:t></w:r></w:p>"#
        )
        .unwrap();
    }
    write!(zip, "</w:body></w:document>").unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    for (i, (name, slot)) in colors.into_iter().enumerate() {
        let props = &doc.para(Story::Body, &[i as u32]).unwrap().runs[0].props;
        let shadow = props.text_cast.as_ref().expect(name);
        assert_eq!(shadow.color >> 8, doc.theme.colors[slot].0);
        assert_eq!(shadow.blur, 3.0);
    }
}

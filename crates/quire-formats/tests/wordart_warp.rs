//! A text box's WordArt warp and its adjust values; and Word's own character defaults, of a file
//! without `w:docDefaults`, have kerning on (measured in Word).
use std::io::{Cursor, Write};

use quire_model::{Inline, Story};

fn open(defaults: &str) -> quire_model::Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let ns = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape""#;
    let shape = r#"<w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/><wp:docPr id="1" name="a"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="635000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></wps:spPr><wps:txbx><w:txbxContent><w:p><w:r><w:t>x</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr><a:prstTxWarp prst="textTriangle"><a:avLst><a:gd name="adj" fmla="val 20000"/></a:avLst></a:prstTxWarp></wps:bodyPr></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing>"#;
    for (name, xml) in [
        ("word/document.xml", format!("<w:document {ns}><w:body><w:p><w:r>{shape}</w:r></w:p></w:body></w:document>")),
        ("word/styles.xml", format!("<w:styles {ns}>{defaults}</w:styles>")),
        ("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#.into()),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

#[test]
fn warp_and_adjust_values_are_read() {
    let d = open("");
    let Inline::Shape(s) = &d.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("no shape") };
    assert_eq!(s.parts[0].warp.as_deref(), Some("textTriangle"));
    assert_eq!(s.parts[0].effects.warp_adj, [("adj".into(), 20_000)]);
}

#[test]
fn words_own_defaults_kern() {
    assert!(open("").styles.default_chars.kern.is_some_and(|k| k > 0));
    let set = "<w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault></w:docDefaults>";
    assert_eq!(open(set).styles.default_chars.kern, None);
}

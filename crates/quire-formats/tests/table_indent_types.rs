//! A table's indent that isn't a length (`w:tblInd` of type `auto`, `nil` or `pct`) has it start at
//! the margin, not a cell's margin before it (measured in Word).
use quire_model::{Block, Document};
use std::io::{Cursor, Write};

const STYLES: &str = r#"<w:styles><w:style w:type="table" w:default="1" w:styleId="T"><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style></w:styles>"#;

fn open(ind: &str) -> Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let document = format!(r#"<w:document><w:body><w:tbl><w:tblPr>{ind}</w:tblPr><w:tblGrid><w:gridCol w:w="4500"/></w:tblGrid><w:tr><w:tc><w:p><w:r><w:t>Text</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/></w:body></w:document>"#);
    let rels = r#"<Relationships><Relationship Id="s" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
    let types = r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#;
    for (name, xml) in [("[Content_Types].xml", types), ("word/document.xml", &document), ("word/styles.xml", STYLES), ("word/_rels/document.xml.rels", rels)] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

fn indent(d: &Document) -> (Option<i32>, bool) {
    let Some(Block::Table(t)) = d.body.first() else { panic!() };
    (t.props.indent, t.props.no_indent)
}

#[test]
fn only_lengths_indent() {
    for (ind, word) in [
        (r#"<w:tblInd w:w="500" w:type="dxa"/>"#, (Some(500), false)),
        (r#"<w:tblInd w:w="500"/>"#, (Some(500), false)),
        (r#"<w:tblInd w:w="500" w:type="auto"/>"#, (None, true)),
        (r#"<w:tblInd w:w="0" w:type="nil"/>"#, (None, true)),
        (r#"<w:tblInd w:w="500" w:type="pct"/>"#, (None, true)),
        ("", (None, false)),
    ] {
        let d = open(ind);
        assert_eq!(indent(&d), word, "{ind}");
        let saved = quire_formats::save(&d, quire_formats::SaveFormat::Docx).unwrap();
        assert_eq!(indent(&quire_formats::open(&saved, "a.docx").unwrap()), word, "{ind} saved");
    }
}

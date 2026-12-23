use quire_model::{Inline, Story};
use std::io::{Cursor, Write};

#[test]
fn slanted_wordart_keeps_explicit_lines() {
    // Word fits three separate rows into the 60 x 91.5 pt envelope,
    // with identical output at 12 and 72 pt.
    let xml =
        br##"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">
        <w:body><w:p><w:r><w:pict>
        <v:shapetype id="_x0000_t172" o:spt="172" adj="12000"/>
        <v:shape type="#_x0000_t172" style="width:60pt;height:91.5pt">
        <v:textpath style="font-family:Arial;font-size:12pt" trim="t" fitpath="t"
            string="AAA&#xA;BBB&#xA;CCC"/></v:shape></w:pict></w:r></w:p></w:body></w:document>"##;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(xml).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "slant.docx").unwrap();
    let Inline::Shape(sh) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else {
        panic!()
    };
    let lines: Vec<_> = sh.parts[0]
        .text
        .iter()
        .flat_map(|b| b.as_para().unwrap().text.split('\n'))
        .collect();
    assert_eq!(lines, ["AAA", "BBB", "CCC"]);
}

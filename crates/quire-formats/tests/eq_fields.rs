//! `EQ` fields keep their instruction's formatting, in DOCX and DOC.
use std::io::{Cursor, Write};

use quire_model::*;

fn eq(doc: &Document) -> &EqField {
    let p = doc.body[0].as_para().unwrap();
    assert_eq!(p.text, format!("A{OBJ}B"));
    let Inline::Eq(eq) = &p.objects[0] else { panic!("{:?}", p.objects) };
    eq
}

#[test]
fn docx() {
    let run = |sz: u32, xml: &str| format!(r#"<w:r><w:rPr><w:sz w:val="{sz}"/></w:rPr>{xml}</w:r>"#);
    let code = |sz, t: &str| run(sz, &format!(r#"<w:instrText xml:space="preserve">{t}</w:instrText>"#));
    let ch = |t: &str| run(40, &format!(r#"<w:fldChar w:fldCharType="{t}"/>"#));
    for result in ["", "separate"] {
        let result = if result.is_empty() { String::new() } else { ch(result) + &run(40, "<w:t>old</w:t>") };
        let body = [run(40, "<w:t>A</w:t>"), ch("begin"), code(40, r"eq \o(\s\up 12("), code(20, "x "), code(40, "),y)"), result, ch("end"), run(40, "<w:t>B</w:t>")].concat();
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, xml) in [
            ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
            ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()),
            ("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p>{body}</w:p></w:body></w:document>"#)),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(xml.as_bytes()).unwrap();
        }
        let doc = quire_formats::docx::read(&zip.finish().unwrap().into_inner()).unwrap();
        let saved = quire_formats::docx::write(&doc).unwrap();
        for doc in [&doc, &quire_formats::docx::read(&saved).unwrap()] {
            let code = &eq(doc).code;
            assert_eq!(code.text, r"eq \o(\s\up 12(x ),y)");
            let sizes: Vec<_> = code.runs.iter().map(|r| r.props.size).collect();
            assert_eq!(sizes, [Some(40), Some(20), Some(40)]);
            assert_eq!(eq(doc).plain_text(), "x y");
        }
    }
}

#[test]
fn doc() {
    let text = b"A\x13 EQ \\o(a,b)\x15B\r";
    let end = 2048 + text.len() as u32;
    let table = [2048u32, end, 5].map(u32::to_le_bytes).concat();
    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, text.len() as u16), (0x9A + 13 * 8 + 4, 12)] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(text);
    word.resize(3072, 0);
    let page = &mut word[2560..];
    page[..8].copy_from_slice(&table[..8]);
    page[8] = 16;
    page[33] = 1;
    page[511] = 1;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "eq.doc").unwrap();
    assert_eq!(eq(&doc).code.text, r" EQ \o(a,b)");
}

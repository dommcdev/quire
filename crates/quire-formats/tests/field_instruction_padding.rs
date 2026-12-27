use quire_formats::docx;
use quire_model::{Document, Editor, Inline, Pos, Story};
use std::io::{Cursor, Write};

fn source() -> Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p>"#).unwrap();
    for instr in [
        "  SEQ Figure  ",
        "SEQ Figure",
        " SEQ Figure ",
        "\tSEQ Figure   ",
    ] {
        write!(zip, r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve">{instr}</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#).unwrap();
    }
    write!(zip, "</w:p></w:body></w:document>").unwrap();
    docx::read(&zip.finish().unwrap().into_inner()).unwrap()
}

fn reopen(doc: &Document) -> Document {
    docx::read(&docx::write(doc).unwrap()).unwrap()
}

fn instructions(doc: &Document) -> Vec<String> {
    let pkg = docx::Package::from_document(doc).unwrap();
    let xml = std::str::from_utf8(pkg.raw(&pkg.main).unwrap()).unwrap();
    xml.split(r#"<w:instrText xml:space="preserve">"#)
        .skip(1)
        .map(|s| s.split_once("</w:instrText>").unwrap().0.to_owned())
        .collect()
}

#[test]
fn duplicate_commands_keep_distinct_padding_after_typing_and_resaving() {
    let mut ed = Editor::new(source());
    let before = instructions(&ed.doc);
    assert_eq!(before.len(), 4);
    ed.move_to(Pos::body(&[0], 0), false);
    ed.type_text("Caption: ");
    let doc = reopen(&reopen(&ed.doc));
    assert!(doc
        .para(Story::Body, &[0])
        .unwrap()
        .text
        .starts_with("Caption: "));
    assert_eq!(instructions(&doc), before);
}

#[test]
fn replacing_one_instruction_and_another_result_saves_both_edits() {
    let mut doc = source();
    let p = doc.para_mut(Story::Body, &[0]).unwrap();
    let Inline::Field(first) = &mut p.objects[0] else {
        panic!()
    };
    assert_eq!(&*first.instr, "SEQ Figure");
    first.instr = "SEQ Tables".into();
    let Inline::Field(last) = &mut p.objects[3] else {
        panic!()
    };
    last.result = "42".into();
    let doc = reopen(&doc);
    assert_eq!(
        instructions(&doc),
        [
            " SEQ Tables ",
            "SEQ Figure",
            " SEQ Figure ",
            "\tSEQ Figure   "
        ]
    );
    let p = doc.para(Story::Body, &[0]).unwrap();
    assert!(matches!(&p.objects[3], Inline::Field(f) if &*f.result == "42"));
}

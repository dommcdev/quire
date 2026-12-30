//! Common edits change nothing beside what they're for.

use std::sync::Arc;

use quire_formats::docx;
use quire_model::*;

fn file(body: &str, header: &str) -> Vec<u8> {
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let ns = format!(r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{rel}""#);
    let kind = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let parts = [
        ("[Content_Types].xml", format!(r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="{kind}.document.main+xml"/><Override PartName="/word/header1.xml" ContentType="{kind}.header+xml"/></Types>"#)),
        ("_rels/.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="{rel}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/_rels/document.xml.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="h" Type="{rel}/header" Target="header1.xml"/></Relationships>"#)),
        ("word/document.xml", format!(r#"<w:document {ns}><w:body>{body}<w:sectPr><w:headerReference w:type="default" r:id="h"/></w:sectPr></w:body></w:document>"#)),
        ("word/header1.xml", format!("<w:hdr {ns}>{header}</w:hdr>")),
    ];
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, xml) in parts {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut z, xml.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

/// The body and the header after `edit`, saved.
fn edited(body: &str, header: &str, edit: impl Fn(&mut Editor, Story)) -> [String; 2] {
    let mut e = Editor::new(docx::read(&file(body, header)).unwrap());
    for s in e.doc.stories() {
        e.sel = Selection { anchor: e.doc.story_start(s), focus: e.doc.story_end(s) };
        edit(&mut e, s);
    }
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(docx::write(&e.doc).unwrap())).unwrap();
    ["document", "header"].map(|part| {
        let name = z.file_names().find(|n| n.starts_with(&format!("word/{part}"))).unwrap().to_owned();
        std::io::read_to_string(z.by_name(&name).unwrap()).unwrap()
    })
}

#[test]
fn symbols_keep_their_font() {
    let body = r#"<w:p><w:r><w:t>a</w:t><w:sym w:font="Wingdings" w:char="F0FC"/><w:sym w:font="Symbol" w:char="F061"/></w:r><w:r><w:rPr><w:rFonts w:ascii="Symbol" w:hAnsi="Symbol"/></w:rPr><w:t>&#xF0B7;</w:t></w:r></w:p>"#;
    let edits: [fn(&mut Editor, Story); 3] = [|e, _| e.set_font("Georgia", (false, false)), |e, _| e.clear_formatting(), |e, _| e.toggle_bold()];
    for (i, edit) in edits.into_iter().enumerate() {
        let [xml, _] = edited(body, "<w:p/>", edit);
        assert!(xml.contains(r#"<w:sym w:font="Wingdings" w:char="F0FC"/>"#) && xml.contains(r#"<w:sym w:font="Symbol" w:char="F061"/>"#), "{xml}");
        // One typed as text in a symbol font is only written as a symbol once its text has another font.
        assert_eq!(xml.contains(r#"<w:sym w:font="Symbol" w:char="F0B7"/>"#), i < 2, "{xml}");
        assert_eq!(xml.contains('\u{F0B7}'), i == 2, "{xml}");
    }
}

#[test]
fn headers_keep_fields_and_last_bookmarks() {
    let header = r#"<w:p><w:bookmarkStart w:id="1" w:name="b"/><w:r><w:fldChar w:fldCharType="begin" w:fldLock="1"/></w:r><w:r><w:instrText>PAGE  </w:instrText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p><w:bookmarkEnd w:id="1"/>"#;
    let [_, xml] = edited("<w:p/>", header, |e, _| e.set_align(Align::Center));
    assert!(xml.contains(r#"w:val="center""#) && xml.contains(r#"w:fldLock="1""#) && xml.contains(">PAGE  <") && !xml.contains("separate") && xml.contains("<w:bookmarkEnd"), "{xml}");
}

/// Measured in Word: Delete keeps the second paragraph's mark, Backspace the first's.
#[test]
fn joined_paragraphs_keep_a_mark_and_their_controls() {
    let para = |color: &str, text: &str| format!(r#"<w:p><w:pPr><w:rPr><w:color w:val="{color}"/></w:rPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#);
    let control = |tag: &str, content: String| format!(r#"<w:sdt><w:sdtPr><w:tag w:val="{tag}"/></w:sdtPr><w:sdtContent>{content}</w:sdtContent></w:sdt>"#);
    let body = control("one", para("111111", "aa")) + &control("two", para("222222", "bb") + &para("333333", "cc"));
    let at = |i: u32, offset: u32| Selection::caret(Pos { story: Story::Body, path: Path::from(&[i][..]), offset });
    let joins: [(&dyn Fn(&mut Editor), &str); 3] = [
        (&|e| { e.sel = at(0, 2); e.delete_forward(false) }, "222222"),
        (&|e| { e.sel = at(1, 0); e.backspace(false) }, "111111"),
        (&|e| { e.sel = Selection { anchor: at(0, 1).focus, focus: at(2, 1).focus }; e.delete_forward(false) }, "333333"),
    ];
    for (join, mark) in joins {
        let [xml, _] = edited(&body, "<w:p/>", |e, s| if s == Story::Body { join(e) });
        assert_eq!(xml.matches("<w:sdt>").count(), 2, "{xml}");
        assert!(docx::read(&file(&xml[xml.find("<w:body>").unwrap() + 8..xml.find("<w:sectPr").unwrap()], "<w:p/>")).is_ok(), "{xml}");
        assert_eq!(&xml[xml.find("<w:color w:val=").unwrap() + 16..][..6], mark, "{xml}");
    }
}

/// Splitting a paragraph and joining it again gives back its mark.
#[test]
fn a_rejoined_paragraph_keeps_its_mark() {
    let mut p = Paragraph::new("abcd", Arc::default());
    p.mark = Arc::new(CharProps { bold: Some(true), ..Default::default() });
    let mut e = Editor::new(Document { body: vec![Block::para(p.clone())], ..Default::default() });
    e.move_to(Pos::body(&[0], 2), false);
    e.enter();
    e.move_to(Pos::body(&[0], 2), false);
    e.delete_forward(false);
    assert_eq!(e.doc.para(Story::Body, &[0]).unwrap().mark, p.mark);
}

/// The values here aren't the theme's, and stay too.
#[test]
fn theme_colours_and_fonts_last_until_others_are_picked() {
    let color = r#"<w:color w:val="112233" w:themeColor="accent1" w:themeTint="99"/>"#;
    let shading = r#"<w:shd w:val="clear" w:color="auto" w:fill="223344" w:themeFill="accent2"/>"#;
    let border = r#"w:color="445566" w:themeColor="text2"/>"#;
    let latin = r#"w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi""#;
    let run = format!(r#"<w:r><w:rPr><w:rFonts {latin} w:eastAsiaTheme="minorEastAsia" w:cstheme="minorBidi"/>{color}{shading}</w:rPr><w:t>a</w:t></w:r>"#);
    let body = format!(r#"<w:tbl><w:tblPr>{shading}<w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" {border}</w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="900"/></w:tblGrid><w:tr><w:tc><w:tcPr>{shading}</w:tcPr><w:p>{run}</w:p></w:tc></w:tr></w:tbl><w:p>{run}</w:p>"#);
    let keeps = |edit: &dyn Fn(&mut Editor)| {
        let [xml, _] = edited(&body, "<w:p/>", |e, s| if s == Story::Body { edit(e) });
        assert!(xml.contains(border) && xml.matches(shading).count() == 4 && xml.contains(r#"w:eastAsiaTheme="minorEastAsia""#), "{xml}");
        [color, latin].map(|x| xml.matches(x).count())
    };
    assert_eq!(keeps(&|e| e.toggle_bold()), [2, 2]);
    assert_eq!(keeps(&|e| e.set_color(Some(Rgb(0xFF0000)))), [0, 2]);
    assert_eq!(keeps(&|e| e.set_font("Georgia", (false, false))), [2, 0]);
}

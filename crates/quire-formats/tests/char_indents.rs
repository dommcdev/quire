//! Indents in characters: how wide one is, what goes before what, and that they survive saving
//! (measured in Word); and line numbers by 0, which are off.
use quire_model::{Block, Document, ParaProps, Pos};
use std::io::{Cursor, Write};

const STYLES: &str = r#"<w:styles><w:style w:type="paragraph" w:default="1" w:styleId="N"><w:rPr><w:sz w:val="24"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="A"><w:basedOn w:val="N"/><w:pPr><w:ind w:left="2880" w:rightChars="200" w:hangingChars="100" w:firstLineChars="200"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="B"><w:basedOn w:val="A"/><w:pPr><w:ind w:rightChars="0"/></w:pPr></w:style></w:styles>"#;

fn open(body: &str) -> Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let document = format!("<w:document><w:body>{body}</w:body></w:document>");
    let rels = r#"<Relationships><Relationship Id="s" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
    let types = r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#;
    for (name, xml) in [("[Content_Types].xml", types), ("word/document.xml", &document), ("word/styles.xml", STYLES), ("word/_rels/document.xml.rels", rels)] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

fn para(style: &str, ind: &str) -> Document {
    open(&format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/><w:ind {ind}/></w:pPr><w:r><w:t>Text</w:t></w:r></w:p>"#))
}

/// The left, first line and right indents, with 240 twips to a character of the default style
/// and 360 to one of the paragraph's own.
fn indents(d: &Document) -> [i32; 3] {
    let Block::Para(p) = &d.body[0] else { panic!() };
    let mut r: ParaProps = d.styles.resolve_para(&p.props, &d.numbering);
    r.resolve_char_indents(240.0, 360.0);
    [r.indent_left, r.indent_first, r.indent_right].map(|i| i.unwrap_or(0))
}

#[test]
fn characters_go_before_twips() {
    for (ind, word) in [
        (r#"w:left="1000" w:leftChars="300""#, [720, 0, 0]),
        (r#"w:left="1000" w:leftChars="0""#, [1000, 0, 0]),
        (r#"w:leftChars="100" w:hanging="400""#, [640, -400, 0]),
        (r#"w:left="2000" w:hangingChars="200""#, [720, -720, 0]),
        (r#"w:left="2000" w:firstLine="50" w:firstLineChars="200""#, [2000, 720, 0]),
        (r#"w:right="1000" w:rightChars="300""#, [0, 0, 720]),
    ] {
        assert_eq!(indents(&para("N", ind)), word, "{ind}");
    }
}

#[test]
fn a_styles_characters_are_inherited_and_turned_off() {
    assert_eq!(indents(&para("A", "")), [360, -360, 480]);
    // Twips alone don't turn characters off.
    assert_eq!(indents(&para("A", r#"w:left="500" w:right="500""#)), [360, -360, 480]);
    assert_eq!(indents(&para("B", ""))[2], 0);
    // In a style the number of characters is also one of twips.
    assert_eq!(indents(&para("A", r#"w:hangingChars="0" w:rightChars="0""#)), [2880, -100, 200]);
}

#[test]
fn saving_keeps_them() {
    let d = para("A", r#"w:left="500" w:leftChars="300" w:rightChars="0" w:hangingChars="150""#);
    let saved = quire_formats::open(&quire_formats::save(&d, quire_formats::SaveFormat::Docx).unwrap(), "a.docx").unwrap();
    assert_eq!(indents(&saved), indents(&d));
    let (Block::Para(a), Block::Para(b)) = (&saved.body[0], &d.body[0]) else { panic!() };
    assert_eq!(a.props, b.props);
}

#[test]
fn indents_that_are_set_go_first() {
    let mut d = para("A", "");
    let at = Pos::body(&[0], 0);
    d.format_paras(&at, &at, &|p| p.indent_left = Some(100));
    assert_eq!(indents(&d)[0], 100);
    assert_eq!(indents(&d)[2], 480);
}

#[test]
fn lines_numbered_by_0_have_no_numbers() {
    let by = |n: &str| open(&format!(r#"<w:p/><w:sectPr><w:lnNumType w:countBy="{n}" w:distance="360"/></w:sectPr>"#)).final_section.line_numbers.is_some();
    assert!(by("1") && !by("0") && !by("-1"));
}

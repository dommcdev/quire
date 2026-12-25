use quire_model::{Block, Inline};
use std::io::{Cursor, Write};

#[test]
fn only_floating_vml_pictures_show_their_stroke() {
    // Word prints a 0.75pt black rectangle by default, and honors an explicit 6pt red one.
    let picture = |style: &str, stroke: &str| format!(r#"<w:r><w:pict><v:shape o:spt="75" style="{style}width:50pt;height:50pt" stroked="t" {stroke}><v:imagedata r:id="rId1"/></v:shape></w:pict></w:r>"#);
    let float = "position:absolute;";
    let body = [picture("", ""), picture(float, ""), picture(float, r#"strokecolor="red" strokeweight="6pt""#)].concat();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, "<w:document><w:body><w:p>{body}</w:p></w:body></w:document>").unwrap();
    zip.start_file("word/_rels/document.xml.rels", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(br#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/a.png"/></Relationships>"#).unwrap();
    zip.start_file("word/media/a.png", zip::write::SimpleFileOptions::default()).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "border.docx").unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!() };
    let outlines: Vec<_> = p.objects.iter().map(|o| {
        let Inline::Image(img) = o else { panic!() };
        img.adjust.outline.map(|line| (line.width, line.color))
    }).collect();
    assert_eq!(outlines, [None, Some((0.75, 0x000000ff)), Some((6.0, 0xff0000ff))]);
}

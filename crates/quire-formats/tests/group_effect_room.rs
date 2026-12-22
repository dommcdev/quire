//! Word works out the room round an in-line group with text in it from its outlines, whatever
//! `wp:effectExtent` says. Without text the file's is kept.

use std::io::{Cursor, Write};

use quire_model::{Inline, Story};

fn pad(line: &str, text: &str, mode: &str) -> [f32; 4] {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut put = |name: &str, xml: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    put("word/document.xml", format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><w:body><w:p><w:r><w:drawing><wp:inline>
        <wp:extent cx="1733040" cy="1123200"/><wp:effectExtent l="114300" t="50800" r="127000" b="76200"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><wpg:wgp>
        <wpg:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1733040" cy="1123200"/><a:chOff x="0" y="0"/><a:chExt cx="1733040" cy="1123200"/></a:xfrm></wpg:grpSpPr>
        <wps:wsp><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1733040" cy="1123200"/></a:xfrm><a:prstGeom prst="rect"/>{line}</wps:spPr>{text}<wps:bodyPr/></wps:wsp>
        </wpg:wgp></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#
    ));
    put("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="s" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/></Relationships>"#.into());
    put("word/settings.xml", format!(r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{mode}"/></w:compat></w:settings>"#));
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(d) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("a shape") };
    d.pad.map(|v| (v * 10.0).round() / 10.0)
}

#[test]
fn groups_with_text_get_room_for_their_outlines_only() {
    let text = "<wps:txbx><w:txbxContent><w:p><w:r><w:t>Hello</w:t></w:r></w:p></w:txbxContent></wps:txbx>";
    let line = |pt: u32| format!(r#"<a:ln w="{}"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln>"#, pt * 12_700);
    assert_eq!(pad("", "", "15"), [9.0, 4.0, 10.0, 6.0]);
    assert_eq!(pad("", text, "15"), [0.0; 4]);
    assert_eq!(pad(&line(1), text, "15"), [0.0, 0.0, 1.5, 1.6]);
    assert_eq!(pad(&line(3), text, "15"), [1.5, 1.5, 1.5, 1.6]);
    assert_eq!(pad(&line(1), text, "12"), [0.0, 0.0, 0.0, 0.1]);
}

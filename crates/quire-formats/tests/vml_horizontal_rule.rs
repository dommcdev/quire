use quire_model::{Align, Block, HorizontalRule, Inline};
use std::io::{Cursor, Write};

fn rule(attrs: &str) -> (Option<HorizontalRule>, i64) {
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">
        <w:body><w:p><w:r><w:pict><v:rect {attrs}/></w:pict></w:r></w:p></w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    let doc = quire_formats::docx::read(&zip.finish().unwrap().into_inner()).unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!() };
    let Inline::Shape(d) = &p.objects[0] else { panic!("no shape") };
    (d.rule(), d.cy as i64)
}

#[test]
fn reads_horizontal_rules() {
    let r = |share, align, shaded| Some(HorizontalRule { share, align, shaded });
    assert_eq!(rule(r#"style="width:0;height:1.5pt" o:hralign="center" o:hrstd="t" o:hr="t""#), (r(Some(1.0), Align::Center, true), 19_050));
    assert_eq!(rule(r#"style="width:0;height:1.5pt" o:hrpct="250" o:hrstd="t" o:hrnoshade="t" o:hr="t""#), (r(Some(0.25), Align::Left, false), 19_050));
    // Its own width, and Word's height for one without.
    assert_eq!(rule(r#"style="width:90pt" o:hrpct="0" o:hr="t""#), (r(None, Align::Left, false), 635_000));
    assert_eq!(rule(r#"style="width:90pt;height:1.5pt""#), (None, 19_050));
}

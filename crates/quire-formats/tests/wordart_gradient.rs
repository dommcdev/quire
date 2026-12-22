use quire_model::{Inline, Story};
use std::io::{Cursor, Write};

#[test]
fn wordart_focus_places_second_color_at_mid_height() {
    // Word's 50% focus: teal at both edges, lime at the centre of the text box.
    let xml =
        br##"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:v="urn:schemas-microsoft-com:vml">
        <w:body><w:p><w:r><w:pict><v:shape style="width:120pt;height:90pt" fillcolor="#099">
        <v:fill type="gradient" color2="lime" focus="50%"/>
        <v:textpath string="Sample"/></v:shape></w:pict></w:r></w:p></w:body></w:document>"##;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(xml).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "gradient.docx").unwrap();
    let Inline::Shape(sh) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else {
        panic!()
    };
    let effects = &sh.parts[0].effects;
    assert!(effects.gradient.is_none());
    let g = effects.text_gradient.as_ref().unwrap();
    assert_eq!(g.angle, -90.0);
    assert_eq!(
        g.stops,
        [(0.0, 0x009999ff), (0.5, 0x00ff00ff), (1.0, 0x009999ff)]
    );
}

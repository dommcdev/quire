use quire_model::{Geom, Inline, Story};
use std::io::{Cursor, Write};

#[test]
fn explicit_vml_path_overrides_preset() {
    // Word's 151.55 x 129.05 pt star, reduced to the first three edges.
    let xml =
        br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">
        <w:body><w:p><w:r><w:pict>
        <v:shape o:spt="1" style="width:151.55pt;height:129.05pt" coordsize="1924685,1638935"
            path="m2,626016r735166,4l962343,r227174,626020xe"/>
        </w:pict></w:r></w:p></w:body></w:document>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(xml).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "shape.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(sh) = &p.objects[0] else {
        panic!("expected shape")
    };
    let Geom::Paths(paths) = &sh.parts[0].geom else {
        panic!("expected custom geometry")
    };
    let (w, h, d, _, _) = &paths[0];
    assert_eq!((*w, *h), (1924685., 1638935.));
    assert_eq!(
        &**d,
        "M2 626016 L735168 626020 L962343 0 L1189517 626020 Z "
    );
}

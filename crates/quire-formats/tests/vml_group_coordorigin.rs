use quire_model::{Inline, Story};
use std::io::{Cursor, Write};

fn open_docx(body: &str) -> quire_model::Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default();
    let doc_xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">
        <w:body>{body}<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>"#
    );
    zip.start_file("word/document.xml", opt).unwrap();
    zip.write_all(doc_xml.as_bytes()).unwrap();
    quire_formats::open(&zip.finish().unwrap().into_inner(), "vml_group.docx").unwrap()
}

#[test]
fn vml_group_omitted_coordorigin_axis_and_autofit_flag() {
    // Omitted X (`coordorigin=",1440"`) defaults X to 0 while keeping Y = 1440 (Word).
    let doc = open_docx(
        r#"<w:p><w:r><w:pict>
            <v:group style="position:absolute;width:612pt;height:9in" coordorigin=",1440" coordsize="12240,12960">
                <v:rect style="position:absolute;left:1800;top:1440;width:4000;height:2000">
                    <v:textbox style="mso-fit-shape-to-text:t"><w:txbxContent><w:p><w:r><w:t>A</w:t></w:r></w:p></w:txbxContent></v:textbox>
                </v:rect>
                <v:rect style="position:absolute;left:1800;top:4000;width:4000;height:2000">
                    <v:textbox><w:txbxContent><w:p><w:r><w:t>B</w:t></w:r></w:p></w:txbxContent></v:textbox>
                </v:rect>
            </v:group>
        </w:pict></w:r></w:p>"#,
    );
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(sh) = &p.objects[0] else { panic!("expected shape") };
    assert_eq!(sh.parts.len(), 2);
    assert!((sh.parts[0].rect[0] - 1800.0 / 12240.0).abs() < 1e-4);
    assert!(sh.parts[0].rect[1].abs() < 1e-4, "expected y=0 for top=1440, coordorigin=',1440', got {}", sh.parts[0].rect[1]);
    assert!(sh.parts[0].effects.auto_fit_height);
    assert!(!sh.parts[1].effects.auto_fit_height);

    // Omitted Y (`coordorigin="1440,"`) defaults Y to 0 while keeping X = 1440 (Word).
    let doc_trail = open_docx(
        r#"<w:p><w:r><w:pict>
            <v:group style="position:absolute;width:400pt;height:300pt" coordorigin="1440," coordsize="8000,6000">
                <v:rect style="position:absolute;left:1440;top:0;width:2000;height:1000"/>
            </v:group>
        </w:pict></w:r></w:p>"#,
    );
    let p = doc_trail.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(sh) = &p.objects[0] else { panic!("expected shape") };
    assert!(sh.parts[0].rect[0].abs() < 1e-4, "expected x=0 for left=1440, coordorigin='1440,', got {}", sh.parts[0].rect[0]);
    assert!(sh.parts[0].rect[1].abs() < 1e-4);
}

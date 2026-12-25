use quire_model::{Block, Inline};
use std::io::{Cursor, Write};

#[test]
fn picture_color_change_matches_word() {
    // Word modes 11, 14 and 15, both in a paragraph and in a table.
    for (attr, expected) in [
        (
            "",
            [0, 255, 0, 128, 0, 255, 0, 128, 2, 0, 0, 255, 0, 0, 0, 128],
        ),
        (
            r#" useA="0""#,
            [0, 255, 0, 255, 1, 0, 0, 255, 2, 0, 0, 255, 0, 255, 0, 128],
        ),
    ] {
        let xml = format!(
            r#"<w:document><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="762000" cy="508000"/>
            <a:graphic><a:graphicData><pic:pic><pic:blipFill><a:blip r:embed="rId1">
              <a:clrChange{attr}><a:clrFrom><a:srgbClr val="000000"/></a:clrFrom>
              <a:clrTo><a:srgbClr val="00FF00"><a:alpha val="50000"/></a:srgbClr></a:clrTo></a:clrChange>
            </a:blip></pic:blipFill><pic:spPr/></pic:pic></a:graphicData></a:graphic>
            </wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#
        );
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in [
            (
                "[Content_Types].xml",
                r#"<Types><Default Extension="png" ContentType="image/png"/></Types>"#,
            ),
            (
                "word/_rels/document.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/></Relationships>"#,
            ),
            ("word/document.xml", xml.as_str()),
            ("word/media/image1.png", ""),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data.as_bytes()).unwrap();
        }
        let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "p.docx").unwrap();
        let Block::Para(p) = &doc.body[0] else {
            panic!()
        };
        let Inline::Image(img) = &p.objects[0] else {
            panic!()
        };
        let mut pixels = [0, 0, 0, 255, 1, 0, 0, 255, 2, 0, 0, 255, 0, 0, 0, 128];
        assert!(img.adjust.recolors());
        img.adjust.apply(&mut pixels, false);
        assert_eq!(pixels, expected);
    }
}

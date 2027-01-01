//! Word keeps text and cell edges clear of a floating VML shape's outline: the half outside its box,
//! up to whole pixels of 0.75pt from its top left corner.

use std::io::{Cursor, Write};

use quire_model::{Inline, Story};

fn pad(attrs: &str, wrap: &str) -> [f32; 4] {
    sized_pad("width:200pt;height:30pt", attrs, wrap)
}

fn sized_pad(size: &str, attrs: &str, wrap: &str) -> [f32; 4] {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:w10="urn:schemas-microsoft-com:office:word"><w:body><w:p><w:r><w:pict>
        <v:rect style="position:absolute;{size}" {attrs}>{wrap}</v:rect></w:pict></w:r></w:p></w:body></w:document>"#
    );
    zip.write_all(xml.as_bytes()).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(d) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("a shape") };
    d.pad
}

#[test]
fn wrapped_vml_shapes_keep_room_for_their_outline() {
    let square = r#"<w10:wrap type="square"/>"#;
    for (weight, [near, right]) in [("0.25pt", [0.75, 1.0]), ("0.75pt", [0.75, 1.0]), ("1.5pt", [0.75, 1.0]), ("3pt", [1.5, 1.75]), ("6pt", [3.0, 3.25])] {
        // 200pt is 266 2/3 pixels, 30pt is 40.
        let pad = pad(&format!(r#"strokeweight="{weight}""#), square);
        assert!(pad.iter().zip([near, near, right, near]).all(|(a, b)| (a - b).abs() < 0.001), "{weight}: {pad:?}");
    }
    // 89.55pt is 119.4 pixels: the bottom of `tdf173671_textlineTop.doc`'s box is 0.45pt above the line
    // it stands on.
    assert!((sized_pad("width:56.7pt;height:89.55pt", r#"strokeweight="0.05pt""#, square)[3] - 0.45).abs() < 0.001);
    assert_eq!(pad(r#"stroked="f""#, square), [0.0; 4]);
    assert_eq!(pad(r#"strokeweight="6pt""#, ""), [0.0; 4], "in front of the text");
}

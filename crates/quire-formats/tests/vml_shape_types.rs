//! Form controls and other VML shapes as Word prints them (measured in Word): a `v:shape` takes
//! its fill and outline from its shape type, the built-in picture type has neither, other elements
//! ignore `type`, and a picture shows its fill but never its outline. A control's preview is a
//! metafile made of pattern fills and little bitmaps.

use std::io::Write as _;

use quire_formats::metafile::{rasterize, to_svg};
use quire_model::{Block, Inline, Rgb};

/// The drawn objects of a document holding each of `picts` in a `w:pict`, in order.
fn objects(picts: &[&str]) -> Vec<Inline> {
    let runs: String = picts
        .iter()
        .map(|p| format!("<w:r><w:pict>{p}</w:pict></w:r>"))
        .collect();
    let files = [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="wmf" ContentType="image/x-wmf"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned().into_bytes(),
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned().into_bytes(),
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/i.wmf"/></Relationships>"#.to_owned().into_bytes(),
        ),
        (
            "word/document.xml",
            format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><w:body><w:p>{runs}</w:p><w:sectPr/></w:body></w:document>"#).into_bytes(),
        ),
        ("word/media/i.wmf", checkbox_wmf()),
    ];
    let mut bytes = Vec::new();
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
    for (name, body) in files {
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(&body).unwrap();
    }
    z.finish().unwrap();
    let doc = quire_formats::docx::read(&bytes).unwrap();
    let Block::Para(p) = &doc.body[0] else {
        panic!("a paragraph")
    };
    p.objects
        .iter()
        .cloned()
        .filter(|o| matches!(o, Inline::Shape(_) | Inline::Image(_)))
        .collect()
}

/// A 40×20 control preview: a blue background, and at (10, 5) a 2×2 bitmap, red over green.
fn checkbox_wmf() -> Vec<u8> {
    let words =
        |b: &mut Vec<u8>, w: &[u16]| w.iter().for_each(|v| b.extend_from_slice(&v.to_le_bytes()));
    let mut b = Vec::new();
    // Placeable header (96 units an inch), then the metafile's own.
    words(&mut b, &[0xCDD7, 0x9AC6, 0, 0, 0, 40, 20, 96, 0, 0, 0]);
    words(&mut b, &[1, 9, 0x300, 0, 0, 1, 0, 0, 0]);
    let rec = |b: &mut Vec<u8>, func: u16, params: &[u16]| {
        words(b, &[params.len() as u16 + 3, 0, func]);
        words(b, params);
    };
    rec(&mut b, 0x020B, &[0, 0]);
    rec(&mut b, 0x020C, &[20, 40]);
    // CreateBrushIndirect (0, 0, 255), SelectObject, PatBlt(PATCOPY, h, w, y, x).
    rec(&mut b, 0x02FC, &[0, 0, 0xFF, 0]);
    rec(&mut b, 0x012D, &[0]);
    rec(&mut b, 0x061D, &[0x21, 0xF0, 20, 40, 0, 0]);
    // DIBBitBlt(SRCCOPY, ySrc, xSrc, h, w, y, x) and a bottom-up 24-bit 2×2 DIB.
    let mut dib = vec![0x20, 0xCC, 0, 0, 2, 2, 5, 10];
    dib.extend([
        40, 0, 2, 0, 2, 0, 1, 24, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ]);
    dib.extend([0xFF00, 0x0000, 0x00FF, 0, 0x0000, 0x00FF, 0xFF00, 0]);
    rec(&mut b, 0x0940, &dib);
    rec(&mut b, 0, &[]);
    b
}

#[test]
fn shapes_take_fill_and_outline_from_their_type() {
    let size = r#"style="width:80pt;height:40pt""#;
    let bare = r##"<v:shapetype id="bare" o:spt="1" filled="f" stroked="f"/>"##;
    let loud = r##"<v:shapetype id="loud" o:spt="1" fillcolor="yellow" strokecolor="red" strokeweight="3pt"/>"##;
    let got = objects(&[
        &format!(r##"{bare}<v:shape type="#bare" {size}/>"##),
        // A type defined with an earlier shape still counts.
        &format!(r##"<v:shape type="#bare" {size} stroked="t" strokecolor="red"/>"##),
        &format!(r##"{loud}<v:shape type="#loud" {size}/>"##),
        // The built-in picture type needs no definition; `v:rect` has no type.
        &format!(r##"<v:shape type="#_x0000_t75" {size}/>"##),
        &format!(r##"<v:rect type="#loud" {size}/>"##),
    ]);
    let paint: Vec<_> = got
        .iter()
        .map(|o| {
            let Inline::Shape(d) = o else {
                panic!("a shape")
            };
            let p = &d.parts[0];
            (p.fill, p.line, p.line_w)
        })
        .collect();
    assert_eq!(
        paint,
        [
            (None, None, 0.0),
            (None, Some(0xFF0000FF), 0.75),
            (Some(0xFFFF00FF), Some(0xFF0000FF), 3.0),
            (None, None, 0.0),
            (Some(0xFFFFFFFF), Some(0x000000FF), 0.75),
        ]
    );
}

#[test]
fn grouped_textbox_keeps_its_nested_picture() {
    let got = objects(&[
        r##"<v:group style="width:120pt;height:60pt" coordsize="1200,600">
        <v:shape type="#_x0000_t202" style="position:absolute;left:50;top:50;width:1100;height:500">
            <v:textbox><w:txbxContent><w:p><w:r><w:pict>
                <v:shape type="#_x0000_t75" style="width:80pt;height:40pt">
                    <v:imagedata r:id="rId9"/>
                </v:shape>
            </w:pict></w:r></w:p></w:txbxContent></v:textbox>
        </v:shape>
    </v:group>"##,
    ]);
    let [Inline::Shape(group)] = got.as_slice() else {
        panic!("expected the outer group")
    };
    assert_eq!((group.cx, group.cy), (120 * 12_700, 60 * 12_700));
    let Block::Para(p) = &group.parts[0].text[0] else {
        panic!("expected a textbox paragraph")
    };
    let Some(Inline::Image(image)) = p.objects.first() else {
        panic!("expected a nested picture")
    };
    assert_eq!((image.cx, image.cy), (80 * 12_700, 40 * 12_700));
}

#[test]
fn pictures_show_their_fill() {
    let size = r#"style="width:80pt;height:40pt""#;
    let image = r#"<v:imagedata r:id="rId9"/>"#;
    let got = objects(&[
        &format!(r##"<v:shape type="#_x0000_t75" {size} fillcolor="red">{image}</v:shape>"##),
        &format!(
            r##"<v:shape type="#_x0000_t75" {size} filled="t" fillcolor="red">{image}</v:shape>"##
        ),
        &format!(r##"<v:rect {size} fillcolor="red">{image}</v:rect>"##),
    ]);
    let back: Vec<_> = got
        .iter()
        .map(|o| {
            let Inline::Image(i) = o else {
                panic!("a picture")
            };
            i.adjust.back
        })
        .collect();
    assert_eq!(back, [None, Some(Rgb(0xFF0000)), Some(Rgb(0xFF0000))]);
}

#[test]
fn control_previews_draw_pattern_fills_and_bitmaps() {
    let svg = to_svg(&checkbox_wmf()).unwrap();
    let (w, h, px) = rasterize(svg.as_bytes(), 1.0, 100).unwrap();
    assert_eq!((w, h), (40, 20));
    let at = |x: usize, y: usize| &px[(y * 40 + x) * 4..][..4];
    assert_eq!(at(1, 1), [0, 0, 255, 255]);
    assert_eq!(at(38, 18), [0, 0, 255, 255]);
    // The bitmap covers x 10–12, y 5–7 and nothing beside it.
    let strongest = |p: &[u8]| (0..3).max_by_key(|&i| p[i]).unwrap();
    assert_eq!(
        [at(10, 5), at(10, 6), at(8, 5), at(14, 5), at(10, 9)].map(strongest),
        [0, 1, 2, 2, 2]
    );
}

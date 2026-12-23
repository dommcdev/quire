//! Page backgrounds with a gradient are small tiles, measured in Word.

use std::io::{Cursor, Read, Write};

use quire_model::Document;

fn open(fill: &str) -> Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let document = format!(
        r##"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><w:background w:color="336699"><v:background fillcolor="#369">{fill}</v:background></w:background><w:body><w:p/></w:body></w:document>"##
    );
    for (name, xml) in [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/></Relationships>"#,
        ),
        (
            "word/settings.xml",
            r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:displayBackgroundShape/></w:settings>"#,
        ),
        ("word/document.xml", &document),
    ] {
        zip.start_file(name, opts).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::open(&zip.finish().unwrap().into_inner(), "gradient.docx").unwrap()
}

/// The tile's size in points, and its colours at these shares of it.
#[track_caller]
fn check(fill: &str, size: (f32, f32), colors: &[(f32, f32, u32)]) {
    let doc = open(fill);
    let (name, w, h) = doc.settings.background_tile.clone().unwrap();
    assert!((w - size.0).abs() < 0.01 && (h - size.1).abs() < 0.01, "{w} x {h}");
    let img = image::load_from_memory(&doc.media(&name).unwrap().data).unwrap().to_rgb8();
    for &(x, y, want) in colors {
        let at = |v: f32, n: u32| (v * (n - 1) as f32) as u32;
        let got = img.get_pixel(at(x, img.width()), at(y, img.height())).0;
        let near = got.iter().zip([want >> 16, want >> 8, want]).all(|(g, w)| (*g as i32 - (w & 255) as i32).abs() < 14);
        assert!(near, "{got:02x?} instead of {want:06x} at {x}, {y}");
    }
}

const FROM_CORNER: &str = r#"><o:fill v:ext="view" type="gradientCenter"/></v:fill>"#;

#[test]
fn radial_backgrounds_are_square_from_their_focus() {
    let size = (61.44, 46.08);
    let fill = |more: &str| format!(r##"<v:fill color2="#ff8200" type="gradientRadial" {more}{FROM_CORNER}"##);
    // Without a method, a bell curve through evenly bright colours.
    check(&fill(""), size, &[(0.0, 0.0, 0xFF8200), (0.5, 0.0, 0xBF756E), (0.25, 0.5, 0xBF756E), (1.0, 0.3, 0x366699)]);
    check(&fill(r#"focus="100%""#), size, &[(0.0, 0.0, 0x336699), (0.25, 0.25, 0x706B8F), (0.0, 0.75, 0xED7E41), (1.0, 1.0, 0xFF820B)]);
    check(&fill(r#"focus="100%" method="none""#), size, &[(0.25, 0.0, 0x656D73), (0.5, 0.0, 0x97744E), (0.75, 0.0, 0xCA7B28)]);
    check(&fill(r#"focus="50%""#), size, &[(0.0, 0.0, 0x336699), (0.5, 0.0, 0xFF820B), (1.0, 0.0, 0x386698)]);
    check(&fill(r#"focus="-50%""#), size, &[(0.0, 0.0, 0xFF8200), (0.5, 0.0, 0x366699), (1.0, 0.0, 0xFE8212)]);
    check(&fill(r#"focus="100%" focusposition="1""#), size, &[(1.0, 0.0, 0x366699), (0.0, 0.5, 0xFF8200), (0.5, 0.0, 0xBF756E)]);
    // From the middle, it's twice the size.
    check(&fill(r#"focus="100%" focusposition=".5,.5""#), (122.88, 92.28), &[(0.5, 0.5, 0x366699), (0.25, 0.4, 0xC0756D), (0.0, 0.5, 0xFF8200)]);
    // A list of colours goes evenly from one to the next.
    let colors = r##"<v:fill color2="#ff8200" colors="0 #000082;19661f #66008f;42598f #ba0066;58982f red;1 #ff8200" type="gradientRadial" focus="100%" "##;
    check(&format!("{colors}{FROM_CORNER}"), size, &[(0.0, 0.0, 0x000082), (0.25, 0.0, 0x54008D), (0.5, 0.5, 0x940078), (0.0, 0.75, 0xD30042)]);
}

#[test]
fn linear_backgrounds_mirror_from_tile_to_tile() {
    let fill = |more: &str| format!(r##"<v:fill color2="fill darken(118)" type="gradient" {more}/>"##);
    let (start, end) = (0x336699, 0x172F47);
    check(&fill(""), (122.88, 92.16), &[(0.3, 0.0, end), (0.3, 0.5, start), (0.3, 1.0, end)]);
    check(&fill(r#"focus="100%""#), (122.88, 92.16), &[(0.3, 0.0, start), (0.3, 0.5, end), (0.3, 1.0, start)]);
    check(&fill(r#"angle="-90""#), (122.88, 92.16), &[(0.0, 0.3, end), (0.5, 0.3, start), (1.0, 0.3, end)]);
    // Each diagonal band is a tile's.
    check(&fill(r#"angle="-45""#), (245.76, 184.32), &[(0.0, 0.25, end), (0.25, 0.0, start), (0.75, 0.0, end)]);
    check(&fill(r#"focus="50%""#), (245.76, 184.56), &[(0.3, 0.0, start), (0.3, 0.25, end), (0.3, 0.5, start)]);
}

#[test]
fn the_tile_is_not_saved() {
    let doc = open(r##"<v:fill color2="#ff8200" type="gradient"/>"##);
    let saved = quire_formats::docx::write(&doc).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(saved)).unwrap();
    assert!(zip.file_names().all(|n| !n.contains("media")));
    let mut xml = String::new();
    zip.by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
    assert!(xml.contains(r##"<v:fill color2="#ff8200" type="gradient"/>"##), "{xml}");
}

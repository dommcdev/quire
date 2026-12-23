//! A pattern fill (`a:pattFill`) repeats its preset's 8 by 8 dots, 6 points wide, from the page's
//! corner, black on white where no colours are given (measured in Word). Its tile isn't saved.

use std::io::{Cursor, Read, Write};

use quire_model::*;

fn open(fill: &str) -> Document {
    let document = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="2540000" cy="1524000"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2540000" cy="1524000"/></a:xfrm><a:prstGeom prst="rect"/>{fill}</wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for (name, data) in [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#),
        ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#),
        ("word/document.xml", &document),
    ] {
        zip.start_file(name, opts).unwrap();
        zip.write_all(data.as_bytes()).unwrap();
    }
    quire_formats::open(&zip.finish().unwrap().into_inner(), "pattern.docx").unwrap()
}

/// The colours of the tile's dots, and how it fills the shape.
fn tile(doc: &Document) -> (Vec<Vec<[u8; 4]>>, PictureFill) {
    let Block::Para(p) = &doc.body[0] else { panic!("a paragraph") };
    let Some(Inline::Shape(d)) = p.objects.first() else { panic!("a shape") };
    let part = &d.parts[0];
    assert_eq!(part.fill, None);
    let media = doc.media(part.image.as_deref().expect("a tile")).unwrap();
    let img = image::load_from_memory(&media.data).unwrap().to_rgba8();
    assert_eq!(img.dimensions(), (16, 16));
    ((0..8).map(|y| (0..8).map(|x| img.get_pixel(x * 2, y * 2).0).collect()).collect(), part.effects.picture)
}

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn colored(preset: &str) -> Vec<Vec<[u8; 4]>> {
    let fill = format!(r#"<a:pattFill prst="{preset}"><a:fgClr><a:srgbClr val="FF0000"/></a:fgClr><a:bgClr><a:srgbClr val="0000FF"/></a:bgClr></a:pattFill>"#);
    let (dots, fill) = tile(&open(&fill));
    assert_eq!(fill.tile, Some(PictureTile { size: [6.0; 2], at: [0.0; 2], by: [0.0; 2], on_page: true }));
    assert!(fill.upright);
    dots
}

#[test]
fn a_pattern_repeats_its_dots_in_its_colours() {
    let horz = colored("horz");
    assert!(horz[0].iter().all(|c| *c == RED) && horz[1..].iter().flatten().all(|c| *c == BLUE));
    for (y, row) in colored("wdUpDiag").iter().enumerate() {
        for (x, c) in row.iter().enumerate() {
            assert_eq!(*c == RED, matches!((x + y) % 8, 0 | 6 | 7), "{x} {y}");
        }
    }
    // Thin diagonals are smoothed.
    assert_eq!(colored("dnDiag")[1][..4], [[63, 0, 192, 255], [233, 0, 22, 255], [63, 0, 192, 255], BLUE]);
}

#[test]
fn what_a_pattern_leaves_out() {
    let (dots, _) = tile(&open("<a:pattFill/>"));
    let black: Vec<(usize, usize)> = (0..64).map(|i| (i % 8, i / 8)).filter(|&(x, y)| dots[y][x] == [0, 0, 0, 255]).collect();
    assert_eq!(black, [(0, 0), (4, 4)]);
    assert_eq!(dots.iter().flatten().filter(|c| **c == [255; 4]).count(), 62);
    let (dots, _) = tile(&open(r#"<a:pattFill prst="horz"><a:fgClr><a:srgbClr val="FF0000"><a:alpha val="50000"/></a:srgbClr></a:fgClr></a:pattFill>"#));
    assert_eq!((dots[0][0], dots[1][0]), ([255, 0, 0, 128], [255; 4]));
}

#[test]
fn the_tile_is_not_saved() {
    let fill = r#"<a:pattFill prst="horz"/>"#;
    let saved = quire_formats::save(&open(fill), quire_formats::SaveFormat::Docx).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(&saved)).unwrap();
    assert!(!zip.file_names().any(|n| n.contains("quire-pattern")));
    let mut xml = String::new();
    zip.by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
    assert!(xml.contains(fill));
}

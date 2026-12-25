//! Word sets text in an embedded font only when all of the font is in place: one glyph or needed table
//! that isn't, even one the text has no use for, and the text is in the font Word would use if none were
//! embedded, as it is for PostScript outlines. Damaged font and glyph names don't matter (measured in Word
//! with DejaVu Sans Mono damaged in 39 ways).

use std::io::{Read as _, Write as _};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/Caladea-Regular.ttf");

/// Where the table's entry in the directory is, where its data is, and how long that is.
fn table(font: &[u8], tag: &[u8]) -> (usize, usize, usize) {
    let entry = 12 + 16 * font[12..].chunks(16).position(|e| e.starts_with(tag)).unwrap();
    let int = |at: usize| u32::from_be_bytes(font[at..at + 4].try_into().unwrap()) as usize;
    (entry, int(entry + 8), int(entry + 12))
}

/// A .docx with `font` embedded.
fn docx(font: &[u8]) -> Vec<u8> {
    let empty = quire_formats::save(&Default::default(), quire_formats::SaveFormat::Docx).unwrap();
    let mut old = zip::ZipArchive::new(std::io::Cursor::new(empty)).unwrap();
    let mut new = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let mut add = |name: &str, data: &[u8]| {
        new.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        new.write_all(data).unwrap();
    };
    let rel = |id: &str, kind: &str, to: &str| format!(r#"<Relationship Id="{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{to}"/></Relationships>"#);
    for i in 0..old.len() {
        let mut f = old.by_index(i).unwrap();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if f.name() == "word/_rels/document.xml.rels" {
            data = String::from_utf8(data).unwrap().replace("</Relationships>", &rel("rId99", "fontTable", "fontTable.xml")).into_bytes();
        }
        add(f.name(), &data);
    }
    let key = "{00000000-0000-0000-0000-000000000000}";
    add("word/fontTable.xml", format!(r#"<w:fonts xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:font w:name="My Font"><w:embedRegular r:id="rId1" w:fontKey="{key}"/></w:font></w:fonts>"#).as_bytes());
    add("word/_rels/fontTable.xml.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}"#, rel("rId1", "font", "fonts/font1.odttf")).as_bytes());
    add("word/fonts/font1.odttf", font);
    new.finish().unwrap().into_inner()
}

/// The embedded font as it's used, after `damage`.
fn used(damage: impl Fn(&mut Vec<u8>)) -> Option<Vec<u8>> {
    let mut font = FONT.to_vec();
    damage(&mut font);
    quire_formats::open(&docx(&font), "a.docx").unwrap().embedded_fonts.first().map(|f| f.data.to_vec())
}

#[test]
fn a_font_with_something_out_of_place_is_not_used() {
    assert_eq!(used(|_| ()).as_deref(), Some(FONT));
    // PostScript outlines.
    assert_eq!(used(|f| f[..4].copy_from_slice(b"OTTO")), None);
    for tag in [b"head", b"maxp", b"hhea", b"hmtx", b"loca", b"glyf", b"name", b"OS/2", b"cmap"] {
        // Not there (with its place in the order kept), and past the end of the file.
        assert_eq!(used(|f| { let at = table(f, tag).0; f[at + 3] += 1 }), None, "{tag:?}");
        assert_eq!(used(|f| { let at = table(f, tag).0; f[at + 8] = 0x7F }), None, "{tag:?}");
    }
    let set = |tag: &'static [u8], at: usize, v: u16| used(move |f| { let from = table(f, tag).1 + at; f[from..from + 2].copy_from_slice(&v.to_be_bytes()) });
    // The magic number, units per em, how many wide metrics and glyphs there are.
    for (tag, at, v) in [(&b"head"[..], 12, 0), (b"head", 18, 0), (b"head", 18, 5), (b"head", 18, 0xFFFF), (b"hhea", 34, 0), (b"maxp", 4, 0xFFF0)] {
        assert_eq!(set(tag, at, v), None);
    }
    // One glyph's place, whether past the end or before the glyph before it.
    for at in [20, 200, 400] {
        assert_eq!(set(b"loca", at, 0xFFFF), None);
        assert_eq!(set(b"loca", at, 0), None);
    }
}

#[test]
fn damaged_names_do_not_matter() {
    // Names past the end of the table: there are none instead.
    let font = used(|f| { let at = table(f, b"name").1; f[at + 16] = 0xFF }).unwrap();
    let (_, at, len) = table(&font, b"name");
    assert_eq!(font[at..at + len], [0, 0, 0, 0, 0, 6]);
    // Fewer glyph names than glyphs: a table without them (version 3), the rest of it kept.
    let font = used(|f| { let at = table(f, b"post").1; f[at..at + 4].copy_from_slice(&[0, 2, 0, 0]); f[at + 32] = 0; f[at + 33] = 1 }).unwrap();
    let (_, at, len) = table(&font, b"post");
    assert_eq!((&font[at..at + 4], len), (&[0, 3, 0, 0][..], 32));
    assert_eq!(font[at + 4..at + 32], FONT[table(FONT, b"post").1..][4..32]);
}

/// Whatever is damaged, the document opens.
#[test]
fn any_damage_opens() {
    for at in (0..12 + 16 * 20).chain((400..FONT.len()).step_by(997)) {
        used(|f| f[at] ^= 0x55);
    }
}

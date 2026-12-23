//! Binary DOC styles are referenced by index, even when their names normalize to the same id.

use std::io::{Cursor, Write};

fn style(sti: u16, name: &str, base: u16, next: u16, size: u16) -> Vec<u8> {
    let header = [sti, 1 | base << 4, 2 | next << 4, 0, 0, name.len() as u16];
    // NUL-terminated name, empty paragraph properties, then sprmCHps.
    let words = header
        .into_iter()
        .chain(name.encode_utf16())
        .chain([0, 2, 0, 4, 0x4A43, size]);
    let data: Vec<u8> = words.flat_map(u16::to_le_bytes).collect();
    [&(data.len() as u16).to_le_bytes()[..], &data].concat()
}

#[test]
fn colliding_header_styles_keep_distinct_formatting_and_references() {
    let mut table = [18u16, 3, 10, 0, 0, 0, 0, 0, 0, 0]
        .map(u16::to_le_bytes)
        .concat();
    table.extend(style(0, "Normal", 0xFFF, 0, 20));
    table.extend(style(0xFFE, "header", 0, 2, 24));
    table.extend(style(31, "Header", 1, 2, 20));

    let mut word = vec![0u8; 2048];
    for (at, value) in [
        (0, 0xA5ECu16),
        (2, 193),
        (0x18, 2048),
        (0x20, 14),
        (0x3E, 22),
        (0x4C, 2),
        (0x9A + 8 + 4, table.len() as u16),
    ] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"X\r");
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "styles.doc").unwrap();
    let first = doc.styles.get("Header").unwrap();
    let second = doc.styles.get(first.next.as_deref().unwrap()).unwrap();
    assert_ne!(first.id, second.id);
    assert_eq!(first.chars.size, Some(24));
    assert_eq!(second.chars.size, Some(20));
    assert_eq!(second.based_on.as_deref(), Some("Header"));
}

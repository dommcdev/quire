use std::io::{Cursor, Write};

/// A paragraph of a .doc ends where the range of its properties does; a mark within it breaks the
/// line (measured in Word).
#[test]
fn a_doc_paragraph_mark_within_a_paragraph_breaks_the_line() {
    let le = |v: &[u32]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    // The ranges' page: "a\rb\r" is one paragraph, "c\r" another.
    let table = le(&[2048, 2054, 5]);
    let mut word = vec![0u8; 2048];
    let fc = |i: usize| 0x9A + i * 8;
    let values = [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 6), (fc(13) + 4, 12)];
    for (at, value) in values {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"a\rb\rc\r");
    word.resize(3072, 0);
    let page = &mut word[2560..];
    page[..12].copy_from_slice(&le(&[2048, 2052, 2054]));
    page[511] = 2;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "mark.doc").unwrap();
    let text: Vec<_> = doc.body.iter().map(|b| if let quire_model::Block::Para(p) = b { p.text.to_string() } else { panic!() }).collect();
    assert_eq!(text, [format!("a{}b", quire_model::LINE_BREAK), "c".into()]);
}

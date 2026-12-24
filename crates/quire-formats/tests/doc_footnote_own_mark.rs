use std::io::{Cursor, Write};

/// A footnote of a .doc with its own mark: the character at its reference isn't the number's, 0x02.
#[test]
fn a_doc_footnote_keeps_its_own_mark() {
    // The text's paragraph run, the note's reference (at character 1, not numbered) and its text.
    let le = |v: &[u32]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    let table = [le(&[2048, 2054, 5]), le(&[1, 7]), vec![0, 0], le(&[0, 2, 3])].concat();
    let mut word = vec![0u8; 2048];
    let fc = |i: usize| 0x9A + i * 8;
    let values = [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 3), (0x50, 3), (fc(13) + 4, 12), (fc(2), 12), (fc(2) + 4, 10), (fc(3), 22), (fc(3) + 4, 12)];
    for (at, value) in values {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"X*\rn\r\r");
    word.resize(3072, 0);
    let page = &mut word[2560..];
    page[..8].copy_from_slice(&table[..8]);
    page[511] = 1;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "mark.doc").unwrap();
    assert_eq!(doc.footnotes[0].mark.as_deref(), Some("*"));
    let quire_model::Block::Para(p) = &doc.body[0] else { panic!() };
    assert!(matches!(p.objects[..], [quire_model::Inline::FootnoteRef(1)]), "{:?}", p.objects);
}

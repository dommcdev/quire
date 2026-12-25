use std::io::{Cursor, Write};

use quire_model::{Block, Inline, MarkerKind};

/// The PAGEREFs of a .doc's table of contents stay fields, and its bookmarks are read: Word works
/// the page numbers out again when it prints, or says that the bookmark isn't defined.
#[test]
fn page_references_of_a_doc_stay_fields() {
    let text = b"A\x13TOC\x14\x13PAGEREF b \\h\x149\x15,\x13PAGEREF c\x1431\x15\x15\r";
    let end = 2048 + text.len() as u32;
    let le = |v: &[u32]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    // The text's paragraph run; the bookmark's name, start and end: it's around the A.
    let name = [0xFFFFu16, 1, 0, 1, b'b' as u16].map(u16::to_le_bytes).concat();
    let table = [le(&[2048, end, 5]), name, le(&[0, text.len() as u32, 0]), le(&[1, text.len() as u32])].concat();
    let mut word = vec![0u8; 2048];
    let fc = |i: usize| 0x9A + i * 8;
    let values = [
        (0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, text.len() as u16), (fc(13) + 4, 12),
        (fc(21), 12), (fc(21) + 4, 10), (fc(22), 22), (fc(22) + 4, 12), (fc(23), 34), (fc(23) + 4, 8),
    ];
    for (at, value) in values {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(text);
    word.resize(3072, 0);
    let page = &mut word[2560..];
    page[..8].copy_from_slice(&table[..8]);
    page[511] = 1;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "toc.doc").unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!() };
    let fields: Vec<_> = p.objects.iter().map(|o| if let Inline::Field(f) = o { (&*f.instr, &*f.result) } else { panic!() }).collect();
    assert_eq!(fields, [("PAGEREF b \\h", "9"), ("PAGEREF c", "31")]);
    let marks: Vec<_> = p.markers.iter().map(|m| (m.at, &m.kind)).collect();
    assert_eq!(marks, [(0, &MarkerKind::BookmarkStart { id: 0, name: "b".into() }), (1, &MarkerKind::BookmarkEnd { id: 0 })]);
}

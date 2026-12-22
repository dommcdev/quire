use std::io::{Cursor, Write};

#[test]
fn legacy_bidi_alignment() {
    // Word: sprmPJc80=2 in a bidi paragraph ends at the right edge
    // (x=348 pt); sprmPJc=2 is relative to the paragraph direction.
    for (op, expected) in [
        (0x2403u16, quire_model::Align::Left),
        (0x2461, quire_model::Align::Right),
    ] {
        let table = [2048u32, 2050, 5].map(u32::to_le_bytes).concat();
        let mut word = vec![0u8; 2048];
        for (at, value) in [
            (0, 0xA5ECu16),
            (2, 193),
            (0x18, 2048),
            (0x20, 14),
            (0x3E, 22),
            (0x4C, 2),
            (0x9A + 13 * 8 + 4, 12),
        ] {
            word[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
        word.extend(b"X\r");
        word.resize(3072, 0);
        // One PAPX run on page 5, with its properties at byte 32.
        let page = &mut word[2560..];
        page[..8].copy_from_slice(&table[..8]);
        page[8] = 16;
        page[33] = 4;
        page[36..38].copy_from_slice(&op.to_le_bytes());
        page[38..42].copy_from_slice(&[2, 0x41, 0x24, 1]);
        page[511] = 1;
        let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
        for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
            file.create_stream(name).unwrap().write_all(&bytes).unwrap();
        }
        file.flush().unwrap();
        let doc = quire_formats::open(&file.into_inner().into_inner(), "bidi.doc").unwrap();
        let quire_model::Block::Para(p) = &doc.body[0] else {
            panic!()
        };
        assert_eq!(p.props.bidi, Some(true));
        assert_eq!(p.props.align, Some(expected));
    }
}

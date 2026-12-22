use std::io::{Cursor, Write};

#[test]
fn legacy_position_is_signed_half_points() {
    let table = [2048u32, 2050, 5].map(u32::to_le_bytes).concat();
    let mut word = vec![0u8; 3072];
    for (at, value) in [
        (0, 0xA5ECu16),
        (2, 193),
        (0x18, 2048),
        (0x20, 14),
        (0x3E, 22),
        (0x4C, 2),
        (0x9A + 12 * 8 + 4, 12),
    ] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word[2048..2050].copy_from_slice(b"X\r");
    // A CHPX run with sprmCHpsPos = -23. Word lowers the glyph 11.5pt
    // without shrinking it as an automatic subscript would.
    let page = &mut word[2560..];
    page[..8].copy_from_slice(&table[..8]);
    page[8] = 16;
    page[32..37].copy_from_slice(&[4, 0x45, 0x48, 0xe9, 0xff]);
    page[511] = 1;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "position.doc").unwrap();
    let quire_model::Block::Para(p) = &doc.body[0] else {
        panic!()
    };
    assert_eq!(p.runs[0].props.position, Some(-23));
    assert_eq!(p.runs[0].props.vert_align, None);
}

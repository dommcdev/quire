use std::io::{Cursor, Write};

#[test]
fn legacy_section_line_grid() {
    // One section, with its SEPX after the text. Word advances 15.6 pt
    // between lines on a 312-twip line grid.
    let mut table = [0u32, 4, 0, 0, 0].map(u32::to_le_bytes).concat();
    table[10..14].copy_from_slice(&2052u32.to_le_bytes());
    let mut word = vec![0u8; 2048];
    for (at, value) in [
        (0, 0xA5ECu16),
        (2, 193),
        (0x18, 2048),
        (0x20, 14),
        (0x3E, 22),
        (0x4C, 4),
        (0x9A + 6 * 8 + 4, 20),
    ] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"A\rB\r");
    word.extend(
        [8u16, 0x5032, 2, 0x9031, 312]
            .map(u16::to_le_bytes)
            .concat(),
    );
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "grid.doc").unwrap();
    assert_eq!(doc.final_section.line_grid_pitch(), Some(312));
}

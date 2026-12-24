//! Columns of a legacy DOC section that have their own widths and gaps (measured in Word).

use std::io::{Cursor, Write};

/// The widths and gaps of a section's columns, with `even` as Word's "Equal column width".
fn columns(even: u8) -> Vec<(i32, i32)> {
    let mut table: Vec<u8> = [0u32, 2].map(u32::to_le_bytes).concat();
    table.extend([0, 0]);
    table.extend(2100u32.to_le_bytes());
    table.extend([0; 6]);
    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2), (0x9A + 6 * 8 + 4, 20)] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"X\r");
    word.resize(2100, 0);
    // sprmSCcolumns (one less), sprmSFEvenlySpaced, then sprmSDxaColWidth and sprmSDxaColSpacing.
    let sprms = [&[0x0B, 0x50, 1, 0, 0x05, 0x30, even][..], &[0x03, 0xF2, 0, 0xD0, 7], &[0x04, 0xF2, 0, 0xF4, 1], &[0x03, 0xF2, 1, 0x88, 0x13]].concat();
    word.extend((sprms.len() as u16).to_le_bytes());
    word.extend(sprms);
    word.resize(3072, 0);
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "columns.doc").unwrap();
    assert_eq!(doc.final_section.columns, 2);
    doc.final_section.column_widths.clone()
}

#[test]
fn columns_have_their_own_widths() {
    assert_eq!(columns(0), [(2000, 500), (5000, 0)]);
    assert_eq!(columns(1), []);
}

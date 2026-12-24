use std::io::{Cursor, Write};

use quire_model::Section;

/// The section of a document with one, of these properties: its SEPX comes after the text.
fn section(sepx: &[u16]) -> Section {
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
    word.extend((sepx.len() as u16 * 2).to_le_bytes());
    word.extend(sepx.iter().flat_map(|w| w.to_le_bytes()));
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "grid.doc").unwrap();
    (*doc.final_section).clone()
}

#[test]
fn legacy_section_line_grid() {
    // Word advances 15.6 pt between lines on a 312-twip line grid.
    assert_eq!(section(&[0x5032, 2, 0x9031, 312]).line_grid_pitch(), Some(312));
}

#[test]
fn legacy_section_character_grid() {
    // Each character is 3658/4096 pt narrower (measured in Word).
    let s = section(&[0x5032, 1, 0x9031, 286, 0x7030, -3658i16 as u16, 0xFFFF]);
    assert_eq!(s.line_grid_pitch(), Some(286));
    assert!(s.char_grid_space().is_some_and(|p| (p + 3658.0 / 4096.0).abs() < 1e-3));
}

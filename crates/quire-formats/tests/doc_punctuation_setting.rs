//! The typography settings of a legacy DOC (`Dop97`): whether the punctuation of its justified lines
//! can be squeezed for another letter (measured in Word).

use std::io::{Cursor, Write};

use quire_model::Settings;

/// The settings of a document with this `adt` and these flags of its typography after it.
fn settings(adt: u16, typography: u16) -> Settings {
    let mut table = [2048u32, 2050, 5].map(u32::to_le_bytes).concat();
    let mut dop = vec![0u8; 500];
    dop[88..90].copy_from_slice(&adt.to_le_bytes());
    dop[90..92].copy_from_slice(&typography.to_le_bytes());
    let at = table.len() as u16;
    table.extend(&dop);
    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2), (0x9A + 13 * 8 + 4, 12), (0x9A + 31 * 8, at), (0x9A + 31 * 8 + 4, 500)] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"X\r");
    word.resize(3072, 0);
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    (*quire_formats::open(&file.into_inner().into_inner(), "settings.doc").unwrap().settings).clone()
}

#[test]
fn a_doc_says_whether_punctuation_is_squeezed() {
    // fKerningPunct, and iJustification: none, punctuation, punctuation and kana.
    for (typography, squeezed) in [(0, false), (1, false), (1 << 1, true), (2 << 1 | 1, true)] {
        assert_eq!(settings(0, typography).compress_punctuation, squeezed, "{typography:#x}");
    }
    assert!(!settings(0xFFFF, 0).compress_punctuation);
}

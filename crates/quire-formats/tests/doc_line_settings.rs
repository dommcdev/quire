//! Settings of a legacy DOC (`Dop`) for its lines: Word leaves out the fonts' external leading with
//! `fNoExtLeading` (measured in Word).

use std::io::{Cursor, Write};

use quire_model::Settings;

/// The settings of a document with these compatibility options.
fn settings(copts60: u16, copts80: u16) -> Settings {
    let mut table = [2048u32, 2050, 5].map(u32::to_le_bytes).concat();
    let mut dop = vec![0u8; 88];
    dop[8..10].copy_from_slice(&copts60.to_le_bytes());
    dop[86..88].copy_from_slice(&copts80.to_le_bytes());
    let at = table.len() as u16;
    table.extend(&dop);
    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2), (0x9A + 13 * 8 + 4, 12), (0x9A + 31 * 8, at), (0x9A + 31 * 8 + 4, 88)] {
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
fn a_doc_has_its_line_settings() {
    // As Word writes them (fExpShRtn, fDntULTrlSpc), and then the other way round (fNoExtLeading).
    let st = settings(1 << 13 | 1 << 14, 0);
    assert_eq!((st.no_leading, st.do_not_expand_shift_return, st.ul_trail_space), (false, false, false));
    let st = settings(0, 1 << 3);
    assert_eq!((st.no_leading, st.do_not_expand_shift_return, st.ul_trail_space), (true, true, true));
}

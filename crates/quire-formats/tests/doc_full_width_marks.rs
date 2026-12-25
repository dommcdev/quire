//! Full-width marks don't hang past the end of a legacy DOC's lines, Western ones do, and it says whether
//! its neighbouring punctuation is kerned (measured in Word).

use std::io::{Cursor, Write};

use quire_model::{Block, Document};

/// A document with this letter, in Unicode, and these flags of its typography.
fn open(letter: char, typography: u16) -> Document {
    let mut table = [2048u32, 2052, 5].map(u32::to_le_bytes).concat();
    let mut dop = vec![0u8; 500];
    dop[90..92].copy_from_slice(&typography.to_le_bytes());
    let at = table.len() as u16;
    table.extend(&dop);
    // Its text is one piece in UTF-16.
    let clx = table.len() as u16;
    table.extend([2, 16, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0]);
    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2), (0x9A + 13 * 8 + 4, 12), (0x9A + 31 * 8, at), (0x9A + 31 * 8 + 4, 500), (0x9A + 33 * 8, clx), (0x9A + 33 * 8 + 4, 21)] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend([letter as u16, 13].map(u16::to_le_bytes).concat());
    word.resize(3072, 0);
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    quire_formats::open(&file.into_inner().into_inner(), "marks.doc").unwrap()
}

#[test]
fn full_width_marks_of_a_doc_do_not_hang() {
    for (letter, extra) in [('，', Some("<w:overflowPunct w:val=\"0\"/>")), ('」', Some("<w:overflowPunct w:val=\"0\"/>")), (',', None), ('中', None)] {
        let doc = open(letter, 0);
        let Block::Para(p) = &doc.body[0] else { panic!() };
        assert_eq!((p.text.as_str(), p.props.extra.as_deref()), (letter.to_string().as_str(), extra));
    }
    // fKerningPunct.
    assert!(open('X', 0).settings.no_punctuation_kerning);
    assert!(!open('X', 1).settings.no_punctuation_kerning);
}

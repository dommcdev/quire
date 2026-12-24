//! A table of a legacy DOC goes by the newer of its two alignment properties (sprmTJc), and by the older
//! (sprmTJc90) only in files of Word 97 itself, whose header is shorter. Measured in Word.

use std::io::{Cursor, Write};

use quire_model::{Align, Block};

/// A DOC of these paragraphs (each with its mark) and their sprms, with `fields` places in its header.
fn doc(fields: u16, paras: &[(&str, Vec<u8>)]) -> quire_model::Document {
    let text: Vec<u8> = paras.iter().flat_map(|p| p.0.bytes()).collect();
    let len = text.len() as u32;
    // The PAPX page's table, then the piece table: one piece of 8-bit text at 2048.
    let mut table = [2048u32, 2048 + len, 5].map(u32::to_le_bytes).concat();
    table.extend([2, 16, 0, 0, 0]);
    table.extend([0u32, len].map(u32::to_le_bytes).concat());
    table.extend([0, 0]);
    table.extend((2048u32 * 2 | 1 << 30).to_le_bytes());
    table.extend([0, 0]);
    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, len as u16), (0x98, fields), (0x9A + 13 * 8 + 4, 12), (0x9A + 33 * 8, 12), (0x9A + 33 * 8 + 4, 21)] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(&text);
    word.resize(3072, 0);
    let page = &mut word[2560..];
    let n = paras.len();
    let (mut fc, mut at) = (2048u32, 200);
    for (i, (text, sprms)) in paras.iter().enumerate() {
        page[i * 4..i * 4 + 4].copy_from_slice(&fc.to_le_bytes());
        fc += text.len() as u32;
        page[(n + 1) * 4 + i * 13] = (at / 2) as u8;
        page[at + 1] = (sprms.len() as u8 + 2).div_ceil(2);
        page[at + 4..at + 4 + sprms.len()].copy_from_slice(sprms);
        at += (4 + sprms.len()).next_multiple_of(2);
    }
    page[n * 4..n * 4 + 4].copy_from_slice(&fc.to_le_bytes());
    page[511] = n as u8;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    quire_formats::open(&file.into_inner().into_inner(), "alignment.doc").unwrap()
}

/// sprmTDefTable with cell boundaries only.
fn row(edges: &[i16]) -> Vec<u8> {
    let mut v = vec![0x08, 0xD6];
    v.extend((edges.len() as u16 * 2 + 2).to_le_bytes());
    v.push(edges.len() as u8 - 1);
    v.extend(edges.iter().flat_map(|e| e.to_le_bytes()));
    v
}

#[test]
fn the_older_alignment_counts_only_in_word_97_files() {
    let align = |fields: u16, jc: Vec<u8>| {
        let d = doc(fields, &[("A\x07", vec![0x16, 0x24, 1]), ("\x07", [vec![0x16, 0x24, 1, 0x17, 0x24, 1], jc, row(&[0, 4000])].concat()), ("End\r", vec![])]);
        let Block::Table(t) = &d.body[0] else { panic!() };
        t.props.align
    };
    let (older, newer) = (vec![0x00, 0x54, 1, 0], vec![0x8A, 0x54, 2, 0]);
    assert_eq!(align(93, older.clone()), Some(Align::Center));
    assert_eq!(align(136, older.clone()), None);
    assert_eq!(align(136, newer.clone()), Some(Align::Right));
    assert_eq!(align(136, [newer, older].concat()), Some(Align::Right));
}

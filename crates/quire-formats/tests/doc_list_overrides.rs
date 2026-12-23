//! Levels a legacy DOC list changes from its definition (`LFOData`): the bullets of a Word 6 list
//! are only there, its definition says `*` (measured in Word).

use std::io::{Cursor, Write};

use quire_model::numbering::NumFormat;

/// A list level: its number format and text.
fn level(format: u8, text: &str) -> Vec<u8> {
    let mut l = vec![0u8; 28];
    (l[0], l[4]) = (1, format);
    l.extend((text.encode_utf16().count() as u16).to_le_bytes());
    l.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    l
}

#[test]
fn changed_levels_are_read() {
    let mut table = [2048u32, 2050, 5].map(u32::to_le_bytes).concat();
    // One simple list, and after it its level.
    let lists = table.len() as u32;
    table.extend(1u16.to_le_bytes());
    table.extend([7, 0, 0, 0]);
    table.extend([0; 22]);
    table.extend([1, 0]);
    let lists_len = table.len() as u32 - lists;
    table.extend(level(0, "*"));
    // Three uses of it: one with its own level, one that begins at 4, one as it is.
    let uses = table.len() as u32;
    table.extend(3u32.to_le_bytes());
    for changed in [1, 1, 0] {
        table.extend([7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, changed, 0, 0, 0]);
    }
    table.extend([0xFF, 0xFF, 0xFF, 0xFF, 1, 0, 0, 0, 0x20, 0, 0, 0]);
    table.extend(level(23, "•"));
    table.extend([0xFF, 0xFF, 0xFF, 0xFF, 4, 0, 0, 0, 0x10, 0, 0, 0]);
    table.extend([0xFF; 4]);
    let uses_len = table.len() as u32 - uses;

    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2), (0x9A + 13 * 8 + 4, 12)] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    for (k, value) in [lists, lists_len, uses, uses_len].into_iter().enumerate() {
        let at = 0x9A + 73 * 8 + k * 4;
        word[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"X\r");
    word.resize(3072, 0);
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "lists.doc").unwrap();
    let nums = &doc.numbering.nums;
    assert_eq!(nums.iter().map(|n| n.overrides.len()).collect::<Vec<_>>(), [1, 1, 0]);
    let own = nums[0].overrides[0].level.as_ref().unwrap();
    assert_eq!((&own.format, &*own.text), (&NumFormat::Bullet, "•"));
    assert_eq!((nums[1].overrides[0].start, nums[1].overrides[0].level.is_none()), (Some(4), true));
}

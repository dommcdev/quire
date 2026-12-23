//! Tab stops of legacy DOC paragraphs: sprmPChgTabsPapx and sprmPChgTabs.

use std::io::{Cursor, Write};

use quire_model::{Block, TabAlign, TabLeader, TabStop};

/// The stops of a paragraph with this sprm as its only property.
fn tabs(sprm: &[u8]) -> Vec<TabStop> {
    let table = [2048u32, 2050, 5].map(u32::to_le_bytes).concat();
    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2), (0x9A + 13 * 8 + 4, 12)] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"X\r");
    word.resize(3072, 0);
    // One PAPX run on page 5, with its properties at byte 32: their length in words, or 0 and then
    // that, the style and the sprms.
    let page = &mut word[2560..];
    page[..8].copy_from_slice(&table[..8]);
    page[8] = 16;
    page[33] = (sprm.len() as u8 + 2).div_ceil(2);
    page[36..36 + sprm.len()].copy_from_slice(sprm);
    page[511] = 1;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "tabs.doc").unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!() };
    p.props.tabs.as_deref().unwrap_or_default().to_vec()
}

#[test]
fn legacy_tab_stops_are_read() {
    let stop = |pos, align, leader| TabStop { pos, align, leader };
    let twips = |v: &[i16]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>();
    // One stop taken away; a right one with dots and a centred one added.
    let lists = [&[1][..], &twips(&[720]), &[2], &twips(&[4320, 9962]), &[0x01, 0x0A]].concat();
    let want = [
        stop(720, TabAlign::Clear, TabLeader::None),
        stop(4320, TabAlign::Center, TabLeader::None),
        stop(9962, TabAlign::Right, TabLeader::Dot),
    ];
    assert_eq!(tabs(&[&[0x0D, 0xC6, lists.len() as u8][..], &lists].concat()), want);
    // sprmPChgTabs has how far each removal reaches too, and a length of 255 for "work it out".
    let lists = [&[1][..], &twips(&[720]), &twips(&[25]), &[2], &twips(&[4320, 9962]), &[0x01, 0x0A]].concat();
    for len in [lists.len() as u8, 255] {
        assert_eq!(tabs(&[&[0x15, 0xC6, len][..], &lists].concat()), want);
    }
    let one = |tbd| tabs(&[0x0D, 0xC6, 5, 0, 1, 0xD0, 0x02, tbd])[0];
    assert_eq!(one(0x13), stop(720, TabAlign::Decimal, TabLeader::Hyphen));
    assert_eq!(one(0x1C), stop(720, TabAlign::Bar, TabLeader::Underscore));
    assert_eq!(one(0x28), stop(720, TabAlign::Left, TabLeader::MiddleDot));
}

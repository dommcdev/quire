use std::io::{Cursor, Write};

#[test]
fn a_doc_paragraph_has_its_switches() {
    // Contextual spacing, no hyphens, no hanging punctuation, no room beside East Asian text (Word
    // leaves out the space between List Paragraphs of a .doc).
    let sprms: Vec<u8> = [(0x246Du16, 1u8), (0x242A, 1), (0x2435, 0), (0x2437, 0), (0x2438, 0)].iter().flat_map(|(op, v)| [op.to_le_bytes()[0], op.to_le_bytes()[1], *v]).collect();
    let table = [2048u32, 2050, 5].map(u32::to_le_bytes).concat();
    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2), (0x9A + 13 * 8 + 4, 12)] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"X\r");
    word.resize(3072, 0);
    // One PAPX run on page 5, with its properties at byte 32.
    let page = &mut word[2560..];
    page[..8].copy_from_slice(&table[..8]);
    page[8] = 16;
    page[33] = (2 + sprms.len()).div_ceil(2) as u8;
    page[36..36 + sprms.len()].copy_from_slice(&sprms);
    page[511] = 1;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "switches.doc").unwrap();
    let quire_model::Block::Para(p) = &doc.body[0] else { panic!() };
    assert_eq!((p.props.contextual_spacing, p.props.suppress_auto_hyphens), (Some(true), Some(true)));
    assert_eq!((p.props.auto_space_de, p.props.auto_space_dn), (Some(false), Some(false)));
    assert_eq!(p.props.extra.as_deref(), Some("<w:overflowPunct w:val=\"0\"/>"));
}

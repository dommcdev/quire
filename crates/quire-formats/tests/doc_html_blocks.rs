//! The HTML blocks of a .doc (`PGPArray`) are read, and written to DOCX as `webSettings.xml`.
use quire_model::{Block, BorderStyle, Document};
use std::io::{Cursor, Write};

fn doc_file() -> Vec<u8> {
    // sprmPIpgp: the paragraph is in block 7.
    let sprms = [0x65u8, 0x64, 7, 0, 0, 0];
    let mut table = [2048u32, 2050, 5].map(u32::to_le_bytes).concat();
    let at = table.len();
    table.extend(2u16.to_le_bytes());
    // Block 5, a body, and in it 7, a quote with margins at the left and below and a line on top.
    for (id, parent, has, options) in [
        (5u32, 0u32, 0x100u16, vec![2u8, 0]),
        (7, 5, 0x149, [&720i32.to_le_bytes()[..], &100i32.to_le_bytes(), &[0xFF, 0, 0, 0, 6, 1, 2, 0], &[1, 0]].concat()),
    ] {
        table.extend([id.to_le_bytes(), parent.to_le_bytes(), [0; 4]].concat());
        table.extend(has.to_le_bytes());
        table.extend((options.len() as u16).to_le_bytes());
        table.extend(options);
    }
    let len = table.len() - at;
    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2), (0x98, 136), (0x9A + 13 * 8 + 4, 12), (0x9A + 109 * 8, at as u16), (0x9A + 109 * 8 + 4, len as u16)] {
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
    file.into_inner().into_inner()
}

#[test]
fn a_docs_html_blocks_are_kept() {
    let check = |doc: &Document| {
        let Block::Para(p) = &doc.body[0] else { panic!() };
        assert_eq!(p.props.extra.as_deref(), Some("<w:divId w:val=\"7\"/>"));
        let around: Vec<_> = doc.settings.divs_of(&p.props.extra).collect();
        assert_eq!(around.iter().map(|d| (d.id, d.margins, d.quote, d.body)).collect::<Vec<_>>(), [(7, [720, 0, 0, 100], true, false), (5, [0; 4], false, true)]);
        let top = around[0].borders.top.unwrap();
        assert_eq!((top.style, top.size, top.space), (BorderStyle::Single, 6, 2));
    };
    let doc = quire_formats::open(&doc_file(), "blocks.doc").unwrap();
    check(&doc);
    let docx = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    check(&quire_formats::open(&docx, "blocks.docx").unwrap());
}

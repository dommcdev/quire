//! `fDontUseIndentAsNumberingTabStop` in a DOC's Dop, which files older than Word 2007 imply.
use std::io::{Cursor, Write};

fn flag(dop: &[u8]) -> bool {
    let text = b"A\r";
    let mut table = [2048u32, 2048 + text.len() as u32, 5].map(u32::to_le_bytes).concat();
    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, text.len() as u16), (0x9A + 13 * 8 + 4, 12), (0x9A + 31 * 8, 12), (0x9A + 31 * 8 + 4, dop.len() as u16)] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(text);
    word.resize(3072, 0);
    let page = &mut word[2560..];
    page[..8].copy_from_slice(&table[..8]);
    page[8] = 16;
    page[33] = 1;
    page[511] = 1;
    table.extend(dop);
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "dop.doc").unwrap();
    // It's kept in a DOCX.
    let saved = quire_formats::docx::read(&quire_formats::docx::write(&doc).unwrap()).unwrap();
    assert_eq!(saved.settings.no_indent_number_tab, doc.settings.no_indent_number_tab);
    doc.settings.no_indent_number_tab
}

#[test]
fn old_files_and_the_option() {
    assert!(flag(&[0; 616]));
    let mut dop = [0; 674];
    assert!(!flag(&dop));
    dop[514] = 1 << 3;
    assert!(flag(&dop));
}

//! Right-to-left text in legacy DOC files has its own font, size, weight, slant and language.
//! Measured in Word, which sets it by those.

use std::io::{Cursor, Write};

use quire_model::{Block, Document, FontRef};

/// A document of one letter with these character sprms.
fn document(chpx: &[u8]) -> Document {
    let name: Vec<u8> = "Arial\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let font = [&[(39 + name.len()) as u8][..], &[0x26], &[0; 38], &name].concat();
    let fonts = [&[1, 0, 0, 0][..], &font].concat();
    let mut table: Vec<u8> = [2048u32, 2050, 5, 2048, 2050, 6].map(u32::to_le_bytes).concat();
    table.extend(&fonts);
    let mut word = vec![0u8; 2048];
    let slot = |i: usize| 0x9A + i * 8;
    for (at, value) in [
        (0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2),
        (slot(12), 12), (slot(12) + 4, 12), (slot(13) + 4, 12), (slot(15), 24), (slot(15) + 4, fonts.len() as u16),
    ] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"X\r");
    word.resize(3584, 0);
    let runs = [2048u32, 2050].map(u32::to_le_bytes).concat();
    let page = &mut word[2560..3072];
    page[..8].copy_from_slice(&runs);
    (page[8], page[33], page[511]) = (16, 1, 1);
    let page = &mut word[3072..];
    page[..8].copy_from_slice(&runs);
    (page[8], page[32], page[511]) = (16, chpx.len() as u8, 1);
    page[33..33 + chpx.len()].copy_from_slice(chpx);
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    quire_formats::open(&file.into_inner().into_inner(), "complex.doc").unwrap()
}

#[test]
fn right_to_left_text_has_its_own_look() {
    let look = |chpx: &[u8]| {
        let doc = document(chpx);
        let Block::Para(p) = &doc.body[0] else { panic!() };
        doc.styles.resolve_char(None, &p.runs[0].props)
    };
    // sprmCFBoldBi, sprmCFItalicBi, sprmCHpsBi, sprmCLidBi (Persian) and sprmCFtcBi.
    let c = look(&[0x5C, 0x08, 1, 0x5D, 0x08, 1, 0x61, 0x4A, 32, 0, 0x5F, 0x48, 0x29, 0x04, 0x5E, 0x4A, 0, 0]);
    assert_eq!((c.cs_bold, c.cs_italic, c.cs_size, c.cs_lang.as_deref()), (Some(true), Some(true), Some(32), Some("fa-IR")));
    assert_eq!(c.fonts.cs, Some(FontRef::Name("Arial".into())));
    assert_eq!((c.bold.unwrap_or(false), c.size), (false, Some(20)));
    // It isn't bold, slanted or larger with the rest (sprmCFBold, sprmCFItalic, sprmCHps).
    let c = look(&[0x35, 0x08, 1, 0x36, 0x08, 1, 0x43, 0x4A, 32, 0]);
    assert_eq!((c.bold, c.size), (Some(true), Some(32)));
    assert_eq!((c.cs_bold, c.cs_italic, c.cs_size), (Some(false), Some(false), Some(20)));
}

#[test]
fn the_language_is_kept_in_docx() {
    // sprmCRgLid0_80 (Italian), then sprmCRgLid0 (Swiss German); sprmCRgLid1 (Japanese); sprmCLidBi (Hebrew)
    let doc = document(&[0x6D, 0x48, 0x10, 0x04, 0x73, 0x48, 0x07, 0x08, 0x74, 0x48, 0x11, 0x04, 0x5F, 0x48, 0x0D, 0x04]);
    let languages = |doc: &Document| {
        let Block::Para(p) = &doc.body[0] else { panic!() };
        let c = doc.styles.resolve_char(None, &p.runs[0].props);
        [c.lang, c.east_asian_lang, c.cs_lang].map(|l| l.as_deref().map(str::to_owned))
    };
    let all = ["de-CH", "ja-JP", "he-IL"].map(|l| Some(l.to_owned()));
    assert_eq!(languages(&doc), all);
    let saved = quire_formats::docx::write(&doc).unwrap();
    assert_eq!(languages(&quire_formats::open(&saved, "language.docx").unwrap()), all);
}

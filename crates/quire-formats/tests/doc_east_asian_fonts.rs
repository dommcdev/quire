//! The fonts of a legacy DOC for East Asian and complex script text, and its list numbers in those
//! scripts (measured in Word).

use std::io::{Cursor, Write};

use quire_model::FontRef;
use quire_model::numbering::NumFormat;

fn font(name: &str) -> Vec<u8> {
    let mut f = vec![0u8; 39];
    f.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    [&[f.len() as u8][..], &f].concat()
}

#[test]
fn each_script_has_its_font() {
    let mut table = Vec::new();
    // The default fonts, and one style with an East Asian font of its own (sprmCRgFtc1).
    for w in [18u16, 1, 10, 0, 0, 0, 0, 0, 1, 2] {
        table.extend(w.to_le_bytes());
    }
    let style: Vec<u8> = [0u16, 0xFFF1, 2, 0, 0, 1, 'N' as u16, 0, 2, 0, 4, 0x4A50, 3].into_iter().flat_map(u16::to_le_bytes).collect();
    table.extend((style.len() as u16).to_le_bytes());
    table.extend(&style);
    let styles_len = table.len() as u32;
    let fonts = table.len() as u32;
    table.extend([4, 0, 0, 0]);
    for name in ["Arial", "SimSun", "Calibri", "KaiTi"] {
        table.extend(font(name));
    }
    let fonts_len = table.len() as u32 - fonts;
    // One simple list, and after it its level: "一、".
    let lists = table.len() as u32;
    table.extend([1, 0, 7, 0, 0, 0]);
    table.extend([0; 22]);
    table.extend([1, 0]);
    let lists_len = table.len() as u32 - lists;
    let mut level = vec![0u8; 28];
    (level[0], level[4]) = (1, 37);
    level.extend([1, 0, 0, 0]);
    table.extend(level);

    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2)] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    for (i, at, len) in [(1, 0, styles_len), (15, fonts, fonts_len), (73, lists, lists_len)] {
        word[0x9A + i * 8..][..4].copy_from_slice(&at.to_le_bytes());
        word[0x9A + i * 8 + 4..][..4].copy_from_slice(&len.to_le_bytes());
    }
    word.extend(b"X\r");
    word.resize(3072, 0);
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "fonts.doc").unwrap();
    let named = |f: &Option<FontRef>| match f {
        Some(FontRef::Name(n)) => n.to_string(),
        _ => String::new(),
    };
    let own = &doc.styles.default_chars.fonts;
    assert_eq!([&own.ascii, &own.east_asia, &own.h_ansi].map(named), ["Arial", "SimSun", "Calibri"]);
    let id = doc.body[0].as_para().unwrap().props.style.clone();
    let c = doc.styles.resolve_char(id.as_deref().or(Some("Normal")), &Default::default());
    assert_eq!([&c.fonts.ascii, &c.fonts.east_asia].map(named), ["Arial", "KaiTi"]);
    assert_eq!(doc.numbering.abstracts[0].levels[0].format, NumFormat::parse("chineseCounting"));
}

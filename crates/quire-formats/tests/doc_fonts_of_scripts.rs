//! Text in a `.doc` has a font for each kind of script: East Asian letters aren't in the Latin one.
use quire_model::FontRef;
use std::io::{Cursor, Write};

#[test]
fn each_script_has_its_default_font() {
    let mut table = [2048u32, 2050, 5].map(u32::to_le_bytes).concat();
    // The fonts: an FFN has 39 bytes before its name.
    let mut fonts = vec![2, 0, 0, 0];
    for name in ["Century", "宋体"] {
        let name: Vec<u8> = name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        fonts.push(39 + name.len() as u8);
        fonts.extend([0; 39]);
        fonts.extend(name);
    }
    // A stylesheet without styles, whose header ends with the fonts of ASCII, East Asian, other and
    // complex script text.
    let mut sheet = vec![20u8, 0];
    sheet.extend([0; 12]);
    sheet.extend([0u16, 1, 0, 1].map(u16::to_le_bytes).concat());
    let at = [table.len(), sheet.len(), table.len() + sheet.len(), fonts.len()].map(|n| n as u16);
    table.extend(sheet);
    table.extend(fonts);
    let mut word = vec![0u8; 2048];
    for (at, value) in [
        (0, 0xA5ECu16),
        (2, 193),
        (0x18, 2048),
        (0x20, 14),
        (0x3E, 22),
        (0x4C, 2),
        (0x9A + 8, at[0]),
        (0x9A + 8 + 4, at[1]),
        (0x9A + 13 * 8 + 4, 12),
        (0x9A + 15 * 8, at[2]),
        (0x9A + 15 * 8 + 4, at[3]),
    ] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"X\r");
    word.resize(3072, 0);
    let page = &mut word[2560..];
    page[..8].copy_from_slice(&table[..8]);
    page[511] = 1;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "fonts.doc").unwrap();
    let f = &doc.styles.default_chars.fonts;
    let name = |f: &Option<FontRef>| if let Some(FontRef::Name(n)) = f { n.to_string() } else { String::new() };
    assert_eq!([&f.ascii, &f.east_asia, &f.h_ansi, &f.cs].map(name), ["Century", "宋体", "Century", "宋体"]);
}

//! Word draws a .doc with the fonts embedded in it (measured in Word), which are Embedded OpenType
//! packed as MicroType Express. A document saved as .docx keeps them.

use std::io::Write as _;

/// Four made-up glyphs called "Quirefont": nothing, an outline with instructions, two of those together,
/// and an outline with a bounding box of its own.
const FONT: &[u8] = include_bytes!("data/microtype.eot");
const TEXT_AT: usize = 1536;
const FONT_AT: usize = 2048;

fn table<'a>(font: &'a [u8], tag: &[u8]) -> &'a [u8] {
    let e = font[12..].chunks(16).find(|e| e.starts_with(tag)).unwrap();
    let int = |at: usize| u32::from_be_bytes(e[at..at + 4].try_into().unwrap()) as usize;
    &font[int(8)..int(8) + int(12)]
}

/// A .doc that says "a" and has `font` embedded as its second font.
fn doc(font: &[u8]) -> Vec<u8> {
    let mut word = vec![0u8; FONT_AT];
    word.extend(font);
    let mut put = |at: usize, b: &[u8]| word[at..at + b.len()].copy_from_slice(b);
    put(0, &0xA5ECu16.to_le_bytes());
    put(2, &193u16.to_le_bytes());
    put(0x18, &(TEXT_AT as u32).to_le_bytes());
    put(0x20, &14u16.to_le_bytes());
    put(0x3E, &22u16.to_le_bytes());
    put(0x4C, &2u32.to_le_bytes());
    put(TEXT_AT, b"a\r");
    let mut table = vec![2, 0, 0, 0];
    for f in ["Arial", "My Font"] {
        let name: Vec<u8> = f.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        table.push((39 + name.len()) as u8);
        table.extend([0; 39]);
        table.extend(name);
    }
    let embedded_at = table.len();
    table.extend([0, 1, 0x40, 0, 10].map(u16::to_le_bytes).concat());
    table.extend((FONT_AT as u32).to_le_bytes());
    table.extend([1, 0x14D, 0, 0].map(u16::to_le_bytes).concat());
    for (i, at, len) in [(15, 0, embedded_at), (61, embedded_at, table.len() - embedded_at)] {
        put(0x9A + i * 8, &[at as u32, len as u32].map(u32::to_le_bytes).concat());
    }
    let mut cfb = cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).unwrap();
    for (name, b) in [("/WordDocument", &word), ("/0Table", &table)] {
        cfb.create_stream(name).unwrap().write_all(b).unwrap();
    }
    cfb.flush().unwrap();
    cfb.into_inner().into_inner()
}

#[test]
fn a_doc_has_its_embedded_fonts() {
    let d = quire_formats::open(&doc(FONT), "a.doc").unwrap();
    let [font] = &d.embedded_fonts[..] else { panic!("{} fonts", d.embedded_fonts.len()) };
    assert_eq!(&*font.family, "My Font");
    let cvt: Vec<i16> = table(&font.data, b"cvt ").chunks(2).map(|b| i16::from_be_bytes([b[0], b[1]])).collect();
    assert_eq!(cvt, [10, 253, 246, -32522, -32519]);
    let loca: Vec<u32> = table(&font.data, b"loca").chunks(4).map(|b| u32::from_be_bytes(b.try_into().unwrap())).collect();
    assert_eq!(loca, [0, 0, 68, 100, 120]);
    let glyf = table(&font.data, b"glyf");
    // The outline's box is its points'; its pushed values are in front of its instructions.
    assert_eq!(glyf[..14], [2, -234, -1350, 319, 26, 2, 5].map(i16::to_be_bytes).concat());
    assert_eq!(glyf[14..16], [0, 30]);
    assert_eq!(glyf[16..46], [0x40, 1, 7, 0x41, 1, 1, 44, 0x40, 4, 7, 8, 7, 8, 0x41, 1, 0xFF, 0xF7, 0x40, 1, 8, 0x41, 1, 1, 4, 0x40, 1, 8, 0x30, 0x31, 0x2F]);
    assert_eq!(glyf[100..110], [1, -9, -9, 99, 99].map(i16::to_be_bytes).concat());

    let saved = quire_formats::docx::write(&d).unwrap();
    assert!(quire_formats::open(&saved, "a.docx").unwrap().embedded_fonts == d.embedded_fonts);
}

#[test]
fn a_damaged_embedded_font_is_left_out() {
    for len in 0..FONT.len() {
        assert!(quire_formats::open(&doc(&FONT[..len]), "a.doc").unwrap().embedded_fonts.is_empty());
    }
    // Whatever the data says, opening the document neither fails nor hangs.
    for at in 0..FONT.len() {
        let mut font = FONT.to_vec();
        font[at] ^= 0x55;
        quire_formats::open(&doc(&font), "a.doc").unwrap();
    }
}

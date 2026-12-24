//! The picture of an embedded object that a .doc keeps with the object, not in its Data stream, shows
//! at the size stored there (measured in Word).

use std::io::Write as _;

use quire_model::{Document, Inline};

const TEXT_AT: usize = 2048;
const FKP_PAGE: usize = 5;

/// A one-paragraph .doc of 8-bit `text`; the character at `special.0` has the properties `special.1`.
fn open(text: &str, special: (usize, &[u8]), object: &[(&str, &[u8])]) -> Document {
    let mut word = vec![0u8; (FKP_PAGE + 1) * 512];
    let mut put = |at: usize, b: &[u8]| word[at..at + b.len()].copy_from_slice(b);
    put(0, &0xA5ECu16.to_le_bytes());
    put(2, &193u16.to_le_bytes());
    put(0x18, &(TEXT_AT as u32).to_le_bytes());
    put(0x20, &14u16.to_le_bytes());
    put(0x3E, &22u16.to_le_bytes());
    put(0x4C, &(text.len() as u32 + 1).to_le_bytes());
    put(TEXT_AT, text.as_bytes());
    put(TEXT_AT + text.len(), b"\r");
    // Character properties: one run before, the special one, and one after.
    let page = FKP_PAGE * 512;
    let ends = [0, special.0, special.0 + 1, text.len() + 1].map(|c| ((TEXT_AT + c) as u32).to_le_bytes()).concat();
    put(page, &ends);
    put(page + 17, &[100]);
    put(page + 200, &[special.1.len() as u8]);
    put(page + 201, special.1);
    put(page + 511, &[3]);
    // The table stream: where the properties are, then two fonts.
    let mut table = [TEXT_AT as u32, (TEXT_AT + text.len() + 1) as u32, FKP_PAGE as u32].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>();
    let fonts_at = table.len();
    table.extend([2, 0, 0, 0]);
    for f in ["Arial", "Wingdings"] {
        let name: Vec<u8> = f.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        table.push((39 + name.len()) as u8);
        table.extend([0; 39]);
        table.extend(name);
    }
    for (i, at, len) in [(12, 0, fonts_at), (15, fonts_at, table.len() - fonts_at)] {
        put(0x9A + i * 8, &[at as u32, len as u32].map(u32::to_le_bytes).concat());
    }
    let mut cfb = cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).unwrap();
    cfb.create_storage_all("/ObjectPool/_77").unwrap();
    for (name, b) in [("/WordDocument", &word[..]), ("/0Table", &table)].iter().chain(object) {
        cfb.create_stream(name).unwrap().write_all(b).unwrap();
    }
    cfb.flush().unwrap();
    quire_formats::open(&cfb.into_inner().into_inner(), "a.doc").unwrap()
}

#[test]
fn an_object_shows_the_picture_kept_with_it() {
    // 100 by 50 points at half its height, with a quarter of the width cut off on the left.
    let mut pic = [0i32; 19];
    (pic[0], pic[5], pic[6], pic[11], pic[12], pic[13]) = (76, 2000, 1000, 1000, 500, 500);
    let pic = pic.map(i32::to_le_bytes).concat();
    // METAFILEPICT, then an empty metafile.
    let wmf = [1u16, 9, 0x300, 12, 0, 0, 3, 0, 0, 3, 0, 0].map(u16::to_le_bytes).concat();
    let meta = [&[8, 0, 0, 0, 0, 0, 0, 0][..], &wmf].concat();
    // sprmCPicLocation 77, sprmCFSpec, sprmCFOle2.
    let at = (1, &[0x03, 0x6A, 77, 0, 0, 0, 0x55, 0x08, 1, 0x0A, 0x08, 1][..]);
    let d = open("a\x01b", at, &[("/ObjectPool/_77/\u{3}PIC", &pic), ("/ObjectPool/_77/\u{3}META", &meta)]);
    let [Inline::Image(i)] = &d.body[0].as_para().unwrap().objects[..] else { panic!() };
    assert_eq!((i.cx, i.cy, i.crop), (75 * 12700, 25 * 12700, [0.25, 0.0, 0.0, 0.0]));
    let file = &d.media[0];
    assert!(file.data.starts_with(&0x9AC6_CDD7u32.to_le_bytes()) && file.data.ends_with(&wmf));
    // Without its picture the object shows nothing.
    assert!(open("a\x01b", at, &[]).body[0].as_para().unwrap().objects.is_empty());
}

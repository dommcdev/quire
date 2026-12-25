//! In-line WordArt of a .doc with letters filled by a picture isn't that picture, and its line has
//! room for its perspective shadow. Measured in Word: with these options, its text is 26pt from the
//! left and 36pt down, and the shadow a quarter larger than it.

use std::io::Write as _;

use quire_model::{Document, Inline};

const TEXT_AT: usize = 2048;
const FKP_PAGE: usize = 5;

fn record(ver: u16, ty: u16, body: &[u8]) -> Vec<u8> {
    [&ver.to_le_bytes()[..], &ty.to_le_bytes(), &(body.len() as u32).to_le_bytes(), body].concat()
}

/// WordArt 280pt wide and 40pt high, filled with a PNG.
fn wordart(offset: [i32; 2]) -> Vec<u8> {
    let utf16 = |s: &str| s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>();
    let (text, font) = (utf16("Show."), utf16("Arial"));
    let list = [
        (0xC0C0, text.len() as u32),
        (0xC0C5, font.len() as u32),
        (0x0180, 2),
        (0x4186, 1),
        (0x01FF, 0x80008),
        (0x0200, 2),
        (0x0205, offset[0] as u32),
        (0x0206, offset[1] as u32),
        (0x0209, 0x14000),
        (0x020C, 0x14000),
        (0x0210, -0x8000i32 as u32),
        (0x0211, -0x8000i32 as u32),
        (0x023F, 0x30002),
    ];
    let fixed: Vec<u8> = list.iter().flat_map(|(id, v): &(u16, u32)| [&id.to_le_bytes()[..], &v.to_le_bytes()].concat()).collect();
    let options = record((list.len() as u16) << 4 | 3, 0xF00B, &[fixed, text, font].concat());
    let shape = record(0xF, 0xF004, &[record(136 << 4 | 2, 0xF00A, &[1, 4, 0, 0, 0, 0xA, 0, 0]), options].concat());
    let blip = record(0x6E00, 0xF01E, &[&[0; 17][..], b"\x89PNG\r\n\x1a\n"].concat());
    let mut out = ((0x44 + shape.len() + blip.len()) as u32).to_le_bytes().to_vec();
    out.extend([0x44u16, 0x64].map(u16::to_le_bytes).concat());
    out.resize(28, 0);
    out.extend([5600u16, 800, 1000, 1000].map(u16::to_le_bytes).concat());
    out.resize(0x44, 0);
    [out, shape, blip].concat()
}

/// A one-paragraph .doc of 8-bit `text`; the character at `special.0` has the properties `special.1`.
fn open(text: &str, special: (usize, &[u8]), data: &[u8]) -> Document {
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
    for (name, b) in [("/WordDocument", &word[..]), ("/0Table", &table), ("/Data", data)] {
        cfb.create_stream(name).unwrap().write_all(b).unwrap();
    }
    cfb.flush().unwrap();
    quire_formats::open(&cfb.into_inner().into_inner(), "a.doc").unwrap()
}

#[test]
fn textured_wordart_has_room_for_its_shadow() {
    // sprmCPicLocation 0, sprmCFSpec.
    let at = (1, &[0x03, 0x6A, 0, 0, 0, 0, 0x55, 0x08, 1][..]);
    // The offset in EMUs, and the room left of, above, right of and below the shape.
    for (offset, room) in [([-330_200, -457_200], [26.0, 36.0, 44.0, 0.0]), ([330_200, 457_200], [0.0, 0.0, 96.0, 46.0])] {
        let d = open("a\x01b", at, &wordart(offset));
        let saved = quire_formats::open(&quire_formats::save(&d, quire_formats::SaveFormat::Docx).unwrap(), "a.docx").unwrap();
        for d in [&d, &saved] {
            let p = d.body[0].as_para().unwrap();
            let [Inline::Shape(s)] = &p.objects[..] else { panic!("WordArt, not {:?}", p.objects) };
            assert_eq!((s.cx, s.cy), (280 * 12_700, 40 * 12_700));
            assert_eq!(s.parts[0].text[0].as_para().unwrap().text.to_string(), "Show.");
            // (And its outline's.)
            assert!(s.pad.iter().zip(room).all(|(a, b)| (a - b).abs() < 1.0), "{:?} instead of {room:?}", s.pad);
        }
    }
}

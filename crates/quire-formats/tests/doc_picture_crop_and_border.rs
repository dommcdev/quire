//! In-line pictures of a .doc are cropped by their shape's options, which their size already allows
//! for, and have the border of their `PICF` around them (measured in Word).

use std::io::Write as _;

use quire_model::{Document, Inline};

const TEXT_AT: usize = 2048;
const FKP_PAGE: usize = 5;

fn record(ver: u16, ty: u16, body: &[u8]) -> Vec<u8> {
    [&ver.to_le_bytes()[..], &ty.to_le_bytes(), &(body.len() as u32).to_le_bytes(), body].concat()
}

/// Shape options of a record of type `ty`.
fn options(ty: u16, list: &[(u16, u32)]) -> Vec<u8> {
    let body: Vec<u8> = list.iter().flat_map(|(id, v)| [&id.to_le_bytes()[..], &v.to_le_bytes()].concat()).collect();
    record((list.len() as u16) << 4 | 3, ty, &body)
}

/// A PNG, 2in wide and 1in high at 50% by 25%, with a border of `eighths` of a point.
fn picture(list: &[(u16, u32)], eighths: u8) -> Vec<u8> {
    let shape = record(0xF, 0xF004, &[record(0x4B2, 0xF00A, &[1, 4, 0, 0, 0, 0xA, 0, 0]), options(0xF00B, list)].concat());
    let blip = record(0x6E00, 0xF01E, &[&[0; 17][..], b"\x89PNG\r\n\x1a\n"].concat());
    let mut out = ((0x44 + shape.len() + blip.len()) as u32).to_le_bytes().to_vec();
    out.extend([0x44u16, 0x64].map(u16::to_le_bytes).concat());
    out.resize(28, 0);
    out.extend([5760u16, 5760, 500, 250].map(u16::to_le_bytes).concat());
    out.resize(46, 0);
    out.extend([eighths, u8::from(eighths > 0), 0, 0].repeat(4));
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
fn in_line_pictures_have_their_crop_and_border() {
    // sprmCPicLocation 0, sprmCFSpec.
    let at = (1, &[0x03, 0x6A, 0, 0, 0, 0, 0x55, 0x08, 1][..]);
    let crop = [(0x100, 0x2000), (0x101, 0x1000), (0x102, 0x4000), (0x103, 0x8000)];
    for (eighths, border) in [(4, Some((0xFF, 0.5))), (0, None)] {
        let d = open("a\x01b", at, &picture(&crop, eighths));
        // Also once saved as a .docx.
        let saved = quire_formats::open(&quire_formats::save(&d, quire_formats::SaveFormat::Docx).unwrap(), "a.docx").unwrap();
        for d in [&d, &saved] {
            let p = d.body[0].as_para().unwrap();
            let [Inline::Image(i)] = &p.objects[..] else { panic!("one picture, not {:?}", p.objects) };
            assert_eq!((i.cx, i.cy), (1_828_800, 914_400));
            assert_eq!(i.crop, [0.25, 0.125, 0.5, 0.0625]);
            assert_eq!(i.adjust.outline.map(|o| (o.color, o.width)), border);
            assert_eq!(i.effect, [border.map_or(0, |b| quire_model::units::pt_to_emu(b.1)); 4]);
        }
    }
}

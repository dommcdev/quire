//! Horizontal rules of a .doc: shapes without a picture in the Data stream, with their width as a
//! share of the column's (Word draws them as those of a .docx).

use std::io::Write as _;

use quire_model::{Align, Document, Drawing, HorizontalRule, Inline};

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

/// A grey rectangle without an outline and with the options `list`, as an inline picture.
fn picture(list: &[(u16, u32)]) -> Vec<u8> {
    let shape = [
        record(0x12, 0xF00A, &[1, 4, 0, 0, 0, 0xA, 0, 0]),
        options(0xF00B, &[(0x181, 0xA0B0C0), (0x1BF, 0x100010), (0x1FF, 0x80000)]),
        options(0xF122, list),
    ]
    .concat();
    let shape = record(0xF, 0xF004, &shape);
    let mut out = ((0x44 + shape.len()) as u32).to_le_bytes().to_vec();
    out.extend(0x44u16.to_le_bytes());
    out.extend(0x64u16.to_le_bytes());
    out.resize(0x44, 0);
    out.extend(shape);
    out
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
    quire_formats::open(&cfb.into_inner().into_inner(), "rule.doc").unwrap()
}

fn drawing(d: &Document) -> &Drawing {
    let p = d.body[0].as_para().unwrap();
    let [Inline::Shape(s)] = &p.objects[..] else { panic!("one drawing, not {:?}", p.objects) };
    s
}

fn check(list: &[(u16, u32)], rule: HorizontalRule, size: (i64, i64)) {
    // sprmCPicLocation 0, sprmCFSpec.
    let d = open("a\x01b", (1, &[0x03, 0x6A, 0, 0, 0, 0, 0x55, 0x08, 1]), &picture(list));
    // Also once saved as a .docx.
    let saved = quire_formats::open(&quire_formats::save(&d, quire_formats::SaveFormat::Docx).unwrap(), "rule.docx").unwrap();
    for d in [&d, &saved] {
        let s = drawing(d);
        assert_eq!(s.rule(), Some(rule));
        assert_eq!((s.cx, s.cy), size);
        assert_eq!((s.parts[0].fill, s.parts[0].line), (Some(0xC0B0_A0FF), None));
        assert!(s.anchor.is_none() && s.parts[0].text.is_empty());
    }
}

#[test]
fn rules_take_a_share_of_the_column() {
    // All of it, centred, 1.5pt high.
    check(&[(0x394, 1), (0x395, 30), (0x3BF, 0x2800_2800)], HorizontalRule { share: Some(1.0), align: Align::Center, shaded: true }, (0, 19_050));
    // A quarter at the right, not shaded.
    check(&[(0x393, 250), (0x394, 2), (0x395, 30), (0x396, 2000), (0x3BF, 0x3800_3800)], HorizontalRule { share: Some(0.25), align: Align::Right, shaded: false }, (1_270_000, 19_050));
}

#[test]
fn rules_without_a_share_have_their_own_width() {
    check(&[(0x393, 0), (0x395, 30), (0x396, 2000), (0x3BF, 0x2800_2800)], HorizontalRule { share: None, align: Align::Left, shaded: true }, (1_270_000, 19_050));
}

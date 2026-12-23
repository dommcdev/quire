//! A shape of a .doc that is said to be inline stands in its line of text, not where its anchor
//! places it (measured in Word).

use std::io::{Cursor, Write};

use quire_model::{units::twips_to_emu, Document, Inline};

fn words(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn rec(ver_inst: u16, ty: u16, body: &[u8]) -> Vec<u8> {
    [&ver_inst.to_le_bytes()[..], &ty.to_le_bytes(), &(body.len() as u32).to_le_bytes(), body].concat()
}

/// A rectangle anchored at the document's first character, with `value` for the option 0x053F.
fn open(value: u32) -> Document {
    let root = [rec(1, 0xF009, &[0; 16]), rec(2, 0xF00A, &words(&[1024, 5]))].concat();
    let shape = [
        rec(1 << 4 | 2, 0xF00A, &words(&[1027, 0xA00])),
        rec(0x13, 0xF122, &[&0x053Fu16.to_le_bytes()[..], &value.to_le_bytes()].concat()),
    ]
    .concat();
    let drawing = rec(0xF, 0xF003, &[rec(0xF, 0xF004, &root), rec(0xF, 0xF004, &shape)].concat());
    let mut word = vec![0u8; 3072];
    for (at, v) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2)] {
        word[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    word[2048..][..2].copy_from_slice(b"\x08\r");
    let mut table = vec![0; 4];
    for (index, bytes) in [
        (40, [words(&[0, 2, 1027, 300, 600, 4300, 1600]), vec![0x64, 0, 0, 0, 0, 0]].concat()),
        (50, [rec(0xF, 0xF000, &[]), vec![0], rec(0xF, 0xF002, &drawing)].concat()),
    ] {
        word[0x9A + index * 8..][..8].copy_from_slice(&words(&[table.len() as u32, bytes.len() as u32]));
        table.extend(bytes);
    }
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    quire_formats::open(&file.into_inner().into_inner(), "shape.doc").unwrap()
}

#[test]
fn pseudo_inline_shapes_have_no_anchor() {
    // (The high half says whether the low one counts.)
    for (value, inline) in [(0x1_0001, true), (0x1_0000, false), (1, false)] {
        let doc = open(value);
        let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
        for doc in [&doc, &quire_formats::open(&saved, "shape.docx").unwrap()] {
            let [Inline::Shape(d)] = doc.body[0].as_para().unwrap().objects.as_slice() else { panic!("a shape") };
            assert_eq!(d.anchor.is_none(), inline, "{value:#x}");
            assert_eq!((d.cx, d.cy), (twips_to_emu(4000), twips_to_emu(1000)));
        }
    }
}

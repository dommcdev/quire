//! Floating pictures of a .doc that text wraps tightly around keep the outline it goes by and the side
//! it's on, and are drawn in greys where they're recoloured so.

use std::io::{Cursor, Write};

use quire_model::{Document, Inline, Wrap, WrapSide};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot much of one";

fn words(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn rec(ver_inst: u16, ty: u16, body: &[u8]) -> Vec<u8> {
    [
        &ver_inst.to_le_bytes()[..],
        &ty.to_le_bytes(),
        &(body.len() as u32).to_le_bytes(),
        body,
    ]
    .concat()
}

/// A property table with the arrays (properties whose value is their size) after it.
fn props(list: &[(u16, u32)], arrays: &[u8]) -> Vec<u8> {
    let fixed = list.iter().flat_map(|(id, v)| [&id.to_le_bytes()[..], &v.to_le_bytes()].concat());
    rec((list.len() as u16) << 4 | 3, 0xF00B, &fixed.chain(arrays.iter().copied()).collect::<Vec<u8>>())
}

fn check(doc: &Document) {
    let [Inline::Image(i)] = doc.body[0].as_para().unwrap().objects.as_slice() else { panic!("a picture") };
    assert!(i.adjust.gray);
    let a = i.anchor.as_ref().unwrap();
    assert_eq!((a.wrap, a.wrap_side), (Wrap::Tight, WrapSide::Largest));
    assert_eq!(a.wrap_polygon.as_deref(), Some(&[(-65, 0), (-65, 14400), (21632, 14400), (21632, 0)][..]));
}

#[test]
fn tight_outlines_and_greys_are_read() {
    let left = -65i32 as u32;
    let polygon = [vec![4, 0, 4, 0, 8, 0], words(&[left, 0, left, 14400, 21632, 14400, 21632, 0])].concat();
    let root = [rec(1, 0xF009, &[0; 16]), rec(2, 0xF00A, &words(&[1024, 5]))].concat();
    let picture = [rec(75 << 4 | 2, 0xF00A, &words(&[1026, 0xA00])), props(&[(0x4104, 1), (0x013F, 0x40004), (0x8383, 38)], &polygon)].concat();
    let drawing = rec(0xF, 0xF003, &[rec(0xF, 0xF004, &root), rec(0xF, 0xF004, &picture)].concat());
    let blip = rec(0x6E0 << 4, 0xF01E, &[&[0; 17], PNG].concat());
    let store = rec(0x1F, 0xF001, &rec(6 << 4 | 2, 0xF007, &[vec![0; 36], blip].concat()));
    let mut word = vec![0u8; 3072];
    for (at, v) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2)] {
        word[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    word[2048..2050].copy_from_slice(b"\x08\r");
    // Where it's anchored: wrapped tightly on the largest side.
    let place = [words(&[0, 2, 1026, 300, 600, 4300, 1600]), vec![0x94, 6, 0, 0, 0, 0]].concat();
    let art = [rec(0xF, 0xF000, &store), vec![0], rec(0xF, 0xF002, &drawing)].concat();
    let mut table = vec![0; 4];
    for (index, bytes) in [(40, place), (50, art)] {
        word[0x9A + index * 8..][..8].copy_from_slice(&words(&[table.len() as u32, bytes.len() as u32]));
        table.extend(bytes);
    }
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "a.doc").unwrap();
    check(&doc);
    check(&quire_formats::open(&quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap(), "a.docx").unwrap());
}

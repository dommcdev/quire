//! Pictures within groups, and shapes text wraps tightly around, of legacy Word files.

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
    let p = doc.body[0].as_para().unwrap();
    let [Inline::Shape(line), Inline::Shape(group)] = p.objects.as_slice() else { panic!("a line and a group") };
    let a = line.anchor.as_ref().unwrap();
    assert_eq!((a.wrap, a.wrap_side), (Wrap::Tight, WrapSide::Largest));
    assert_eq!(a.wrap_polygon.as_deref(), Some(&[(-65, 0), (-65, 14400), (21632, 14400), (21632, 0)][..]));
    // (A flat shape's polygon is nonsense.)
    let a = group.anchor.as_ref().unwrap();
    assert_eq!((a.wrap, a.wrap_polygon.as_ref().map(|p| p[2])), (Wrap::Through, Some((21600, 21600))));
    let [part] = group.parts.as_slice() else { panic!("a picture") };
    assert_eq!(part.rect, [0.25, 0.0, 0.5, 0.5]);
    let image = part.image.as_ref().expect("the group's picture");
    assert_eq!(doc.media.iter().find(|m| m.name == *image).map(|m| m.data.to_vec()), Some(PNG.to_vec()));
}

#[test]
fn grouped_pictures_and_tight_wraps_are_read() {
    let root = [rec(1, 0xF009, &[0; 16]), rec(2, 0xF00A, &words(&[1024, 5]))].concat();
    let parent = [
        rec(1, 0xF009, &words(&[100, 200, 900, 600])),
        rec(2, 0xF00A, &words(&[1027, 0x201])),
    ]
    .concat();
    let min = i32::MIN as u32;
    let polygon = |pts: [[u32; 2]; 4]| [vec![4, 0, 4, 0, 8, 0], words(pts.as_flattened())].concat();
    let tight = |pts| props(&[(0x8383, 38)], &polygon(pts));
    let picture = [rec(75 << 4 | 2, 0xF00A, &words(&[1028, 0xA02])), props(&[(0x4104, 1)], &[]), rec(0, 0xF00F, &words(&[300, 200, 700, 400]))].concat();
    let group = [rec(0xF, 0xF004, &[parent, tight([[0, min], [0, min], [21600, min], [21600, min]])].concat()), rec(0xF, 0xF004, &picture)].concat();
    let left = -65i32 as u32;
    let line = [rec(1 << 4 | 2, 0xF00A, &words(&[1026, 0xA00])), tight([[left, 0], [left, 14400], [21632, 14400], [21632, 0]])].concat();
    let blip = rec(0x6E0 << 4, 0xF01E, &[&[0; 17], PNG].concat());
    let store = rec(0x1F, 0xF001, &rec(6 << 4 | 2, 0xF007, &[vec![0; 36], blip].concat()));
    let drawing = rec(
        0xF,
        0xF003,
        &[rec(0xF, 0xF004, &root), rec(0xF, 0xF004, &line), rec(0xF, 0xF003, &group)].concat(),
    );
    let mut word = vec![0u8; 3072];
    for (at, v) in [
        (0, 0xA5ECu16),
        (2, 193),
        (0x18, 2048),
        (0x20, 14),
        (0x3E, 22),
        (0x4C, 3),
    ] {
        word[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    let text = b"\x08\x08\r";
    word[2048..][..text.len()].copy_from_slice(text);
    let mut table = vec![0; 4];
    for (index, bytes) in [
        (
            40,
            [
                words(&[0, 1, 3]),
                // Wrapped tightly on the largest side, and through.
                words(&[1026, 300, 600, 4300, 600]),
                vec![0x94, 6, 0, 0, 0, 0],
                words(&[1027, 300, 600, 4300, 1600]),
                vec![0xB4, 0, 0, 0, 0, 0],
            ]
            .concat(),
        ),
        (
            50,
            [rec(0xF, 0xF000, &store), vec![0], rec(0xF, 0xF002, &drawing)].concat(),
        ),
    ] {
        word[0x9A + index * 8..][..8]
            .copy_from_slice(&words(&[table.len() as u32, bytes.len() as u32]));
        table.extend(bytes);
    }
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "group.doc").unwrap();
    check(&doc);
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    check(&quire_formats::open(&saved, "group.docx").unwrap());
}

//! One binary DOC anchor positions a group; the children refer to separate text stories.

use std::io::{Cursor, Write};

use quire_model::{units::twips_to_emu, Document, Inline};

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

fn text_box(id: u32, story: u32, rect: [u32; 4]) -> Vec<u8> {
    let body = [
        rec(202 << 4 | 2, 0xF00A, &words(&[id, 0xA02])),
        rec(
            0x13,
            0xF00B,
            &[&128u16.to_le_bytes()[..], &(story << 16).to_le_bytes()].concat(),
        ),
        rec(0, 0xF00F, &words(&rect)),
    ]
    .concat();
    rec(0xF, 0xF004, &body)
}

fn check(doc: &Document) {
    let p = doc.body[0].as_para().unwrap();
    let [Inline::Shape(d)] = p.objects.as_slice() else {
        panic!("one anchored group")
    };
    let a = d.anchor.as_ref().unwrap();
    assert_eq!((a.x, a.y), (twips_to_emu(300), twips_to_emu(600)));
    assert_eq!((d.cx, d.cy), (twips_to_emu(4000), twips_to_emu(1000)));
    assert_eq!(d.parts.len(), 2);
    assert_eq!(d.parts[0].rect, [0.25, 0.0, 0.5, 0.5]);
    assert_eq!(d.parts[1].rect, [0.0, 0.5, 1.0, 0.5]);
    assert_eq!(d.parts[0].text[0].as_para().unwrap().text, "Two");
    assert_eq!(d.parts[1].text[0].as_para().unwrap().text, "One");
}

#[test]
fn grouped_boxes_scale_from_a_nonzero_origin_and_keep_story_order() {
    let root = [rec(1, 0xF009, &[0; 16]), rec(2, 0xF00A, &words(&[1024, 5]))].concat();
    let parent = [
        rec(1, 0xF009, &words(&[100, 200, 900, 600])),
        rec(2, 0xF00A, &words(&[1027, 0x201])),
    ]
    .concat();
    let group = [
        rec(0xF, 0xF004, &parent),
        text_box(1028, 2, [300, 200, 700, 400]),
        text_box(1029, 1, [100, 400, 900, 600]),
    ]
    .concat();
    let drawing = rec(
        0xF,
        0xF003,
        &[rec(0xF, 0xF004, &root), rec(0xF, 0xF003, &group)].concat(),
    );
    let mut word = vec![0u8; 3072];
    for (at, v) in [
        (0, 0xA5ECu16),
        (2, 193),
        (0x18, 2048),
        (0x20, 14),
        (0x3E, 22),
        (0x4C, 2),
        (0x64, 10),
    ] {
        word[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    let text = b"\x08\rOne\r\rTwo\r\r\r";
    word[2048..][..text.len()].copy_from_slice(text);
    let mut table = vec![0; 4];
    for (index, bytes) in [
        (
            40,
            [
                words(&[0, 2, 1027, 300, 600, 4300, 1600]),
                vec![0x64, 0, 0, 0, 0, 0],
            ]
            .concat(),
        ),
        (
            50,
            [rec(0xF, 0xF000, &[]), vec![0], rec(0xF, 0xF002, &drawing)].concat(),
        ),
        (56, [words(&[0, 5, 10]), vec![0; 44]].concat()),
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

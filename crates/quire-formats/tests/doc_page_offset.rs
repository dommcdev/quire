use std::io::Write as _;

use quire_model::{AnchorRel, Inline};

fn record(ty: u16, options: u16, body: &[u8]) -> Vec<u8> {
    let mut out = [options, ty].map(u16::to_le_bytes).concat();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

#[test]
fn page_offsets_without_alignment() {
    // One rectangle at CP 0. FSPA says column/paragraph, OfficeArt says page/page.
    let mut table = [0u32, 2, 1, 709, 709, 2709, 2709]
        .map(u32::to_le_bytes)
        .concat();
    table.extend([0x74, 0, 0, 0, 0, 0]);
    let drawings = table.len();
    table.extend(record(0xF000, 15, &[]));
    table.push(0);
    let mut shape = record(0xF00A, 0x12, &[1, 0, 0, 0, 0, 0, 0, 0]);
    shape.extend(record(
        0xF122,
        0x23,
        &[0x90, 3, 1, 0, 0, 0, 0x92, 3, 1, 0, 0, 0],
    ));
    table.extend(record(0xF002, 15, &record(0xF004, 15, &shape)));

    let mut word = vec![0u8; 2050];
    for (at, value) in [
        (0, 0xA5ECu16),
        (2, 193),
        (0x18, 2048),
        (0x20, 14),
        (0x3E, 22),
        (0x4C, 2),
    ] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    for (i, start, end) in [(40, 0, drawings), (50, drawings, table.len())] {
        let at = 0x9A + i * 8;
        word[at..at + 8].copy_from_slice(
            &[start as u32, (end - start) as u32]
                .map(u32::to_le_bytes)
                .concat(),
        );
    }
    word[2048..].copy_from_slice(b"\x08\r");
    let mut file = cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "offset.doc").unwrap();
    let [Inline::Shape(shape)] = &doc.body[0].as_para().unwrap().objects[..] else {
        panic!("expected rectangle")
    };
    let a = shape.anchor.as_ref().unwrap();
    // Word places both edges 35.45 pt from the page origin.
    assert_eq!((a.rel_x, a.rel_y), (AnchorRel::Page, AnchorRel::Page));
    assert_eq!((a.x, a.y), (450215, 450215));
}

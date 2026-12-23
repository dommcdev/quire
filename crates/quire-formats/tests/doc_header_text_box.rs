//! Text boxes in the headers of a binary document have a list of stories of their own.

use std::io::{Cursor, Write};

use quire_model::{Block, Inline};

fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// An OfficeArt record.
fn rec(ver_inst: u16, ty: u16, body: &[u8]) -> Vec<u8> {
    [&ver_inst.to_le_bytes()[..], &ty.to_le_bytes(), &(body.len() as u32).to_le_bytes(), body].concat()
}

#[test]
fn a_text_box_in_a_header_keeps_its_text() {
    let mut table = vec![0; 4];
    // The document, the default header with the box's anchor, and the box's story.
    let text = b"X\r\x08\r\rBox\r\r\r\r\r";
    let mut parts = Vec::new();
    let mut add = |index: usize, bytes: Vec<u8>| {
        parts.push((index, table.len() as u32, bytes.len() as u32));
        table.extend(bytes);
    };
    // One section, with nothing set.
    add(6, [u32s(&[0, 2]), vec![0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0, 0, 0]].concat());
    // The headers' stories: the default header is the eighth.
    add(11, u32s(&[0, 0, 0, 0, 0, 0, 0, 0, 3, 3, 3, 3, 3, 3]));
    // Its anchor (`PlcfspaHdr`) and the boxes' stories (`PlcfHdrtxbxTxt`).
    add(41, [u32s(&[0, 3, 2049, 100, 200, 2100, 1200]), vec![0x64, 0, 0, 0, 0, 0]].concat());
    add(58, [u32s(&[0, 5]), vec![0; 22]].concat());
    let shape = [rec(202 << 4 | 2, 0xF00A, &u32s(&[2049, 0xA00])), rec(1 << 4 | 3, 0xF00B, &[&128u16.to_le_bytes()[..], &0x1_0000u32.to_le_bytes()].concat())].concat();
    add(50, [rec(0xF, 0xF000, &[]), vec![1], rec(0xF, 0xF002, &rec(0xF, 0xF004, &shape))].concat());

    let mut word = vec![0u8; 3072];
    for (at, v) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2), (0x54, 3), (0x68, 5)] {
        word[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    for (index, fc, lcb) in parts {
        word[0x9A + index * 8..][..8].copy_from_slice(&u32s(&[fc, lcb]));
    }
    word[2048..][..text.len()].copy_from_slice(text);
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "a.doc").unwrap();

    let shape = doc.header_footers.iter().flat_map(|h| &h.blocks).filter_map(Block::as_para).flat_map(|p| &p.objects).find_map(|o| match o {
        Inline::Shape(d) => Some(d.clone()),
        _ => None,
    });
    let shape = shape.expect("the text box");
    assert_eq!(shape.parts[0].text[0].as_para().unwrap().text, "Box");
}

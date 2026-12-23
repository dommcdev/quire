//! A table inside a table cell of a legacy DOC (sprmPItap, sprmPFInnerTableCell, sprmPFInnerTtp),
//! and cell shading.

use std::io::{Cursor, Write};

use quire_model::{Block, Rgb};

/// A DOC of these paragraphs (each with its mark) and their sprms.
fn doc(paras: &[(&str, Vec<u8>)]) -> quire_model::Document {
    let text: Vec<u8> = paras.iter().flat_map(|p| p.0.bytes()).collect();
    let len = text.len() as u32;
    // The PAPX page's table, then the piece table: one piece of 8-bit text at 2048.
    let mut table = [2048u32, 2048 + len, 5].map(u32::to_le_bytes).concat();
    table.extend([2, 16, 0, 0, 0]);
    table.extend([0u32, len].map(u32::to_le_bytes).concat());
    table.extend([0, 0]);
    table.extend((2048u32 * 2 | 1 << 30).to_le_bytes());
    table.extend([0, 0]);
    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, len as u16), (0x9A + 13 * 8 + 4, 12), (0x9A + 33 * 8, 12), (0x9A + 33 * 8 + 4, 21)] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(&text);
    word.resize(3072, 0);
    let page = &mut word[2560..];
    let n = paras.len();
    let (mut fc, mut at) = (2048u32, 200);
    for (i, (text, sprms)) in paras.iter().enumerate() {
        page[i * 4..i * 4 + 4].copy_from_slice(&fc.to_le_bytes());
        fc += text.len() as u32;
        page[(n + 1) * 4 + i * 13] = (at / 2) as u8;
        page[at + 1] = (sprms.len() as u8 + 2).div_ceil(2);
        page[at + 4..at + 4 + sprms.len()].copy_from_slice(sprms);
        at += (4 + sprms.len()).next_multiple_of(2);
    }
    page[n * 4..n * 4 + 4].copy_from_slice(&fc.to_le_bytes());
    page[511] = n as u8;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    quire_formats::open(&file.into_inner().into_inner(), "nested.doc").unwrap()
}

/// sprmTDefTable with cell boundaries only.
fn row(edges: &[i16]) -> Vec<u8> {
    let mut v = vec![0x08, 0xD6];
    v.extend((edges.len() as u16 * 2 + 2).to_le_bytes());
    v.push(edges.len() as u8 - 1);
    v.extend(edges.iter().flat_map(|e| e.to_le_bytes()));
    v
}

#[test]
fn a_nested_table_stays_in_its_cell() {
    let depth = |d: u8| vec![0x16, 0x24, 1, 0x49, 0x66, d, 0, 0, 0];
    let cell = || [depth(2), vec![0x4B, 0x24, 1]].concat();
    // sprmTDefTableShd: the first cell green; the raw one after it says nothing (ShdNil).
    let shd = |raw: bool| [&[if raw { 0x70 } else { 0x12 }, 0xD6, 10][..], &if raw { [0xFF; 10] } else { [0, 0, 0, 0xFF, 0, 0xFF, 0, 0, 0, 0] }].concat();
    let d = doc(&[
        ("Out\r", depth(1)),
        ("A\r", cell()),
        ("B\r", cell()),
        ("\r", [cell(), vec![0x4C, 0x24, 1], row(&[5, 1000, 2000])].concat()),
        ("\x07", depth(1)),
        ("\x07", [depth(1), vec![0x17, 0x24, 1], row(&[-108, 4000]), shd(false), shd(true)].concat()),
        ("End\r", vec![]),
    ]);
    assert_eq!(d.body.len(), 2);
    let Block::Table(outer) = &d.body[0] else { panic!() };
    let c = &outer.rows[0].cells[0];
    assert_eq!((outer.rows.len(), outer.rows[0].cells.len(), c.blocks.len()), (1, 1, 3));
    assert_eq!(c.props.shading, Some(Some(Rgb(0x00FF00))));
    let Block::Table(inner) = &c.blocks[1] else { panic!() };
    assert_eq!(inner.props.indent, Some(5));
    let texts: Vec<_> = inner.rows.iter().flat_map(|r| &r.cells).map(|c| c.blocks[0].as_para().unwrap().text.to_string()).collect();
    assert_eq!(texts, ["A", "B"]);
}

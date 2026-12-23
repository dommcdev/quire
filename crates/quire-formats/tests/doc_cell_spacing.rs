//! The room between a legacy DOC's cells (sprmTCellSpacingDefault), hidden marks at their ends
//! (sprmTCellFHideMark) and their borders' true types (sprmTCellBrcType).

use std::io::{Cursor, Write};

use quire_model::{Block, BorderStyle};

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
    quire_formats::open(&file.into_inner().into_inner(), "cells.doc").unwrap()
}

#[test]
fn cell_spacing_hidden_marks_and_border_types() {
    // Two cells with a border on top that Word 97 knows: a thin and a thick line, far apart.
    let mut def = vec![0x08, 0xD6];
    def.extend((1 + 6 + 40u16 + 1).to_le_bytes());
    def.push(2);
    def.extend([-148i16, 2000, 4000].iter().flat_map(|e| e.to_le_bytes()));
    for _ in 0..2 {
        def.extend([0, 0, 0, 0, 6, 0x12, 16, 0]);
        def.extend([0; 12]);
    }
    let spacing = [0x33, 0xD6, 6, 0, 1, 0x0F, 3, 20, 0];
    let hide = [0x42, 0xD6, 3, 1, 2, 1];
    let types = [0x62, 0xD6, 8, 27, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];
    let cell = vec![0x16, 0x24, 1];
    let d = doc(&[
        ("A\x07", cell.clone()),
        ("\x07", cell.clone()),
        ("\x07", [cell, vec![0x17, 0x24, 1], def, spacing.into(), hide.into(), types.into()].concat()),
        ("End\r", vec![]),
    ]);
    // It's kept in a DOCX.
    let saved = quire_formats::docx::read(&quire_formats::docx::write(&d).unwrap()).unwrap();
    for d in [d, saved] {
        let Block::Table(t) = &d.body[0] else { panic!() };
        assert_eq!(t.props.cell_spacing, Some(20));
        let cells = &t.rows[0].cells;
        assert_eq!([0, 1].map(|i| cells[i].props.hide_mark), [false, true]);
        let top = [0, 1].map(|i| cells[i].props.borders.top.unwrap().style);
        assert_eq!(top, [BorderStyle::Inset, BorderStyle::ThickThinLargeGap]);
    }
}

//! Cell spacing and margins of a legacy DOC in twips that Word set itself (`ftsDxaSys`), and its cells' widths
//! without the spacing.

use std::io::{Cursor, Write};

use quire_model::Block;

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
fn system_twips_count_and_edges_hold_the_spacing() {
    for unit in [3, 0x13] {
        // Three cells of 3007, 3028 and 3001 twips, with 20 around each and at the table's sides.
        let mut def = vec![0x08, 0xD6];
        def.extend((1 + 8 + 60u16 + 1).to_le_bytes());
        def.push(3);
        def.extend([397i16, 3464, 6532, 9593].iter().flat_map(|e| e.to_le_bytes()));
        def.extend([0; 60]);
        let spacing = [0x33, 0xD6, 6, 0, 1, 0x0F, unit, 20, 0];
        let margins = [0x34, 0xD6, 6, 0, 1, 0x0A, unit, 0x2C, 1];
        let cell = vec![0x16, 0x24, 1];
        let d = doc(&[
            ("A\x07", cell.clone()),
            ("B\x07", cell.clone()),
            ("C\x07", cell.clone()),
            ("\x07", [cell, vec![0x17, 0x24, 1], def, spacing.into(), margins.into()].concat()),
            ("End\r", vec![]),
        ]);
        let Block::Table(t) = &d.body[0] else { panic!() };
        assert_eq!(t.props.cell_spacing, Some(20));
        assert_eq!(t.props.cell_margins.left, Some(300));
        assert_eq!(t.rows[0].cells.iter().map(|c| c.props.width.w).collect::<Vec<_>>(), [3007, 3028, 3001]);
    }
}

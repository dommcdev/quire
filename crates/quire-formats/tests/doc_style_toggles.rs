//! Bold, italic and the like in legacy DOC runs can be as (0x80) or not as (0x81) in the text's
//! styles. Measured in Word on LibreOffice-written files with those bytes put in.

use std::io::{Cursor, Write};

use quire_model::{Block, Document};

const BOLD: [u8; 2] = [0x35, 0x08];

/// A style: 1 is a paragraph's and 2 a character's, with these character sprms.
fn style(sti: u16, kind: u16, base: u16, name: &str, chpx: &[u8]) -> Vec<u8> {
    let words = [sti, kind | base << 4, 3 - kind, 0, 0, name.len() as u16];
    let mut std: Vec<u8> = words.iter().copied().chain(name.encode_utf16()).chain([0]).flat_map(u16::to_le_bytes).collect();
    if kind == 1 {
        std.extend([2, 0, 0, 0]);
    }
    std.extend((chpx.len() as u16).to_le_bytes());
    std.extend(chpx);
    std.resize(std.len().next_multiple_of(2), 0);
    [&(std.len() as u16).to_le_bytes()[..], &std].concat()
}

/// A document of one paragraph with the style `istd`, its text having these sprms.
fn document(istd: u8, chpx: &[u8], dop: usize) -> Document {
    let on = [&BOLD[..], &[1]].concat();
    let styles = [
        style(0, 1, 0xFFF, "Normal", &[]),
        style(0xFFE, 1, 0, "Bold", &on),
        style(0xFFE, 2, 0xFFF, "Strong", &on),
        style(0xFFE, 1, 1, "Not as Bold", &[&BOLD[..], &[0x81]].concat()),
        style(0xFFE, 1, 1, "As Bold", &[&BOLD[..], &[0x80]].concat()),
    ];
    let mut table: Vec<u8> = [2048u32, 2050, 5, 2048, 2050, 6].map(u32::to_le_bytes).concat();
    let head = [18u16, styles.len() as u16, 10, 0, 0, 0, 0, 0, 0, 0].map(u16::to_le_bytes).concat();
    let sheet = [head, styles.concat()].concat();
    let ends = (24 + sheet.len()) as u16;
    table.extend(&sheet);
    table.resize(table.len() + dop, 0);
    let mut word = vec![0u8; 2048];
    let slot = |i: usize| 0x9A + i * 8;
    for (at, value) in [
        (0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 2),
        (slot(1), 24), (slot(1) + 4, sheet.len() as u16), (slot(12), 12), (slot(12) + 4, 12), (slot(13) + 4, 12), (slot(31), ends), (slot(31) + 4, dop as u16),
    ] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"X\r");
    word.resize(3584, 0);
    let runs = [2048u32, 2050].map(u32::to_le_bytes).concat();
    let page = &mut word[2560..3072];
    page[..8].copy_from_slice(&runs);
    (page[8], page[33], page[34], page[511]) = (16, 1, istd, 1);
    let page = &mut word[3072..];
    page[..8].copy_from_slice(&runs);
    (page[8], page[32], page[511]) = (16, chpx.len() as u8, 1);
    page[33..33 + chpx.len()].copy_from_slice(chpx);
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    quire_formats::open(&file.into_inner().into_inner(), "toggles.doc").unwrap()
}

/// Whether the text is bold, the run's own setting being `own`, in a character style or not.
fn bold(istd: u8, strong: bool, own: Option<u8>) -> bool {
    let chpx = [if strong { &[0x30, 0x4A, 2, 0][..] } else { &[] }, &own.map_or(Vec::new(), |v| [&BOLD[..], &[v]].concat())].concat();
    let doc = document(istd, &chpx, 0);
    let Block::Para(p) = &doc.body[0] else { panic!() };
    doc.styles.resolve_char(p.props.style.as_deref(), &p.runs[0].props).bold == Some(true)
}

#[test]
fn toggles_go_by_the_styles() {
    for (istd, strong, plain, same) in [(0, false, false, false), (1, false, true, true), (0, true, true, true), (1, true, false, true), (3, false, false, false), (4, false, true, true)] {
        let got = [None, Some(0), Some(1), Some(0x80), Some(0x81)].map(|own| bold(istd, strong, own));
        assert_eq!(got, [plain, false, true, same, !same], "style {istd}, in a bold character style: {strong}");
    }
}

/// Files older than Word 2007 have no setting for a paragraph's mark after a page break, which
/// goes on the next page.
#[test]
fn older_files_split_the_mark_from_a_page_break() {
    let split = |dop| document(0, &[], dop).settings.split_pg_break_and_para_mark;
    assert_eq!([594, 616, 674].map(split), [true, true, false]);
}

/// Nor for cells with floating objects, which keep to their top.
#[test]
fn older_files_dont_align_cells_with_floating_objects() {
    let keeps = |dop| document(0, &[], dop).settings.dont_align_cell_with_float;
    assert_eq!([594, 616, 674].map(keeps), [true, true, false]);
}

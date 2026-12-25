//! `w:hMerge`: a restart spans the "continue" cells right after it, whose contents go. It keeps its own
//! width and shading and gets the last one's right border; "continue" does nothing without a restart
//! before it (measured in Word, modes 11, 14 and 15).

use std::io::Write as _;

use quire_model::{Block, Document, Table};

const ROOT_RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

fn open(rows: &str) -> Document {
    let ct = r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let doc = format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:tbl><w:tblGrid><w:gridCol w:w="1500"/><w:gridCol w:w="1500"/><w:gridCol w:w="1500"/><w:gridCol w:w="1500"/></w:tblGrid>{rows}</w:tbl><w:p/><w:sectPr/></w:body></w:document>"#);
    let mut bytes = Vec::new();
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
    for (name, body) in [("[Content_Types].xml", ct), ("_rels/.rels", ROOT_RELS), ("word/document.xml", &doc)] {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    quire_formats::open(&bytes, "x.docx").unwrap()
}

fn table(d: &Document) -> &Table {
    d.body.iter().find_map(|b| if let Block::Table(t) = b { Some(&**t) } else { None }).expect("a table")
}

/// A row of cells, each a text and what's in its `w:tcPr` after the width.
fn row(cells: &[(&str, &str)]) -> String {
    let tcs: String = cells.iter().map(|(t, p)| format!(r#"<w:tc><w:tcPr><w:tcW w:w="1500" w:type="dxa"/>{p}</w:tcPr><w:p><w:r><w:t>{t}</w:t></w:r></w:p></w:tc>"#)).collect();
    format!("<w:tr>{tcs}</w:tr>")
}

/// The text and span of each cell of a row.
fn cells(t: &Table, r: usize) -> Vec<(String, usize)> {
    t.rows[r].cells.iter().map(|c| (c.blocks.iter().filter_map(|b| if let Block::Para(p) = b { Some(p.text.to_string()) } else { None }).collect(), c.span())).collect()
}

const START: &str = r#"<w:hMerge w:val="restart"/>"#;
const GO_ON: &str = r#"<w:hMerge w:val="continue"/>"#;

#[test]
fn a_restart_spans_the_cells_that_continue_it() {
    let edge = |side: &str| format!(r#"<w:tcBorders><w:{side} w:val="single" w:sz="24" w:color="FF0000"/></w:tcBorders>"#);
    let d = open(&[
        row(&[("a", START), ("gone", GO_ON), ("gone", "<w:hMerge/>"), ("d", "")]),
        row(&[("a", GO_ON), ("b", GO_ON), ("c", ""), ("d", GO_ON)]),
        row(&[("a", START), ("b", START), ("gone", GO_ON), ("d", "")]),
        row(&[("a", &(START.to_owned() + &edge("right"))), ("gone", GO_ON), ("c", START), ("gone", &(GO_ON.to_owned() + &edge("right")))]),
    ].concat());
    let own = |cells: &[(&str, usize)]| cells.iter().map(|c| (c.0.to_owned(), c.1)).collect::<Vec<_>>();
    let check = |t: &Table| {
        assert_eq!(cells(t, 0), own(&[("a", 3), ("d", 1)]));
        assert_eq!(cells(t, 1), own(&[("a", 1), ("b", 1), ("c", 1), ("d", 1)]));
        assert_eq!(cells(t, 2), own(&[("a", 1), ("b", 2), ("d", 1)]));
        assert_eq!(cells(t, 3), own(&[("a", 2), ("c", 2)]));
        assert_eq!(t.rows[0].cells[0].props.width.w, 1500);
        assert!(t.rows[3].cells[0].props.borders.right.is_none());
        assert_eq!(t.rows[3].cells[1].props.borders.right.map(|b| b.size), Some(24));
    };
    check(table(&d));
    let saved = quire_formats::docx::write(&d).unwrap();
    check(table(&quire_formats::open(&saved, "x.docx").unwrap()));
}

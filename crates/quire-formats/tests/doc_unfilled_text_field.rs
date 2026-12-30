use quire_model::FieldSpan;
use std::io::{Cursor, Write};

/// A Word 97 file of one paragraph.
fn doc(text: &str) -> Vec<u8> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let n = units.len() as u32;
    // The piece table: one piece of UTF-16 text at 2048.
    let mut table = vec![2];
    table.extend([16, 0, n].iter().flat_map(|v: &u32| v.to_le_bytes()));
    table.extend([0, 0]);
    table.extend(2048u32.to_le_bytes());
    table.extend([0, 0]);
    let mut word = vec![0u8; 2048];
    let fc = |i: usize| 0x9A + i * 8;
    for (offset, v) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, n as u16), (fc(33) + 4, table.len() as u16)] {
        word[offset..offset + 2].copy_from_slice(&v.to_le_bytes());
    }
    word.extend(units.iter().flat_map(|u| u.to_le_bytes()));
    word.resize(4096, 0);
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    file.into_inner().into_inner()
}

/// A text form field still showing its en spaces stays a field, as they size its line and the
/// text's own don't (measured in Word). One that's filled in is text to edit.
#[test]
fn an_unfilled_text_field_stays_a_field() {
    let field = |result: &str| {
        let doc = quire_formats::open(&doc(&format!("a\u{13} FORMTEXT \u{1}\u{14}{result}\u{15}b\r")), "form.doc").unwrap();
        let p = doc.body[0].as_para().unwrap();
        let form = |f: &FieldSpan| p.markers[f.markers[0]].field_edge().unwrap().xml.contains("> FORMTEXT <");
        (p.text.to_string(), p.fields().iter().filter(|f| form(f)).map(|f| f.start..f.end).next())
    };
    let blank = "\u{2002}".repeat(5);
    assert_eq!(field(&blank), (format!("a{blank}b"), Some(1..16)));
    assert_eq!(field("Name"), ("aNameb".into(), None));
    assert_eq!(field(""), ("ab".into(), None));
}

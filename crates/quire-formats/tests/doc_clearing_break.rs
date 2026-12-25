use std::io::{Cursor, Write};

fn break_props(clear: u8) -> Option<[bool; 2]> {
    let text = b"A\x0bB\r";
    let end = 2048 + text.len() as u32;
    let le = |v: &[u32]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    let table = le(&[2048, end, 5, 2048, end, 6]);
    let mut word = vec![0u8; 2048];
    let fc = |i: usize| 0x9A + i * 8;
    for (offset, v) in [
        (0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, text.len() as u16),
        (fc(12) + 4, 12), (fc(13), 12), (fc(13) + 4, 12),
    ] {
        word[offset..offset + 2].copy_from_slice(&v.to_le_bytes());
    }
    word.extend(text);
    word.resize(3584, 0);
    let chp = &mut word[2560..3072];
    chp[..16].copy_from_slice(&le(&[2048, 2049, 2050, end]));
    chp[17] = 20;
    chp[40..44].copy_from_slice(&[3, 0x79, 0x28, clear]);
    chp[511] = 3;
    word[3072..3080].copy_from_slice(&table[..8]);
    word[3583] = 1;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "form.doc").unwrap();
    let p = doc.body[0].as_para().unwrap();
    assert_eq!(p.text, "A\nB");
    p.runs.iter().find(|r| r.end > 1).unwrap().props.clear
}

#[test]
fn manual_breaks_clear_the_specified_sides() {
    // A left float in Word: 0 and 2 leave line two at x=132.26, y=99.57;
    // 1 and 3 move it below the float to x=72.02, y=137.01.
    assert_eq!(break_props(0), None);
    assert_eq!(break_props(1), Some([true, false]));
    assert_eq!(break_props(2), Some([false, true]));
    assert_eq!(break_props(3), Some([true, true]));
}

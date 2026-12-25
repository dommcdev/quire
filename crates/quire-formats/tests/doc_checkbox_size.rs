use std::io::{Cursor, Write};

#[test]
fn checkbox_uses_the_instruction_size() {
    // Arial at 18pt in the instruction, 11pt at the form data marker. Word gives the
    // field 20.66pt (18pt Arial) instead of 12.62pt (11pt Arial).
    let text = b"\x13 FORMCHECKBOX \x01\x15\r";
    let at = 2048 + text.iter().position(|&c| c == 1).unwrap() as u32;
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
    chp[..12].copy_from_slice(&le(&[2048, at, end]));
    chp[12..14].copy_from_slice(&[20, 24]);
    chp[40..45].copy_from_slice(&[4, 0x43, 0x4A, 36, 0]);
    chp[48..53].copy_from_slice(&[4, 0x43, 0x4A, 22, 0]);
    chp[511] = 2;
    word[3072..3080].copy_from_slice(&table[..8]);
    word[3583] = 1;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "form.doc").unwrap();
    let p = doc.body[0].as_para().unwrap();
    assert_eq!(p.objects.len(), 1);
    assert_eq!(p.runs[0].props.size, Some(36));
}

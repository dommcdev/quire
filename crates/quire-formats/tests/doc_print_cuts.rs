use std::io::{Cursor, Write};

#[test]
fn binary_print_cuts_count_paragraph_marks() {
    // In Word's PDFs of .doc files with 55-character paragraphs, the text operations in
    // paragraphs 10, 19 and 28 start again at characters 8, 16 and 24 (zero-based).
    let paragraph = "abcdef ghijkl mnopqr stuvwx ABCDEF GHIJKL MNOPQR STUVWX";
    assert_eq!(paragraph.len(), 55);
    let text = format!("{paragraph}\r").repeat(30);
    let mut word = vec![0u8; 2048];
    for (at, value) in [
        (0, 0xA5ECu16),
        (2, 193),
        (0x18, 2048),
        (0x20, 14),
        (0x3E, 22),
        (0x4C, text.len() as u16),
    ] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(text.bytes());
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    file.create_stream("/WordDocument")
        .unwrap()
        .write_all(&word)
        .unwrap();
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "print-cuts.doc").unwrap();
    let cuts: Vec<_> = doc
        .body
        .iter()
        .enumerate()
        .flat_map(|(index, block)| {
            let p = block.as_para().unwrap();
            assert_eq!(p.text, paragraph);
            p.runs[..p.runs.len() - 1]
                .iter()
                .map(move |r| (index, r.end))
        })
        .collect();
    assert_eq!(cuts, [(9, 8), (18, 16), (27, 24)]);
}

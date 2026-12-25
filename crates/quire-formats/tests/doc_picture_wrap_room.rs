use std::io::Write as _;

use quire_model::{Inline, Wrap, units};

fn record(ty: u16, options: u16, body: &[u8]) -> Vec<u8> {
    let mut out = [options, ty].map(u16::to_le_bytes).concat();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

#[test]
fn square_picture_wrap_includes_half_a_pixel() {
    // A picture frame without a stroke, 7 twips below its paragraph's top.
    let mut table = [0u32, 2, 1, 0, 7, 2850, 2857].map(u32::to_le_bytes).concat();
    table.extend([0x54, 0, 0, 0, 0, 0]);
    let drawings = table.len();
    let mut entry = vec![0; 36];
    entry.extend(record(0xF01E, 0x6E00, &[0; 18]));
    let store = record(0xF001, 0x1F, &record(0xF007, 0x62, &entry));
    table.extend(record(0xF000, 15, &store));
    table.push(0);
    let mut shape = record(0xF00A, 0x4B2, &[1, 0, 0, 0, 0, 0, 0, 0]);
    shape.extend(record(0xF00B, 0x13, &[4, 0x41, 1, 0, 0, 0]));
    table.extend(record(0xF002, 15, &record(0xF004, 15, &shape)));

    let mut word = vec![0u8; 2050];
    for (at, value) in [
        (0, 0xA5ECu16),
        (2, 193),
        (0x18, 2048),
        (0x20, 14),
        (0x3E, 22),
        (0x4C, 2),
    ] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    for (i, start, end) in [(40, 0, drawings), (50, drawings, table.len())] {
        let at = 0x9A + i * 8;
        word[at..at + 8].copy_from_slice(
            &[start as u32, (end - start) as u32]
                .map(u32::to_le_bytes)
                .concat(),
        );
    }
    word[2048..].copy_from_slice(b"\x08\r");
    let mut file = cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "offset.doc").unwrap();
    let [Inline::Image(image)] = &doc.body[0].as_para().unwrap().objects[..] else {
        panic!("expected picture")
    };
    let a = image.anchor.as_ref().unwrap();
    assert_eq!(a.wrap, Wrap::Square);
    // Word wraps the previous line at +7 twips, but not at +8. Text on the
    // right starts 9.375 pt beyond the frame, including the default 9 pt gap.
    assert!(a.dist[0] > a.y && a.dist[0] < 8 * 635);
    assert_eq!(a.dist[3], units::pt_to_emu(9.375));
}

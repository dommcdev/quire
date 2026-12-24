//! Text in metafiles hangs from its font's ascent in whole units, hinted as GDI does, and a font
//! asked for by its cell's height is the largest that fits (measured in Word).

fn record(out: &mut Vec<u8>, kind: u32, body: &[i32]) {
    out.extend(kind.to_le_bytes());
    out.extend((8 + body.len() as u32 * 4).to_le_bytes());
    out.extend(body.iter().flat_map(|v| v.to_le_bytes()));
}

/// The size and `y` of a letter at 100 in a font of this height.
fn drawn(face: &str, height: i32, align: i32) -> (f64, f64) {
    let mut b = Vec::new();
    let mut head = vec![0, 0, 199, 199, 0, 0, 5292, 5292, 0x464D_4520, 0x10000, 0, 0, 2, 0, 0, 0, 1920, 1080, 508, 286];
    head.extend([0; 3]);
    record(&mut b, 1, &head);
    let mut font = vec![1, height, 0, 0, 0, 400, 0, 0];
    let mut name: Vec<u16> = face.encode_utf16().collect();
    name.resize(32, 0);
    font.extend(name.chunks(2).map(|c| c[0] as i32 | (c[1] as i32) << 16));
    record(&mut b, 82, &font);
    record(&mut b, 37, &[1]);
    record(&mut b, 22, &[align]);
    record(&mut b, 84, &[0, 0, 0, 0, 1, 1f32.to_bits() as i32, 1f32.to_bits() as i32, 10, 100, 1, 76, 0, 0, 0, -1, -1, 80, 'A' as i32, 8]);
    record(&mut b, 14, &[0, 16, 20]);
    let svg = quire_formats::metafile::to_svg(&b).unwrap();
    let text = &svg[svg.find("<text").expect("text")..];
    let of = |key: &str| text.split_once(key).unwrap().1.split('"').next().unwrap().parse().unwrap();
    (of(" font-size=\""), of(" y=\""))
}

#[test]
fn text_hangs_from_whole_ascents() {
    for (face, height, align, word) in [
        ("Arial", -13, 0, (13.0, 113.0)),
        ("Arial", -14, 0, (14.0, 113.0)),
        ("Times New Roman", -9, 0, (9.0, 110.0)),
        ("Calibri", -20, 0, (20.0, 119.0)),
        ("Tahoma", -24, 0, (24.0, 124.0)),
        ("Arial", -13, 24, (13.0, 100.0)),
        ("Arial", -13, 8, (13.0, 98.0)),
        ("Arial", 24, 0, (21.0, 119.0)),
        ("Calibri", 32, 0, (26.0, 125.0)),
    ] {
        assert_eq!(drawn(face, height, align), word, "{face} {height} {align}");
    }
}

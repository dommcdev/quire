//! Pattern fills (`a:pattFill`), as Word prints them: a tile of 8 by 8 dots, 6 points wide, repeated
//! from the page's corner however its shape lies or is turned (all measured in Word).

/// How the names of patterns' tiles in the document's media start: they aren't saved.
pub(super) const PREFIX: &str = "quire-pattern-";

/// The tile's width and height in points.
pub(super) const SIZE: f32 = 6.0;

/// The tile (PNG) of a preset pattern in its two colours (`0xRRGGBBAA`).
pub(super) fn tile(preset: &str, fore: u32, back: u32) -> Option<Vec<u8>> {
    let dots = dots(preset);
    let on = |x: u32, y: u32| dots >> (63 - (y % 8 * 8 + x % 8)) & 1 == 1;
    // Thin diagonals are smoothed: the dots on them aren't quite solid, those beside them tinted.
    let smooth = matches!(preset, "dnDiag" | "upDiag" | "diagCross");
    let img = image::RgbaImage::from_fn(16, 16, |x, y| {
        let (x, y) = (x / 2, y / 2);
        let share = match (on(x, y), smooth) {
            (true, false) => 255,
            (false, false) => 0,
            (true, true) => 233,
            (false, true) if on(x + 1, y) || on(x + 7, y) => 63,
            (false, true) => 0,
        };
        let (f, b) = (fore.to_be_bytes(), back.to_be_bytes());
        image::Rgba([0, 1, 2, 3].map(|i| ((f[i] as u32 * share + b[i] as u32 * (255 - share) + 127) / 255) as u8))
    });
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// The foreground's dots, a byte for each row from the top, its high bit on the left.
fn dots(preset: &str) -> u64 {
    match preset {
        "pct10" => 0x8000080080000800,
        "pct20" => 0x8800220088002200,
        "pct25" => 0x8822882288228822,
        "pct30" => 0xAA44AA11AA44AA11,
        "pct40" => 0xAA55AA51AA55AA15,
        "pct50" => 0xAA55AA55AA55AA55,
        "pct60" => 0xEE55BB55EE55BB55,
        "pct70" => 0x77DD77DD77DD77DD,
        "pct75" => 0x77FFDDFF77FFDDFF,
        "pct80" => 0xEFFFFEFFEFFFFEFF,
        "pct90" => 0xFFFFFFF7FFFFFF7F,
        "horz" => 0xFF00000000000000,
        "vert" => 0x8080808080808080,
        "ltHorz" => 0xFF000000FF000000,
        "ltVert" => 0x8888888888888888,
        "dkHorz" => 0xFFFF0000FFFF0000,
        "dkVert" => 0xCCCCCCCCCCCCCCCC,
        "narHorz" => 0xFF00FF00FF00FF00,
        "narVert" => 0x5555555555555555,
        "dashHorz" => 0xF00000000F000000,
        "dashVert" => 0x8080808008080808,
        "cross" => 0xFF80808080808080,
        "dnDiag" => 0x8040201008040201,
        "upDiag" => 0x0102040810204080,
        "ltDnDiag" => 0x8844221188442211,
        "ltUpDiag" => 0x1122448811224488,
        "dkDnDiag" => 0xCC663399CC663399,
        "dkUpDiag" => 0x3366CC993366CC99,
        "wdDnDiag" => 0xC1E070381C0E0783,
        "wdUpDiag" => 0x83070E1C3870E0C1,
        "dashDnDiag" => 0x0000884422110000,
        "dashUpDiag" => 0x0000112244880000,
        "diagCross" => 0x8142241818244281,
        "smCheck" => 0x9966669999666699,
        "lgCheck" => 0xF0F0F0F00F0F0F0F,
        "smGrid" => 0xFF888888FF888888,
        "lgGrid" => 0xFF80808080808080,
        "dotGrid" => 0xAA00800080008000,
        "smConfetti" => 0x8008400210012004,
        "lgConfetti" => 0xB130031BD8C00C8D,
        "horzBrick" => 0xFF808080FF080808,
        "diagBrick" => 0x0102040818244281,
        "solidDmnd" => 0x10387CFE7C381000,
        "openDmnd" => 0x8244281028448201,
        "dotDmnd" => 0x8000220008002200,
        "plaid" => 0xAA55AA55F0F0F0F0,
        "sphere" => 0x77898F8F7798F8F8,
        "weave" => 0x8854224588142251,
        "divot" => 0x0010081000800180,
        "shingle" => 0x038448300C020101,
        "wave" => 0x001825C0001825C0,
        "trellis" => 0xFF66FF99FF66FF99,
        "zigZag" => 0x8142241881422418,
        // (Also when none is given.)
        _ => 0x8000000008000000, // pct5
    }
}

//! Letter widths and line heights of fonts that come with Office or that Word downloads, for text
//! in them set in a stand-in (from the fonts Word puts in its PDFs; metrics only).
use std::ops::RangeInclusive;
use std::sync::{LazyLock, OnceLock};

/// A font a line: `name|ascent|descent|regular|bold|italic|bold italic`, heights in 2048ths (as
/// measured in Word). A face holds two digits for each of `CHARS`, one more than its width in
/// 2048ths or 0 where the font hasn't the character. An empty face has the widths of the regular
/// one, and an empty bold italic those of the bold one, or of the italic one if that's empty too.
const TABLE: &str = include_str!("office_fonts.txt");

const CHARS: [RangeInclusive<u16>; 26] = [
    0x0020..=0x007E, 0x00A1..=0x00AC, 0x00AE..=0x017F, 0x0192..=0x0192, 0x0218..=0x021B, 0x2013..=0x2014, 0x2018..=0x201A,
    0x201C..=0x201E, 0x2020..=0x2022, 0x2026..=0x2026, 0x2030..=0x2030, 0x2039..=0x203A, 0x20AC..=0x20AC, 0x2122..=0x2122,
    // (East Asian fonts only.)
    0x2025..=0x2025, 0x203B..=0x203B, 0x2190..=0x2193, 0x2219..=0x2219, 0x25A0..=0x25A1, 0x25B2..=0x25B2, 0x25BC..=0x25BC,
    // (Proportional Japanese fonts only.)
    0x3000..=0x3002, 0x3008..=0x3011, 0x3014..=0x3015, 0x3041..=0x30FE, 0xFF01..=0xFF9F,
];

struct Font {
    name: &'static str,
    line: &'static str,
    metrics: OnceLock<Metrics>,
}

struct Metrics {
    vertical: (u16, u16),
    /// Each face's sorted characters and widths.
    faces: [Vec<(u16, u16)>; 4],
}

static FONTS: LazyLock<Vec<Font>> = LazyLock::new(|| {
    let font = |line: &'static str| Some(Font { name: line.split('|').next()?, line, metrics: OnceLock::new() });
    TABLE.lines().filter_map(font).collect()
});

/// The key of the font called `name` (any case), if it's here.
pub(crate) fn key(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    FONTS.binary_search_by(|f| f.name.cmp(&name)).ok().map(|i| FONTS[i].name)
}

/// The ascent and descent of a font, and the widths of its regular, bold, italic and bold italic face.
pub(crate) fn lookup(key: &str) -> Option<((u16, u16), [&'static [(u16, u16)]; 4])> {
    let font = &FONTS[FONTS.binary_search_by(|f| f.name.cmp(key)).ok()?];
    let m = font.metrics.get_or_init(|| decode(font.line));
    Some((m.vertical, std::array::from_fn(|i| &*m.faces[i])))
}

/// The digits are the characters from `#` to `~` but for the backslash and the bar.
pub(crate) fn digit(b: u8) -> u16 {
    (b - b'#') as u16 - (b > b'\\') as u16 - (b > b'|') as u16
}

/// The sorted characters and widths of a face.
pub(crate) fn widths(chars: &[RangeInclusive<u16>], s: &str) -> Vec<(u16, u16)> {
    let widths = s.as_bytes().chunks_exact(2).map(|d| digit(d[0]) * 90 + digit(d[1]));
    chars.iter().cloned().flatten().zip(widths).filter(|w| w.1 > 0).map(|(c, w)| (c, w - 1)).collect()
}

fn decode(line: &str) -> Metrics {
    let mut parts = line.split('|').skip(1);
    let mut height = || parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let vertical = (height(), height());
    let face = |s: &str| widths(&CHARS, s);
    let mut faces: [Vec<(u16, u16)>; 4] = std::array::from_fn(|_| parts.next().map(face).unwrap_or_default());
    let slanted = if faces[1].is_empty() { 2 } else { 1 };
    for (i, like) in [(3, slanted), (1, 0), (2, 0), (3, 1)] {
        if faces[i].is_empty() {
            faces[i] = faces[like].clone();
        }
    }
    Metrics { vertical, faces }
}

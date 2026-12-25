//! Latin pair adjustments for text set in a stand-in, from the requested fonts' GPOS kern
//! lookups (or legacy kern tables for Garamond and Franklin Gothic Medium).
use std::collections::HashMap;
use std::sync::LazyLock;

/// Four lines a face: `name|face` (regular, bold, italic, bold italic), the letters kerned alike as
/// the first of a pair, those alike as the second (each a tab apart), and for each first group two
/// digits for each second one: 4050 and the amount in 2048ths of an em, in digits as `office_fonts` has.
const TABLE: &str = include_str!("font_kerns.txt");

struct Face {
    first: HashMap<char, usize>,
    second: HashMap<char, usize>,
    seconds: usize,
    pairs: &'static [u8],
}

static FACES: LazyLock<HashMap<(&'static str, u8), Face>> = LazyLock::new(|| {
    let lines: Vec<&'static str> = TABLE.lines().collect();
    let groups = |line: &'static str| {
        line.split('\t')
            .enumerate()
            .flat_map(|(i, g)| g.chars().map(move |c| (c, i)))
            .collect()
    };
    let face = |l: &[&'static str]| Face {
        first: groups(l[1]),
        second: groups(l[2]),
        seconds: l[2].split('\t').count(),
        pairs: l[3].as_bytes(),
    };
    lines
        .chunks_exact(4)
        .map(|l| {
            let (name, index) = l[0].split_once('|').unwrap();
            ((name, index.parse().unwrap()), face(l))
        })
        .collect()
});

/// How much further `b` is from an `a` before it (em) in the font of this key.
pub(crate) fn pair(key: Option<&str>, bold: bool, italic: bool, a: char, b: char) -> f32 {
    let Some(name) = key else { return 0.0 };
    // All four Palatino faces share pairs. Word leaves Segoe UI italics unkerned
    // despite their legacy kern tables, so a missing face must not inherit regular pairs.
    let index = match name {
        "aptos display" | "franklin gothic medium" | "palatino linotype" => 0,
        "calibri light" => 2 * italic as u8,
        "garamond" if bold => 1,
        _ => bold as u8 + 2 * italic as u8,
    };
    let Some(f) = FACES.get(&(name, index)) else {
        return 0.0;
    };
    let amount = || {
        let at = 2 * (f.first.get(&a)? * f.seconds + f.second.get(&b)?);
        let digit = |at: usize| crate::office_fonts::digit(f.pairs[at]) as f32;
        Some((digit(at) * 90.0 + digit(at + 1) - 4050.0) / 2048.0)
    };
    amount().unwrap_or(0.0)
}

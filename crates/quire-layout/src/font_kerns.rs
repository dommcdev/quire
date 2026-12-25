//! The kerning of fonts Word kerns by itself (new documents are in Aptos, kerned, and titles were in
//! Calibri Light), and of Constantia, for text in them set in a stand-in.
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

static FACES: LazyLock<HashMap<&'static str, Face>> = LazyLock::new(|| {
    let lines: Vec<&'static str> = TABLE.lines().collect();
    let groups = |line: &'static str| line.split('\t').enumerate().flat_map(|(i, g)| g.chars().map(move |c| (c, i))).collect();
    let face = |l: &[&'static str]| Face {
        first: groups(l[1]),
        second: groups(l[2]),
        seconds: l[2].split('\t').count(),
        pairs: l[3].as_bytes(),
    };
    lines.chunks_exact(4).map(|l| (l[0], face(l))).collect()
});

/// How much further `b` is from an `a` before it (em) in the font of this key.
pub(crate) fn pair(key: Option<&str>, bold: bool, italic: bool, a: char, b: char) -> f32 {
    let name = match key {
        Some(k @ ("aptos" | "aptos display" | "calibri light" | "constantia")) => k,
        _ => return 0.0,
    };
    // (A face that isn't here is kerned as the regular one, or the italic one.)
    let faces = [bold as usize + 2 * italic as usize, 2 * italic as usize, 0];
    let Some(f) = faces.iter().find_map(|i| FACES.get(&*format!("{name}|{i}"))) else { return 0.0 };
    let amount = || {
        let at = 2 * (f.first.get(&a)? * f.seconds + f.second.get(&b)?);
        let digit = |at: usize| crate::office_fonts::digit(f.pairs[at]) as f32;
        Some((digit(at) * 90.0 + digit(at + 1) - 4050.0) / 2048.0)
    };
    amount().unwrap_or(0.0)
}

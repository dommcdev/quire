//! Latin pair adjustments for text set in a stand-in, from the requested fonts' GPOS kern
//! lookups (or legacy kern tables for Garamond and Franklin Gothic Medium).
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

/// Four lines a face: `name|face` (regular, bold, italic, bold italic), the letters kerned alike as
/// the first of a pair, those alike as the second (each a tab apart), and for each first group two
/// digits for each second one: 4050 and the amount in 2048ths of an em, in digits as `office_fonts` has.
const TABLE: &str = include_str!("font_kerns.txt");
const LEGACY_TABLE: &str = include_str!("font_kerns_legacy.txt");

struct Face {
    first: HashMap<char, usize>,
    second: HashMap<char, usize>,
    seconds: usize,
    pairs: &'static [u8],
}

type Lines = [&'static str; 3];

type Faces = HashMap<(&'static str, u8), (Lines, OnceLock<Face>)>;

static FACES: LazyLock<Faces> = LazyLock::new(|| faces(TABLE));
static LEGACY_FACES: LazyLock<Faces> = LazyLock::new(|| faces(LEGACY_TABLE));

fn faces(table: &'static str) -> Faces {
    let lines: Vec<_> = table.lines().collect();
    let face = |l: &[&'static str]| {
        let (name, index) = l[0].split_once('|').unwrap();
        ((name, index.parse().unwrap()), ([l[1], l[2], l[3]], OnceLock::new()))
    };
    lines.chunks_exact(4).map(face).collect()
}

fn decode(l: &Lines) -> Face {
    let groups = |line: &'static str| line.split('\t').enumerate().flat_map(|(i, g)| g.chars().map(move |c| (c, i))).collect();
    Face { first: groups(l[0]), second: groups(l[1]), seconds: l[1].split('\t').count(), pairs: l[2].as_bytes() }
}

/// Whether the kerning of the font of this key is known, so the font drawn mustn't add its own.
pub(crate) fn known(key: &str) -> bool {
    crate::word_fonts::key(key).is_some() || FACES.keys().any(|f| f.0 == key)
}

/// Whether the font of this key has only an old `kern` table, which Word leaves alone where ligatures
/// are on (measured in Word for Tahoma).
pub(crate) fn is_old(key: &str) -> bool {
    matches!(key, "tahoma" | "arial narrow" | "century" | "garamond" | "segoe ui symbol") || key.starts_with("microsoft yahei")
}

/// Faces for which Word's legacy kerning has been checked against the TrueType table.
pub(crate) fn has_legacy(key: &str) -> bool {
    LEGACY_FACES.contains_key(&(key, 0))
}

/// How much further `b` is from an `a` before it (em) in the font of this key.
pub(crate) fn pair(key: Option<&str>, bold: bool, italic: bool, legacy: bool, a: char, b: char) -> f32 {
    let Some(name) = key else { return 0.0 };
    // Faces Word makes itself are kerned as the one they're made from. (It leaves Segoe UI's italics
    // unkerned despite their pairs, so a missing face mustn't take the regular one's.)
    let index = bold as u8 + 2 * italic as u8;
    let index = crate::word_fonts::made_from(name, bold, italic).unwrap_or(match name {
        "franklin gothic medium" => 2 * italic as u8,
        _ => index,
    });
    let table = if legacy { &*LEGACY_FACES } else { &*FACES };
    let Some((lines, face)) = table.get(&(name, index)) else {
        return 0.0;
    };
    let f = face.get_or_init(|| decode(lines));
    let amount = || {
        let at = 2 * (f.first.get(&a)? * f.seconds + f.second.get(&b)?);
        let digit = |at: usize| crate::office_fonts::digit(f.pairs[at]) as f32;
        Some((digit(at) * 90.0 + digit(at + 1) - 4050.0) / 2048.0)
    };
    amount().unwrap_or(0.0)
}

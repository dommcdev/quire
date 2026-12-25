//! Widths of the Greek, Cyrillic and Vietnamese letters of Word's fonts, for text in them set in a
//! stand-in (from the fonts Word puts in its PDFs; metrics only).
use crate::office_fonts::widths;
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::{LazyLock, OnceLock};

/// A font a line: `name|regular|bold|italic|bold italic`, faces as in `office_fonts` but of `CHARS`,
/// without those after the last one the font has.
const TABLE: &str = include_str!("greek_cyrillic.txt");

const CHARS: [RangeInclusive<u16>; 9] = [
    0x01A0..=0x01A1, 0x01AF..=0x01B0, 0x0384..=0x038A, 0x038C..=0x038C, 0x038E..=0x03A1, 0x03A3..=0x03CE, 0x0400..=0x045F,
    0x0490..=0x04F9, 0x1EA0..=0x1EF9,
];

type Faces = [Vec<(u16, u16)>; 4];

static FONTS: LazyLock<HashMap<&'static str, (&'static str, OnceLock<Faces>)>> =
    LazyLock::new(|| TABLE.lines().filter_map(|l| l.split_once('|')).map(|(name, faces)| (name, (faces, OnceLock::new()))).collect());

/// Word's PDFs for all four faces: `name|G` (Greek) or `name|GC` (also Cyrillic),
/// followed by Greek letters the family itself draws in at least one face.
/// Some families lack just one script; a missing width alone doesn't imply Cambria.
static CAMBRIA: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    include_str!("cambria_fallback.txt")
        .lines()
        .filter_map(|l| l.split_once('|'))
        .collect()
});

pub(crate) fn takes_from_cambria(key: &str, ch: char) -> bool {
    match ch {
        'Ά'..='ώ' if ch.is_alphabetic() => CAMBRIA.get(key).is_some_and(|s| !s.contains(ch)),
        'Ѐ'..='џ' => CAMBRIA.get(key).is_some_and(|s| s.starts_with("GC")),
        _ => false,
    }
}

/// The width (2048ths of an em) of `c` in the given face of the font of this key.
pub(crate) fn width(key: &str, bold: bool, italic: bool, c: u16) -> Option<u16> {
    if !CHARS.iter().any(|r| r.contains(&c)) {
        return None;
    }
    let (line, faces) = FONTS.get(key)?;
    let faces = faces.get_or_init(|| {
        let part = |i: usize| line.split('|').nth(i).filter(|s| !s.is_empty());
        let face = |s: Option<&str>| widths(&CHARS, s.unwrap_or_default());
        [face(part(0)), face(part(1).or(part(0))), face(part(2).or(part(0))), face(part(3).or(part(1)).or(part(0)))]
    });
    let face = &faces[bold as usize + 2 * italic as usize];
    face.binary_search_by_key(&c, |w| w.0).ok().map(|i| face[i].1)
}

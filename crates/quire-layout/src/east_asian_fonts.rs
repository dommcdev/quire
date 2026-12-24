//! Letter widths of Chinese, Japanese and Korean fonts, for text in them set in a stand-in (from the
//! fonts Word puts in its PDFs; metrics only). Other letters of theirs are an em wide.
use std::ops::RangeInclusive;
use std::sync::LazyLock;

use crate::office_fonts::widths;

/// A font a line: `name|widths` of `CHARS`, as in `office_fonts`.
const TABLE: &str = include_str!("east_asian_fonts.txt");

#[rustfmt::skip]
const CHARS: &[RangeInclusive<u16>] = &[
    0x0020..=0x007E, 0x00A1..=0x00AC, 0x00AE..=0x017F, 0x0192..=0x0192, 0x0391..=0x03A1, 0x03A3..=0x03A9, 0x03B1..=0x03C9, 0x0401..=0x0401, 0x0410..=0x044F, 0x0451..=0x0451, 0x2010..=0x2016, 0x2018..=0x201E, 0x2020..=0x2022, 0x2025..=0x2026, 0x2030..=0x2033, 0x203B..=0x203B, 0x20AC..=0x20AC, 0x2103..=0x2103, 0x2116..=0x2122, 0x2160..=0x216B, 0x2170..=0x2179, 0x2190..=0x2193, 0x2200..=0x2265, 0x2460..=0x2473, 0x25A0..=0x25EF, 0x2605..=0x2606, 0x3000..=0x301F, 0x3041..=0x3094, 0x309B..=0x309E, 0x30A1..=0x30FE, 0x3231..=0x3239, 0x32A4..=0x32A8, 0xFF01..=0xFF9F, 0xFFE0..=0xFFE6,
];

static FONTS: LazyLock<Vec<(&'static str, Vec<(u16, u16)>)>> =
    LazyLock::new(|| TABLE.lines().filter_map(|l| l.split_once('|')).map(|(name, s)| (name, widths(CHARS, s))).collect());

/// The widths of all the faces of a font.
pub(crate) fn lookup(key: &str) -> Option<&'static [(u16, u16)]> {
    FONTS.iter().find(|f| f.0 == key).map(|f| &f.1[..])
}

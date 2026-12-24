//! Letter widths of Word's Arabic fonts, for text in them set in Arial (from the fonts Word puts in
//! its PDFs; metrics only).
use std::ops::Range;

use crate::office_fonts::digit;

/// A font a line: `name|regular|bold`. A face holds two digits, as those of `office_fonts`, for the
/// isolated, final, initial and medial form of each of `LETTERS`, for the isolated and final form
/// of lam with each of `ALEFS`, and for each of `OTHERS`.
const TABLE: &str = include_str!("arabic_widths.txt");
const LETTERS: &str = "ءآأؤإئابةتثجحخدذرزسشصضطظعغفقكلمنهوىيٱپچژکگی";
const ALEFS: &str = "اأإآ";
const OTHERS: &str = "٠١٢٣٤٥٦٧٨٩،؛؟ـ";

/// Whether the letter joins the next one, not just the one before.
fn joins_next(c: char) -> bool {
    c == 'ـ' || LETTERS.contains(c) && !"ءآأؤإاةدذرزوٱژ".contains(c)
}

pub(crate) fn is_mark(c: char) -> bool {
    matches!(c, '\u{64B}'..='\u{65F}' | '\u{670}' | '\u{6D6}'..='\u{6DC}' | '\u{6DF}'..='\u{6E4}' | '\u{6E7}' | '\u{6E8}' | '\u{6EA}'..='\u{6ED}')
}

/// The advance (em) in the Arabic font `key` of the letter at `at` in `text` with its marks, as it
/// joins the ones around it. Lam and alef, one glyph, have half its width each; the flag tells.
pub(crate) fn advance(key: &str, bold: bool, text: &str, at: Range<usize>) -> Option<(f32, bool)> {
    let mut chars = text[at.clone()].chars();
    let c = chars.next()?;
    if !chars.all(is_mark) {
        return None;
    }
    let mut faces = TABLE.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('|'))?.split('|');
    let face = faces.nth(bold as usize)?.as_bytes();
    let width = |i: usize| (digit(face[2 * i]) * 90 + digit(face[2 * i + 1])).checked_sub(1).map(|w| w as f32 / 2048.0);
    let place = |s: &str, c: char| s.chars().position(|x| x == c);
    let forms = LETTERS.chars().count() * 4;
    let Some(letter) = place(LETTERS, c) else {
        return Some((width(forms + 8 + place(OTHERS, c)?)?, false));
    };
    let mut before = text[..at.start].chars().rev().filter(|&c| !is_mark(c));
    let last = before.next();
    let joined = |c: Option<char>| c.is_some_and(joins_next);
    let next = text[at.end..].chars().find(|&c| !is_mark(c));
    if let (Some(alef), true) = (next.and_then(|n| place(ALEFS, n)), c == 'ل') {
        return Some((width(forms + 2 * alef + joined(last) as usize)? / 2.0, true));
    }
    if let (Some(alef), Some('ل')) = (place(ALEFS, c), last) {
        return Some((width(forms + 2 * alef + joined(before.next()) as usize)? / 2.0, true));
    }
    let after = joins_next(c) && next.is_some_and(|n| n == 'ـ' || n != 'ء' && LETTERS.contains(n));
    let form = (joined(last) && c != 'ء') as usize + 2 * after as usize;
    Some((width(4 * letter + form)?, false))
}

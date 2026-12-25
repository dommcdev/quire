//! Letter widths of Word's Arabic fonts, for text in them set in Arial (from the fonts Word puts in
//! its PDFs; metrics only).
use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use crate::arabic_widths::{is_mark, joins, joins_next};
use crate::office_fonts::digit;

/// A font a line: `name|regular|bold`. A face holds two digits, as those of `office_fonts`, for the
/// isolated, final, initial and medial form of each of `LETTERS`, for the isolated and final form
/// of lam with each of `ALEFS`, and for each of `OTHERS`.
const TABLE: &str = include_str!("arabic_fonts.txt");
const LETTERS: &str = "ءآأؤإئابةتثجحخدذرزسشصضطظعغفقكلمنهوىيٱپچژکگی";
const ALEFS: &str = "اأإآ";
const OTHERS: &str = "٠١٢٣٤٥٦٧٨٩،؛؟ـ";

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
    // (A tatweel joins on both sides.)
    let joined = |c: Option<char>| c.is_some_and(joins_next);
    let next = text[at.end..].chars().find(|&c| !is_mark(c));
    if let (Some(alef), true) = (next.and_then(|n| place(ALEFS, n)), c == 'ل') {
        return Some((width(forms + 2 * alef + joined(last) as usize)? / 2.0, true));
    }
    if let (Some(alef), Some('ل')) = (place(ALEFS, c), last) {
        return Some((width(forms + 2 * alef + joined(before.next()) as usize)? / 2.0, true));
    }
    let after = joins_next(c) && next.is_some_and(joins);
    let form = (joined(last) && joins(c)) as usize + 2 * after as usize;
    let mut em = width(4 * letter + form)?;
    // Traditional Arabic combines some initial pairs into a narrower ligature.
    // Share the reduction across the two letters the stand-in draws separately.
    if key == "traditional arabic" {
        if let Some(w) = traditional_lam(text, at.start, c, form, bold) {
            return Some((w, false));
        }
        let pair = if form == 2 {
            next.map(|n| {
                let tail = text[at.end..].chars().filter(|&c| !is_mark(c)).nth(1);
                (c, n, joins_next(n) && tail.is_some_and(joins))
            })
        } else if form & 1 != 0 && !joined(before.next()) {
            last.map(|l| (l, c, after))
        } else {
            None
        };
        if let Some((a, b, medial)) = pair {
            em -= traditional_ligature(a, b, medial, bold) / 2.0;
        }
    }
    Some((em, false))
}

// Word sets لله as one glyph, including an isolated preceding alef in الله.
fn traditional_lam(text: &str, start: usize, c: char, form: usize, bold: bool) -> Option<f32> {
    let offset = match (c, form) {
        ('ا', 0) | ('ل', 2) => 0,
        ('ل', 3) => 1,
        ('ه', 1) => 2,
        _ => return None,
    };
    let mut before = text[..start].char_indices().rev().filter(|&(_, c)| !is_mark(c));
    let mut first = start;
    for _ in 0..offset {
        first = before.next()?.0;
    }
    let mut tail = text[first..].chars().filter(|&c| !is_mark(c));
    let letters = if c == 'ا' { "الله" } else { "لله" };
    if !letters.chars().all(|c| tail.next() == Some(c)) || tail.next().is_some_and(joins) {
        return None;
    }
    let prev = before.next();
    if prev.is_some_and(|(_, c)| joins_next(c)) {
        return None;
    }
    // A mark between the letters leaves the alef separate.
    let alef = if c == 'ا' {
        Some(first)
    } else if let Some((i, 'ا')) = prev {
        (!before.next().is_some_and(|(_, c)| joins_next(c))).then_some(i)
    } else {
        None
    };
    let units = if alef.is_some_and(|i| text[i..].starts_with("الله")) {
        (if bold { 1416.0 } else { 1319.0 }) / 4.0
    } else if c == 'ا' {
        return None;
    } else {
        (if bold { 1170.0 } else { 1098.0 }) / 3.0
    };
    Some(units / 2048.0)
}

/// Reduction from the two individual forms, in 2048ths of an em (measured in Word
/// with and without a following tatweel). The second letter is medial if it joins on.
fn traditional_ligature(a: char, b: char, medial: bool, bold: bool) -> f32 {
    let (regular, heavy) = match (a, b, medial) {
        ('ب' | 'ت' | 'ث' | 'ن' | 'ي', 'م', false) => (185, 246),
        ('ب' | 'ن', 'ى' | 'ي', false) | ('ت', 'ي', false) | ('ي', 'ى', false) => (267, 303),
        ('ف', 'ى' | 'ي', false) => (343, 442),
        ('ل', 'ج' | 'ح' | 'خ', false) => (304, 309),
        ('ل', 'م', false) => (384, 510),
        ('ل', 'ى' | 'ي', false) => (230, 303),
        ('ب' | 'ت' | 'ن' | 'ي', 'ج' | 'ح' | 'خ', true) => (535, 574),
        ('ب', 'م', true) => (512, 462),
        ('ت' | 'ث' | 'ن' | 'ي', 'م', true) => (512, 493),
        ('ب' | 'ت' | 'ن', 'ه', true) => (287, 297),
        ('ج' | 'ح' | 'خ', 'م', true) => (614, 531),
        ('س' | 'ش', 'م', true) => (660, 680),
        ('ل', 'ج' | 'ح' | 'خ', true) => (444, 470),
        ('ل', 'م', true) => (590, 541),
        ('ل', 'ه', true) => (345, 382),
        ('م', 'ج' | 'ح' | 'خ', true) => (762, 734),
        ('م', 'م', true) => (663, 650),
        ('ه', 'م', true) => (563, 412),
        _ => (0, 0),
    };
    (if bold { heavy } else { regular }) as f32 / 2048.0
}

/// The kerning of these fonts between letters that don't join, a line for first letters kerned
/// alike: `name|faces|letters|amount and the second letters|...` (faces 0 regular, 1 bold; amounts
/// in 2048ths of an em). A tatweel is on the side where a letter is joined, `ﻻ` is any lam and alef
/// (measured in Word, which kerns them whatever `w:kern` and the compatibility mode are).
const KERNS: &str = include_str!("arabic_kerns.txt");

/// A letter, and whether it's joined on the side away from the pair.
type Form = (char, bool);

static PAIRS: LazyLock<HashMap<&str, HashMap<(bool, Form, Form), f32>>> = LazyLock::new(|| {
    let mut out: HashMap<_, HashMap<_, _>> = HashMap::new();
    for line in KERNS.lines() {
        let mut parts = line.split('|');
        let (Some(name), Some(faces), Some(first)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let firsts = || first.char_indices().filter(|c| c.1 != 'ـ').map(|(i, c)| (c, first[..i].ends_with('ـ')));
        for part in parts {
            let (amount, second) = part.split_at(part.find(|c: char| c != '-' && !c.is_ascii_digit()).unwrap_or(part.len()));
            let em = amount.parse::<f32>().unwrap_or(0.0) / 2048.0;
            for (i, b) in second.char_indices().filter(|c| c.1 != 'ـ') {
                let b = (b, second[i + b.len_utf8()..].starts_with('ـ'));
                for (a, face) in firsts().flat_map(|a| faces.chars().map(move |f| (a, f == '1'))) {
                    out.entry(name).or_default().insert((face, a, b), em);
                }
            }
        }
    }
    out
});

/// How much further the letter at `at` in `text` is from the one before it (em) in the Arabic font
/// `key`. Lam and alef's is lam's.
pub(crate) fn kern(key: &str, bold: bool, text: &str, at: usize) -> f32 {
    let Some(pairs) = PAIRS.get(key) else { return 0.0 };
    let mut before = text[..at].chars().rev().filter(|&c| !is_mark(c));
    let mut after = text[at..].chars();
    let (Some(mut c), Some(next)) = (before.next(), after.next()) else { return 0.0 };
    if is_mark(next) || joins_next(c) && joins(next) {
        return 0.0;
    }
    let mut after = after.filter(|&c| !is_mark(c));
    let mut last = before.next();
    // (After a pair of these the second isn't kerned again.)
    let hooked = |c: char| matches!(c, 'ر' | 'ز' | 'ژ' | 'و' | 'ؤ');
    if hooked(c) && last.is_some_and(hooked) && matches!(key, "sakkal majalla" | "arabic typesetting") {
        return 0.0;
    }
    if ALEFS.contains(c) && last == Some('ل') {
        (c, last) = ('ﻻ', before.next());
    }
    let first = (c, c != ' ' && c != 'ء' && last.is_some_and(joins_next));
    let second = match after.next() {
        Some(alef) if next == 'ل' && ALEFS.contains(alef) => ('ﻻ', false),
        then => (next, joins_next(next) && then.is_some_and(joins)),
    };
    pairs.get(&(bold, first, second)).copied().unwrap_or(0.0)
}

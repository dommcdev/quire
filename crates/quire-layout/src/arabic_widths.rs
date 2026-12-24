//! The widths of Arabic letters that Word's Arial and Times New Roman have and older versions of them,
//! which may be installed here, lack: those of Pashto, Urdu and others.

use std::sync::OnceLock;

/// Each letter's code point, and its advances in 2048ths of an em alone, final, initial and medial, in
/// Arial, bold Arial, Times New Roman and its bold (measured in Word's PDFs).
const WIDTHS: &str = include_str!("arabic_widths.txt");

/// The advance (em) of the letter at `at` in `text`, as its neighbours join it.
pub(crate) fn advance(times: bool, bold: bool, text: &str, at: usize) -> Option<f32> {
    static TABLE: OnceLock<Vec<(u32, [u16; 16])>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let line = |l: &str| {
            let (c, w) = l.split_once(' ')?;
            let mut widths = [0; 16];
            for (to, w) in widths.iter_mut().zip(w.split(' ')) {
                *to = w.parse().ok()?;
            }
            Some((u32::from_str_radix(c, 16).ok()?, widths))
        };
        WIDTHS.lines().filter_map(line).collect()
    });
    let ch = text[at..].chars().next()?;
    let row = table.binary_search_by_key(&(ch as u32), |r| r.0).ok()?;
    let before = text[..at].chars().rev().find(|&c| !is_mark(c)).is_some_and(joins_next);
    let after = joins_next(ch) && text[at + ch.len_utf8()..].chars().find(|&c| !is_mark(c)).is_some_and(joins);
    let form = (joins(ch) && before) as usize + 2 * after as usize;
    Some(table[row].1[8 * times as usize + 4 * bold as usize + form] as f32 / 2048.0)
}

pub(crate) fn is_mark(c: char) -> bool {
    matches!(c, '\u{610}'..='\u{61a}' | '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{6d6}'..='\u{6dc}' | '\u{6df}'..='\u{6e4}' | '\u{6e7}' | '\u{6e8}' | '\u{6ea}'..='\u{6ed}')
}

/// Whether the letter before may join `c`.
pub(crate) fn joins(c: char) -> bool {
    matches!(c, '\u{620}' | '\u{622}'..='\u{64a}' | '\u{66e}' | '\u{66f}' | '\u{671}'..='\u{673}' | '\u{675}'..='\u{6d3}' | '\u{6d5}' | '\u{6ee}' | '\u{6ef}' | '\u{6fa}'..='\u{6fc}' | '\u{6ff}')
}

/// Whether `c` joins the letter after it.
pub(crate) fn joins_next(c: char) -> bool {
    let only_before = matches!(c, '\u{622}'..='\u{625}' | '\u{627}' | '\u{629}' | '\u{62f}'..='\u{632}' | '\u{648}' | '\u{671}'..='\u{673}' | '\u{675}'..='\u{677}' | '\u{688}'..='\u{699}' | '\u{6c0}' | '\u{6c3}'..='\u{6cb}' | '\u{6cd}' | '\u{6cf}' | '\u{6d2}' | '\u{6d3}' | '\u{6d5}' | '\u{6ee}' | '\u{6ef}');
    joins(c) && !only_before
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_letter_has_the_width_of_its_form() {
        // Teh with ring alone, after a letter that joins it, before one, and between two.
        let forms: Vec<f32> = ["\u{67c}", "ب\u{67c}", "\u{67c}ب", "ب\u{64e}\u{67c}ب"].iter().map(|t| super::advance(false, false, t, t.find('\u{67c}').unwrap()).unwrap() * 2048.0).collect();
        assert_eq!(forms, [1460.0, 1460.0, 500.0, 500.0]);
        // Alef joins only the letter before it.
        assert_eq!(super::advance(false, false, "ا\u{67c}", 2), super::advance(false, false, "\u{67c}", 0));
        assert_eq!(super::advance(false, false, "ب", 0), None);
    }
}

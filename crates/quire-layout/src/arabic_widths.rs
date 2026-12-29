//! How Arabic letters join, and which are one glyph.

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

/// Whether the letter `c` at `start` in `text` is part of لله, which Word sets as one glyph, together
/// with a separate alef before it in الله: how many letters that has, and whether it has the alef.
pub(crate) fn allah(text: &str, start: usize, c: char) -> Option<(usize, bool)> {
    if !matches!(c, 'ا' | 'ل' | 'ه') {
        return None;
    }
    // Where in the word `c` can be, as letters before it.
    let places: &[usize] = match c {
        'ا' => &[0],
        'ل' => &[0, 1],
        _ => &[2],
    };
    let letters = if c == 'ا' { "الله" } else { "لله" };
    places.iter().find_map(|&back| {
        let mut before = text[..start].char_indices().rev().filter(|&(_, c)| !is_mark(c));
        let first = (0..back).try_fold(start, |_, _| before.next().map(|(i, _)| i))?;
        let mut tail = text[first..].chars().filter(|&c| !is_mark(c));
        if !letters.chars().all(|c| tail.next() == Some(c)) || tail.next().is_some_and(joins) {
            return None;
        }
        let prev = before.next();
        if prev.is_some_and(|(_, c)| joins_next(c)) {
            return None;
        }
        // A mark between the letters leaves the alef separate.
        let whole = match prev {
            _ if c == 'ا' => text[first..].starts_with("الله"),
            Some((i, 'ا')) => !before.next().is_some_and(|(_, c)| joins_next(c)) && text[i..].starts_with("الله"),
            _ => false,
        };
        if c == 'ا' && !whole { None } else { Some((if whole { 4 } else { 3 }, whole)) }
    })
}

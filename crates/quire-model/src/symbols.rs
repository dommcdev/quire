//! Unicode look-alikes for the symbol fonts Word documents use for bullets and symbols (Symbol,
//! Wingdings), whose glyphs sit on code points 0x20–0xFF (or their private-use aliases
//! U+F020–U+F0FF) rather than on the Unicode characters they draw.

/// Symbol: Greek letters, maths and arrows.
const SYMBOL: &[(u8, char)] = &[
    (0x22, '∀'),
    (0x24, '∃'),
    (0x27, '∋'),
    (0x2A, '∗'),
    (0x2D, '−'),
    (0x40, '≅'),
    (0x41, 'Α'),
    (0x42, 'Β'),
    (0x43, 'Χ'),
    (0x44, 'Δ'),
    (0x45, 'Ε'),
    (0x46, 'Φ'),
    (0x47, 'Γ'),
    (0x48, 'Η'),
    (0x49, 'Ι'),
    (0x4A, 'ϑ'),
    (0x4B, 'Κ'),
    (0x4C, 'Λ'),
    (0x4D, 'Μ'),
    (0x4E, 'Ν'),
    (0x4F, 'Ο'),
    (0x50, 'Π'),
    (0x51, 'Θ'),
    (0x52, 'Ρ'),
    (0x53, 'Σ'),
    (0x54, 'Τ'),
    (0x55, 'Υ'),
    (0x56, 'ς'),
    (0x57, 'Ω'),
    (0x58, 'Ξ'),
    (0x59, 'Ψ'),
    (0x5A, 'Ζ'),
    (0x5C, '∴'),
    (0x5E, '⊥'),
    (0x60, '‾'),
    (0x61, 'α'),
    (0x62, 'β'),
    (0x63, 'χ'),
    (0x64, 'δ'),
    (0x65, 'ε'),
    (0x66, 'φ'),
    (0x67, 'γ'),
    (0x68, 'η'),
    (0x69, 'ι'),
    (0x6A, 'ϕ'),
    (0x6B, 'κ'),
    (0x6C, 'λ'),
    (0x6D, 'μ'),
    (0x6E, 'ν'),
    (0x6F, 'ο'),
    (0x70, 'π'),
    (0x71, 'θ'),
    (0x72, 'ρ'),
    (0x73, 'σ'),
    (0x74, 'τ'),
    (0x75, 'υ'),
    (0x76, 'ϖ'),
    (0x77, 'ω'),
    (0x78, 'ξ'),
    (0x79, 'ψ'),
    (0x7A, 'ζ'),
    (0x7E, '∼'),
    (0xA1, 'ϒ'),
    (0xA2, '′'),
    (0xA3, '≤'),
    (0xA4, '⁄'),
    (0xA5, '∞'),
    (0xA6, 'ƒ'),
    (0xA7, '♣'),
    (0xA8, '♦'),
    (0xA9, '♥'),
    (0xAA, '♠'),
    (0xAB, '↔'),
    (0xAC, '←'),
    (0xAD, '↑'),
    (0xAE, '→'),
    (0xAF, '↓'),
    (0xB0, '°'),
    (0xB1, '±'),
    (0xB2, '″'),
    (0xB3, '≥'),
    (0xB4, '×'),
    (0xB5, '∝'),
    (0xB6, '∂'),
    (0xB7, '•'),
    (0xB8, '÷'),
    (0xB9, '≠'),
    (0xBA, '≡'),
    (0xBB, '≈'),
    (0xBC, '…'),
    (0xBD, '⏐'),
    (0xBE, '⎯'),
    (0xBF, '↵'),
    (0xC0, 'ℵ'),
    (0xC1, 'ℑ'),
    (0xC2, 'ℜ'),
    (0xC3, '℘'),
    (0xC4, '⊗'),
    (0xC5, '⊕'),
    (0xC6, '∅'),
    (0xC7, '∩'),
    (0xC8, '∪'),
    (0xC9, '⊃'),
    (0xCA, '⊇'),
    (0xCB, '⊄'),
    (0xCC, '⊂'),
    (0xCD, '⊆'),
    (0xCE, '∈'),
    (0xCF, '∉'),
    (0xD0, '∠'),
    (0xD1, '∇'),
    (0xD2, '®'),
    (0xD3, '©'),
    (0xD4, '™'),
    (0xD5, '∏'),
    (0xD6, '√'),
    (0xD7, '⋅'),
    (0xD8, '¬'),
    (0xD9, '∧'),
    (0xDA, '∨'),
    (0xDB, '⇔'),
    (0xDC, '⇐'),
    (0xDD, '⇑'),
    (0xDE, '⇒'),
    (0xDF, '⇓'),
    (0xE0, '◊'),
    (0xE1, '〈'),
    (0xE5, '∑'),
    (0xF1, '〉'),
    (0xF2, '∫'),
];

/// Wingdings: the bullets, boxes, checks, hands and arrows documents use.
const WINGDINGS: &[(u8, char)] = &[
    (0x21, '✏'),
    (0x22, '✂'),
    (0x23, '✁'),
    (0x28, '☎'),
    (0x29, '✆'),
    (0x2A, '✉'),
    (0x36, '⌛'),
    (0x37, '⌨'),
    (0x3E, '✇'),
    (0x3F, '✍'),
    (0x41, '✌'),
    (0x42, '👌'),
    (0x43, '👍'),
    (0x44, '👎'),
    (0x45, '☜'),
    (0x46, '☞'),
    (0x47, '☝'),
    (0x48, '☟'),
    (0x49, '✋'),
    (0x4A, '☺'),
    (0x4B, '😐'),
    (0x4C, '☹'),
    (0x4D, '💣'),
    (0x4E, '☠'),
    (0x4F, '⚐'),
    (0x51, '✈'),
    (0x52, '☼'),
    (0x54, '❄'),
    (0x56, '✞'),
    (0x58, '✠'),
    (0x59, '✡'),
    (0x5A, '☪'),
    (0x5B, '☯'),
    (0x5C, 'ॐ'),
    (0x5D, '☸'),
    (0x5E, '♈'),
    (0x6C, '●'),
    (0x6D, '❍'),
    (0x6E, '■'),
    (0x6F, '□'),
    (0x70, '◻'),
    (0x71, '❑'),
    (0x72, '❒'),
    (0x73, '⬧'),
    (0x74, '⧫'),
    (0x75, '◆'),
    (0x76, '❖'),
    (0x77, '⬥'),
    (0x78, '⌧'),
    (0x79, '⍓'),
    (0x7A, '⌘'),
    (0x7B, '❀'),
    (0x7C, '✿'),
    (0x7D, '❝'),
    (0x7E, '❞'),
    (0x9E, '·'),
    (0x9F, '•'),
    (0xA0, '▪'),
    (0xA1, '○'),
    (0xA2, '⭕'),
    (0xA4, '◉'),
    (0xA5, '◎'),
    (0xA7, '▪'),
    (0xA8, '◻'),
    (0xAA, '✦'),
    (0xAB, '★'),
    (0xAC, '✶'),
    (0xAD, '✴'),
    (0xAE, '✹'),
    (0xAF, '✵'),
    (0xB1, '⌖'),
    (0xB2, '⟡'),
    (0xB3, '⌑'),
    (0xB5, '✪'),
    (0xB6, '✰'),
    (0xD5, '⌫'),
    (0xD6, '⌦'),
    (0xD8, '➢'),
    (0xDF, '⇦'),
    (0xE0, '⇨'),
    (0xE1, '⇧'),
    (0xE2, '⇩'),
    (0xE8, '➔'),
    (0xEF, '⇦'),
    (0xF0, '⇨'),
    (0xF1, '⇧'),
    (0xF2, '⇩'),
    (0xF3, '⬄'),
    (0xF4, '⇳'),
    (0xFB, '✗'),
    (0xFC, '✓'),
    (0xFD, '☒'),
    (0xFE, '☑'),
];

/// Whether `font` is a symbol font this module maps.
pub fn is_symbol_font(font: &str) -> bool {
    font.eq_ignore_ascii_case("Symbol") || font.eq_ignore_ascii_case("Wingdings")
}

/// The Unicode character a symbol font draws for `c`, if `font` is one we know and `c` one of
/// its glyphs (given either as the raw byte or its U+F0xx private-use alias).
pub fn symbol_to_unicode(font: &str, c: char) -> Option<char> {
    let code = match c as u32 {
        u @ 0xF020..=0xF0FF => (u - 0xF000) as u8,
        u @ 0x20..=0xFF => u as u8,
        _ => return None,
    };
    let table = if font.eq_ignore_ascii_case("Symbol") {
        SYMBOL
    } else if font.eq_ignore_ascii_case("Wingdings") {
        WINGDINGS
    } else {
        return None;
    };
    table.iter().find(|(k, _)| *k == code).map(|(_, v)| *v)
}

/// The text a bullet level shows: private-use symbol code points become their Unicode look
/// (by the level's font when known, else as a Symbol/Wingdings bullet), anything else a "•".
pub fn bullet_text(font: Option<&str>, raw: &str) -> String {
    raw.chars()
        .map(|c| {
            let pua = ('\u{F000}'..='\u{F0FF}').contains(&c);
            match font.and_then(|f| symbol_to_unicode(f, c)) {
                Some(u) => u,
                None if pua => symbol_to_unicode("Wingdings", c)
                    .filter(|_| (c as u32) < 0xF0B0 || (c as u32) > 0xF0B7)
                    .or_else(|| symbol_to_unicode("Symbol", c))
                    .unwrap_or('•'),
                None => c,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbol_fonts_map_by_font() {
        assert_eq!(symbol_to_unicode("Wingdings", '\u{F071}'), Some('❑'));
        assert_eq!(symbol_to_unicode("wingdings", 'q'), Some('❑'));
        assert_eq!(symbol_to_unicode("Symbol", '\u{F0B7}'), Some('•'));
        assert_eq!(symbol_to_unicode("Symbol", '\u{F0A7}'), Some('♣'));
        assert_eq!(symbol_to_unicode("Wingdings", '\u{F0A7}'), Some('▪'));
        assert_eq!(symbol_to_unicode("Arial", 'q'), None);
        assert_eq!(bullet_text(Some("Wingdings"), "\u{F0D8}"), "➢");
        assert_eq!(bullet_text(None, "\u{F0B7}"), "•");
        assert_eq!(bullet_text(Some("Courier New"), "o"), "o");
    }
}

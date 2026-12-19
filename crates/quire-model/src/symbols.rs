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

/// Wingdings 2: the boxes documents use for check boxes (0xA3 is an empty box; measured in Word).
const WINGDINGS2: &[(u8, char)] = &[(0xA3, '□')];

/// Advance widths (1/1000 em) of the Symbol and Wingdings fonts' glyphs 0x20–0xFF, so their
/// stand-ins take the room the real glyphs do when those fonts aren't installed.
const SYMBOL_W: [u16; 224] = [
    250, 333, 713, 500, 549, 833, 778, 439, 333, 333, 500, 549, 250, 549, 250, 278,
    500, 500, 500, 500, 500, 500, 500, 500, 500, 500, 278, 278, 549, 549, 549, 444,
    549, 722, 667, 722, 612, 611, 763, 603, 722, 333, 631, 722, 686, 889, 722, 722,
    768, 741, 556, 592, 611, 690, 439, 768, 645, 795, 611, 333, 863, 333, 658, 500,
    500, 631, 549, 549, 494, 439, 521, 411, 603, 329, 603, 549, 549, 576, 521, 549,
    549, 521, 549, 603, 439, 576, 713, 686, 493, 686, 494, 480, 200, 480, 549, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 620, 247, 549, 167, 713, 500, 753, 753, 753, 753, 1042, 987, 603, 987, 603,
    400, 549, 411, 549, 549, 713, 494, 460, 549, 549, 549, 549, 1000, 603, 1000, 658,
    823, 686, 795, 987, 768, 768, 823, 768, 768, 713, 713, 713, 713, 713, 713, 713,
    768, 713, 790, 790, 890, 823, 549, 250, 713, 603, 603, 1042, 987, 603, 987, 603,
    494, 329, 790, 790, 786, 713, 384, 384, 384, 384, 384, 384, 494, 494, 494, 494,
    0, 329, 274, 686, 686, 686, 384, 384, 384, 384, 384, 384, 494, 494, 494, 0,
];
const WINGDINGS_W: [u16; 224] = [
    1000, 1030, 1145, 1301, 1344, 894, 1217, 458, 1084, 892, 1132, 1132, 1171, 1171, 1441, 1443,
    1096, 1343, 699, 699, 892, 554, 602, 1072, 948, 1078, 939, 891, 892, 892, 891, 910,
    910, 587, 793, 674, 674, 942, 942, 549, 549, 892, 843, 843, 843, 1111, 660, 849,
    1089, 888, 880, 650, 813, 747, 747, 723, 693, 794, 885, 892, 896, 891, 1156, 1054,
    964, 1090, 941, 933, 946, 1025, 929, 1096, 1065, 780, 1050, 1271, 747, 953, 747, 891,
    891, 891, 891, 458, 747, 986, 891, 578, 1060, 1060, 891, 892, 892, 530, 530, 0,
    892, 892, 892, 892, 892, 892, 892, 892, 892, 892, 892, 892, 892, 892, 892, 892,
    892, 892, 892, 892, 892, 892, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 313, 458,
    313, 891, 891, 891, 891, 891, 953, 458, 891, 891, 891, 891, 891, 891, 891, 891,
    891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891,
    891, 891, 891, 891, 891, 891, 891, 1048, 1048, 1048, 1048, 1000, 1000, 1000, 1000, 1000,
    1000, 1000, 1000, 1000, 1000, 1253, 1253, 794, 794, 891, 891, 891, 891, 891, 891, 979,
    979, 891, 891, 776, 776, 776, 776, 1067, 1067, 891, 891, 873, 873, 873, 873, 891,
    891, 811, 811, 1060, 811, 782, 782, 782, 782, 482, 385, 635, 786, 892, 892, 1035,
];
const WINGDINGS2_W: [u16; 224] = [
    1000, 1030, 1021, 1012, 1019, 1145, 999, 1084, 483, 699, 699, 892, 699, 699, 892, 699,
    699, 892, 699, 699, 1133, 1097, 892, 892, 892, 1133, 1060, 1060, 674, 674, 946, 946,
    946, 946, 941, 941, 941, 941, 511, 511, 511, 511, 575, 575, 575, 575, 892, 645,
    766, 892, 892, 892, 892, 891, 891, 892, 892, 1087, 843, 756, 771, 480, 505, 422,
    497, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 892, 892, 892, 892, 892, 892, 892,
    892, 892, 892, 892, 892, 892, 892, 892, 892, 892, 892, 892, 892, 892, 892, 0,
    927, 927, 709, 709, 817, 650, 699, 891, 891, 891, 891, 891, 891, 891, 891, 891,
    891, 891, 891, 1000, 1000, 265, 361, 554, 891, 891, 891, 891, 891, 891, 891, 265,
    361, 554, 891, 891, 891, 891, 891, 891, 891, 891, 891, 305, 373, 441, 713, 986,
    986, 986, 986, 986, 265, 313, 361, 554, 747, 747, 530, 530, 891, 891, 891, 891,
    891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891,
    891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891,
    891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891,
    891, 891, 891, 891, 891, 891, 891, 891, 730, 891, 0, 0, 0, 0, 0, 0,
];
const WINGDINGS3_W: [u16; 224] = [
    1000, 891, 891, 554, 554, 705, 705, 705, 705, 891, 891, 554, 554, 819, 819, 554,
    554, 554, 554, 554, 554, 554, 554, 554, 554, 554, 891, 891, 710, 710, 710, 710,
    981, 981, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891,
    891, 891, 891, 1084, 891, 855, 544, 544, 811, 811, 942, 942, 942, 942, 939, 939,
    939, 939, 942, 942, 943, 943, 891, 891, 602, 602, 705, 705, 705, 705, 891, 602,
    979, 979, 979, 979, 879, 879, 879, 879, 879, 879, 879, 879, 530, 530, 891, 0,
    891, 891, 891, 891, 891, 794, 794, 891, 891, 891, 891, 385, 385, 891, 891, 482,
    482, 891, 891, 578, 578, 891, 891, 771, 771, 891, 891, 434, 434, 891, 891, 674,
    674, 891, 891, 916, 916, 891, 891, 891, 891, 891, 891, 891, 385, 289, 241, 192,
    891, 891, 891, 891, 891, 530, 530, 674, 674, 795, 795, 578, 578, 439, 439, 891,
    891, 498, 498, 891, 891, 891, 891, 891, 891, 891, 891, 891, 891, 630, 630, 630,
    630, 958, 958, 891, 891, 752, 752, 752, 752, 1023, 1023, 891, 891, 824, 824, 824,
    824, 1112, 1112, 891, 891, 920, 920, 920, 920, 265, 265, 603, 603, 374, 374, 603,
    603, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

fn widths(font: &str) -> Option<&'static [u16; 224]> {
    match font.to_ascii_lowercase().as_str() {
        "symbol" => Some(&SYMBOL_W),
        "wingdings" => Some(&WINGDINGS_W),
        "wingdings 2" => Some(&WINGDINGS2_W),
        "wingdings 3" => Some(&WINGDINGS3_W),
        _ => None,
    }
}

/// A symbol font's ascent (em, `hhea`): as a list label it sizes the line by this alone, with no
/// descent (measured in Word).
pub fn symbol_ascent(font: &str) -> Option<f32> {
    match font.to_ascii_lowercase().as_str() {
        "symbol" => Some(2059.0 / 2048.0),
        "wingdings" => Some(1841.0 / 2048.0),
        "wingdings 2" => Some(1727.0 / 2048.0),
        "wingdings 3" => Some(1900.0 / 2048.0),
        _ => None,
    }
}

/// Whether `font` is one of the symbol fonts this module knows (Symbol, Wingdings 1–3).
pub fn is_symbol_font(font: &str) -> bool {
    widths(font).is_some()
}

/// The width (em) `text` takes in symbol font `font`, for glyphs given as raw bytes or their
/// U+F0xx aliases; `None` if `font` isn't a known symbol font or a character isn't a glyph of it.
pub fn symbol_text_width(font: &str, text: &str) -> Option<f32> {
    let w = widths(font)?;
    text.chars()
        .map(|c| match c as u32 {
            u @ 0xF020..=0xF0FF => Some(w[(u - 0xF020) as usize]),
            u @ 0x20..=0xFF => Some(w[(u - 0x20) as usize]),
            _ => None,
        })
        .try_fold(0.0, |acc, v| Some(acc + v? as f32 / 1000.0))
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
    } else if font.eq_ignore_ascii_case("Wingdings 2") {
        WINGDINGS2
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
        assert_eq!(symbol_text_width("Symbol", "\u{F0B7}"), Some(0.46));
        assert_eq!(symbol_text_width("Wingdings 2", "\u{F097}"), Some(0.554));
        assert!(is_symbol_font("wingdings 3") && !is_symbol_font("Arial"));
    }

    /// A Wingdings 2 check box (`w:sym` F0A3) draws an empty box, not the Latin character on its code
    /// point (measured in Word).
    #[test]
    fn wingdings_2_check_box_is_a_box() {
        assert_eq!(symbol_to_unicode("Wingdings 2", '\u{F0A3}'), Some('□'));
        assert_eq!(symbol_to_unicode("wingdings 2", '\u{00A3}'), Some('□'));
    }
}

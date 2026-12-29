//! Starting advances of text without kerning or ligatures (rule 4): what Windows' hinting makes
//! of each glyph's width at the printed size.
//!
//! One rule gives nearly all of them. The rest are in a table measured on Windows, keyed by the
//! name of Word's font, so it holds with a substitute installed too. `tools/gen-hinted-widths.py`
//! generates it and documents its format.

/// The exceptions of one face.
#[derive(Debug)]
pub struct Face {
    family: &'static str,
    bold: bool,
    italic: bool,
    /// The em in dots from which the font turns its hinting off.
    unhinted_from: i32,
    /// Characters with exceptions, and where their records start.
    chars: &'static [(u16, u16)],
}

static FACES: &[Face] = include!("hinted_faces.rs");
static WIDTHS: &[u8] = include_bytes!("hinted_widths.bin");

impl Face {
    /// `None` if the face follows the rule at every size, or wasn't measured.
    pub fn find(family: &str, bold: bool, italic: bool) -> Option<&'static Self> {
        FACES
            .iter()
            .find(|f| f.bold == bold && f.italic == italic && f.family.eq_ignore_ascii_case(family))
    }

    /// Dots to add to the rule's width.
    fn exception(&self, c: char, em: i32) -> i32 {
        let Ok(i) = self
            .chars
            .binary_search_by_key(&(c as u32), |&(c, _)| c.into())
        else {
            return 0;
        };
        let mut at = self.chars[i].1 as usize;
        let mut next = || {
            let (mut n, mut shift) = (0, 0);
            loop {
                let byte = i32::from(WIDTHS[at]);
                at += 1;
                n |= (byte & 127) << shift;
                shift += 7;
                if byte < 128 {
                    return n;
                }
            }
        };
        let mut start = 0;
        for _ in 0..next() {
            start += next();
            let run = next();
            let off = match run & 3 {
                0 => 1,
                1 => -1,
                _ => {
                    let n = next();
                    (n >> 1) ^ -(n & 1)
                }
            };
            let end = start + (run >> 2) + 1;
            if em < end {
                return if em >= start { off } else { 0 };
            }
            start = end;
        }
        0
    }
}

/// The starting advance of `c` in dots at `em` dots. `advance` is its design width in Word's font,
/// out of `units_per_em`. `face` is that font's, from [`Face::find`].
pub fn starting_advance(
    face: Option<&Face>,
    c: char,
    advance: i32,
    units_per_em: i32,
    em: i32,
) -> i32 {
    // Widths round to 1/64 dot, then to a dot: up from 30/64 while the font is hinted.
    let whole = 2 * i64::from(units_per_em);
    let sixty_fourths = (i64::from(advance) * i64::from(em) * 128 + whole / 2).div_euclid(whole);
    let bias = if face.is_some_and(|f| em >= f.unhinted_from) {
        32
    } else {
        34
    };
    ((sixty_fourths + bias) >> 6) as i32 + face.map_or(0, |f| f.exception(c, em))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn width(family: &str, bold: bool, c: char, advance: i32, em: i32) -> i32 {
        starting_advance(Face::find(family, bold, false), c, advance, 2048, em)
    }

    #[test]
    fn the_rule_rounds_up_from_30_of_64() {
        // 48.471 and 48.438 dots
        assert_eq!(
            (
                width("Tahoma", false, 'T', 1196, 83),
                width("Unknown", false, 'x', 775, 128)
            ),
            (49, 48)
        );
    }

    #[test]
    fn measured_exceptions() {
        for (family, bold, c, advance, em, dots) in MEASURED {
            assert_eq!(
                width(family, bold, c, advance, em),
                dots,
                "{family} {c} at {em}"
            );
        }
    }

    #[test]
    fn records_are_whole() {
        for f in FACES {
            assert!(f.chars.is_sorted_by(|a, b| a.0 < b.0));
            for &(c, _) in f.chars {
                let c = char::from_u32(c.into()).unwrap();
                assert!(
                    (8..=1000).any(|em| f.exception(c, em) != 0),
                    "{} {c}",
                    f.family
                );
                assert_eq!((f.exception(c, 7), f.exception(c, 1001)), (0, 0));
            }
        }
    }

    /// Family, bold, character, design width, em and what Windows gives.
    const MEASURED: [(&str, bool, char, i32, i32, i32); 8] = [
        ("Arial", false, 'j', 455, 92, 21),
        ("Arial", true, 'T', 1251, 92, 57),
        ("Times New Roman", false, '\'', 369, 92, 16),
        ("Times New Roman", true, 'm', 1706, 100, 84),
        ("Aptos", false, 'ŀ', 584, 92, 24),
        ("Verdana", false, 'i', 562, 93, 25),
        ("Comic Sans MS", false, 'A', 1498, 92, 68),
        ("Franklin Gothic Medium", false, 'a', 1107, 493, 266),
    ];
}

//! How high GDI sets a font's letters, in whole units: what metafile text hangs from.

/// A font's `usWinAscent` and `usWinDescent` over its em, and for heights of 8 to 64 how much its
/// hinted ones (its `VDMX` table) are more than those rounded, as letters from `d` for none.
/// Bold is `!` after the name, italic `/`. Tahoma's own table isn't used (measured in Word).
#[rustfmt::skip]
const FONTS: &[(&str, f64, f64, &str, &str)] = &[
    ("arial", 0.9053, 0.2119, "eeeeeeddedeeedddcdefeeeddeeddedddedddcddfeeeeddeedddddddd", "deeedddddddddeddedddddeddddeddeeeddeeddddeddeeedeeedddded"),
    ("arial!", 0.9053, 0.2119, "eeeeeeddedeeedeeeedeeeeeeeedeffeeeeedeeefefffeeeeedfffeef", "dddedddeedddeeddeedeeeedddefeeeeedeffeeeeeeeeffeeefeeeffe"),
    ("arial/", 0.9053, 0.2119, "eeeeeeddfeeeeddedddedeeedddddeeedddeddddeeeeeddddccddccce", "eeeeddddddeeeeeeeedddeedeeeedeeeeeeeeeeeeeddfffeeeeeeeeee"),
    ("arial!/", 0.9053, 0.2119, "eedeeeddedeeeddddddfeedddedddeddeedddddefeeedddeeddeedeee", "dddddddddddeeeddeddddeedddeeddeeedeeeddddedeeeedeeedddeee"),
    ("times new roman", 0.8911, 0.2163, "efeeedededdcccdddeddedddcdeedddcddeeeeedddddeeddddededdde", "dddedddeeddeeddeeedeeeedeeedeeeeeeeeeeeefeeeffeeffeeeffee"),
    ("times new roman!", 0.8911, 0.2163, "ffeeedfeeddddddddfeeedeedeeeeeeddefffffeeeeffffeeffeffeff", "ddddddddeddeedddddddddeddddddddeddddddddedddeeddddddddddd"),
    ("times new roman/", 0.8911, 0.2163, "ddeeedededdcccdddeddeeeedeffeeedeeeeeeeddcdeeeddddddeddde", "dddedddeeddeeddeeedeeeedeeedeeeeeeeeeeeefeeeffeeffeeeffee"),
    ("times new roman!/", 0.8911, 0.2163, "eedeedeeeddccdddefeeeeeedfffeffeeeefffeddcefefeeeeddedeee", "eddedeeeeeeffddeeeddddddddddddddddddddddeddddedddeddddddd"),
    ("courier new", 0.8325, 0.3003, "cfeffeeeeedddddddededddcddddcbbcbcbbbbbbaaaddcccbcbbcbbcb", "ddddcddccddccdccdcccdccccccccccccccccbcccbccbccbbccbbcbbc"),
    ("courier new!", 0.8325, 0.3003, "effffedddeeddddedddedddccdcddcdfeeeddedddccdddcccccdcccee", "edddddddddddddddddddddddddddddddddddddddddddddddddddddddd"),
    ("courier new/", 0.8325, 0.3003, "cfefffeeeedddeeddededeedddddcceeeeeedfeeeddddedddddccdcff", "dddedddddddcddccdcccdcccbccbbcdccdcccbcccbccbbcbbbcbbbacc"),
    ("courier new!/", 0.8325, 0.3003, "effffeeeeedddddeeededddcdedddcefeefeefeeeddeeeddddddddddf", "edddddddddddddddddddddddddddddddddddddddddddddddddddddddd"),
    ("arial narrow", 0.9219, 0.2104, "gffffeefeeeeeeedeeedddcddfeeeddddeefffffeeeefffeeefeefeee", "eeeedddeeeddeedeeeededfddeefdeeeeededeedfeddeeeeeedfdeeef"),
    ("comic sans ms", 1.1021, 0.2915, "cddddddcddccdddcdccddddeedddddddddeddceedeeeeeddeeddeeedd", "ddddedddddddddddddddddddddddedddddddddddddddddddddddddddd"),
    ("georgia", 0.917, 0.2192, "deeeeeeedddfeeedeedddedefeeededddddeedeeeddddddeeeddedddc", "deeeddddcdddedeeeeddddddddddddddddddddddddeeedddeeddddddd"),
    ("microsoft sans serif", 0.9219, 0.21, "dffefeeeedeefeefeeeeddedceeddeeddddeeeeedeeeddedddedeeedd", "ddddcdddeddeeedeeddcddecedddccddeddeeeddeeeddeedddeedddee"),
    ("segoe ui", 1.0791, 0.251, "ddcccdddddeceedddeeeeeeeedddddddddeeeddcdddddddedcccddeed", "ddccdddddedddedddedddeddeedddeddeedeeeddeeddeedddeddeedde"),
    ("symbol", 1.0054, 0.2197, "dddddddddddddedddddddedddddddedddddddeeddddddeeddddddeeed", "dddddddeddddddddeedeeddddddddddddddedddddddeddddddddeeded"),
    ("trebuchet ms", 0.939, 0.2222, "fgffffeffeeeeedddffggfffffeeeefeeefffgffgggfffffeeeggfggh", "effffeeeefeefeeeeeeeefeeeffeefgeeffffffgfffggfffhgffhgfgg"),
    ("verdana", 1.0054, 0.21, "deddddddcdddeddddeeddddeddddeeddddeddddeeddddeddddeeeddde", "ddddcddddcddddcddddcdddccdddccdddccdddccdddccddcccddcccdd"),
    ("tahoma", 1.0005, 0.2065, "", ""),
    ("calibri", 0.9521, 0.2686, "", ""),
    ("cambria", 0.9502, 0.2222, "", ""),
    ("candara", 0.9521, 0.2686, "", ""),
    ("consolas", 0.9199, 0.251, "", ""),
    ("constantia", 0.9521, 0.2686, "", ""),
    ("corbel", 0.9521, 0.2686, "", ""),
    ("lucida console", 0.7891, 0.2109, "", ""),
];

/// The ascent and the whole height of a font.
pub struct Heights {
    pub ascent: f64,
    pub height: f64,
}

fn font(face: &str, bold: bool, italic: bool) -> Option<&'static (&'static str, f64, f64, &'static str, &'static str)> {
    let face = face.to_ascii_lowercase();
    let face = match face.as_str() {
        "helvetica" => "arial",
        "times" => "times new roman",
        "courier" => "courier new",
        f => f,
    };
    let style = format!("{face}{}{}", if bold { "!" } else { "" }, if italic { "/" } else { "" });
    FONTS.iter().find(|f| f.0 == style).or_else(|| FONTS.iter().find(|f| f.0 == face))
}

/// `share` of an em of `em` units, hinted by `more`.
fn hinted(em: f64, share: f64, more: &str) -> f64 {
    let more = (em as usize).checked_sub(8).and_then(|i| more.as_bytes().get(i)).map_or(0.0, |c| *c as f64 - 100.0);
    (em * share).round() + more
}

/// The heights of a font of `em` units, when it's one of ours.
pub fn heights(face: &str, bold: bool, italic: bool, em: f64) -> Option<Heights> {
    let em = em.round();
    font(face, bold, italic).map(|&(_, up, down, more, _)| Heights { ascent: hinted(em, up, more), height: (em * (up + down)).round() })
}

/// The em of a font asked for by the height of its cell: the largest that fits.
pub fn em_of_cell(face: &str, bold: bool, italic: bool, cell: f64) -> Option<f64> {
    let &(_, up, down, more_up, more_down) = font(face, bold, italic)?;
    let plain = (cell / (up + down)).round();
    if more_up.is_empty() || !(8.0..=72.0).contains(&cell) {
        return Some(plain);
    }
    let fits = |em: &f64| hinted(*em, up, more_up) + hinted(*em, down, more_down) <= cell;
    Some((8..=64).rev().map(f64::from).find(fits).unwrap_or(plain))
}

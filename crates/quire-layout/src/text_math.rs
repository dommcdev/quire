//! Fractions and mathematical operators in ordinary text. Word borrows missing
//! characters from Cambria Math, independently of what the stand-in can draw.
use std::sync::LazyLock;

/// Unlike U+2153 and later, these three fractions stay in the original
/// face, even when Word prints its missing-glyph box. Advances measured
/// over nine copies at 24 pt, in 2048ths of an em.
pub(crate) fn early_fraction(key: &str, bold: bool, italic: bool, c: char) -> Option<f32> {
    let index = (c as usize).checked_sub('⅐' as usize)?;
    if index > 2 {
        return None;
    }
    let face = bold as usize + 2 * italic as usize;
    let key = key.to_ascii_lowercase();
    let width = match key.as_str() {
        "times new roman" | "liberation serif" => {
            if index == 2 {
                [2078, 2078, 1987, 1977][face]
            } else {
                1536
            }
        }
        "segoe ui" if !italic => {
            if bold {
                [2000, 1924, 2573][index]
            } else {
                [1831, 1842, 2423][index]
            }
        }
        "segoe ui" => 1322,
        "tahoma" => {
            if bold {
                [2310, 2310, 2591][index]
            } else {
                [2048, 2048, 2691][index]
            }
        }
        "arial"
        | "liberation sans"
        | "garamond"
        | "century gothic"
        | "book antiqua"
        | "impact"
        | "bookman old style"
        | "lucida sans unicode" => 1536,
        "cambria" => 1348,
        "consolas" => 1126,
        "verdana" | "georgia" | "franklin gothic book" | "bodoni mt" => 2048,
        "calibri" | "carlito" => 1036,
        "aptos" => 964,
        "corbel" => 949,
        "candara" => 932,
        "arial narrow" => {
            if face == 3 {
                1594
            } else {
                468
            }
        }
        "palatino linotype" => [1097, 1540, 1671, 1535][face],
        "trebuchet ms" | "abadi" => 1024,
        "baskerville old face" => 683,
        "rockwell" => {
            if face == 3 {
                2048
            } else {
                1536
            }
        }
        "courier new" | "liberation mono" => 1229,
        "constantia" => 995,
        "bahnschrift" => 1468,
        "dubai" => 1106,
        _ => return None,
    };
    let scale = if key == "arial narrow" {
        crate::metric_override::NARROW
    } else {
        1.0
    };
    Some(width as f32 / (2048.0 * scale))
}

pub(crate) fn applies(c: char) -> bool {
    matches!(c, '⅓'..='⅞' | '⇒' | '∀'..='⋿')
}

// Measured from Word PDFs: name|regular|bold|italic|bold italic. Each face
// lists its own glyphs and advances in 2048ths of an em, or the zero-based
// index of an identical earlier face. Omitted characters use Cambria Math.
static FONTS: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| {
    include_str!("text_math.txt")
        .lines()
        .filter_map(|s| s.split_once('|'))
        .collect()
});

fn face(key: &str, bold: bool, italic: bool) -> Option<&'static str> {
    let i = FONTS.binary_search_by(|f| f.0.cmp(key)).ok()?;
    let mut faces = FONTS[i].1.split('|');
    let face = faces.clone().nth(bold as usize + 2 * italic as usize)?;
    match face.parse::<usize>() {
        Ok(i) => faces.nth(i),
        Err(_) => Some(face),
    }
}

pub(crate) fn missing(key: &str, bold: bool, italic: bool, c: char) -> bool {
    face(key, bold, italic).is_some_and(|f| !f.contains(c))
}

pub(crate) fn advance(key: &str, bold: bool, italic: bool, c: char) -> Option<f32> {
    if key == "cambria math" {
        return match c {
            '⅓'..='⅞' => Some(1901.0 / 2048.0),
            _ => crate::math_metrics::advance(c),
        };
    }
    let (_, width) = face(key, bold, italic)?.split_once(c)?;
    let width = width.split_ascii_whitespace().next()?.parse::<u16>().ok()?;
    let scale = if key == "arial narrow" {
        crate::metric_override::NARROW
    } else {
        1.0
    };
    Some(width as f32 / (2048.0 * scale))
}

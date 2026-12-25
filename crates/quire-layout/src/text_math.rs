//! Fractions and mathematical operators in ordinary text. Word borrows missing
//! characters from Cambria Math, independently of what the stand-in can draw.
use std::sync::LazyLock;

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

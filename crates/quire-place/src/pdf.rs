//! The numbers Word writes to a PDF for whole-dot positions. Single precision where Word uses it.

/// Converts dots on one page size to PDF coordinates.
#[derive(Clone, Copy, Debug)]
pub struct Page {
    height: i32,
    across: Scale,
    down: Scale,
}

#[derive(Clone, Copy, Debug)]
enum Scale {
    Single(f32),
    Double(f64),
}

impl Scale {
    /// Slightly over 5 units a dot, from the page's size in 0.01 mm.
    fn new(page: i32) -> Self {
        let mm = super::round(page as f64 * 2540.0 / 600.0);
        Self::Single(((5 * mm) as f64 / (mm - 4) as f64) as f32)
    }

    /// Dots to 1/3000 inch.
    fn units(self, dot: i32) -> i32 {
        let sixteenths = match self {
            Self::Single(s) => (dot as f32 * s * 16.0) as f64,
            Self::Double(s) => dot as f64 * s * 16.0,
        };
        ((sixteenths + 0.5).floor() / 16.0 + 0.5).floor() as i32
    }
}

impl Page {
    pub fn new(width_twips: f64, height_twips: f64) -> Self {
        let [width, height] = [width_twips, height_twips].map(|v| super::round(v / super::TWIPS));
        // Letter's height was measured; the rule that gives it isn't known.
        let down = if height == 6600 { Scale::Double((5 * 27900) as f64 / 27896.0) } else { Scale::new(height) };
        Self { height, across: Scale::new(width), down }
    }

    pub fn x(&self, dot: i32) -> String {
        points(self.across.units(dot))
    }

    pub fn y(&self, dot: i32) -> String {
        points(self.height * 5 - self.down.units(dot))
    }
}

fn points(units: i32) -> String {
    number((units * 72) as f64 / 3000.0, 5)
}

/// A decimal with at most `digits` significant digits, without trailing zeros or an exponent.
pub fn number(v: f64, digits: i32) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let places = |v: f64| (digits - 1 - v.abs().log10().floor() as i32).max(0) as usize;
    let mut s = format!("{v:.*}", places(v));
    // Rounding can carry into a new digit, as 9.99996 does.
    let carried = places(s.parse().unwrap_or(v));
    if carried < places(v) {
        s = format!("{v:.carried$}");
    }
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').into() } else { s }
}

/// A printed advance or font size in points.
pub fn points_f32(dots: i32) -> f32 {
    (dots * 5) as f32 / 3000.0 * 72.0
}

/// One text operation: fills `adjust[k]` with the `TJ` number after glyph `k` (0 for none, and
/// always after the last) and returns `Tc`. `widths` are the font's `/Widths`.
pub fn text_op(widths: &[i32], advances: &[i32], em: i32, adjust: &mut Vec<i32>) -> f32 {
    adjust.clear();
    let size = points_f32(em);
    let inner = advances.len().saturating_sub(1);
    let off = |k: usize| points_f32(advances[k]) - widths[k] as f32 / 1000.0 * size;
    let same = inner > 0 && (0..inner.min(7)).all(|k| (off(k) - off(0)).abs() < 0.01);
    let spacing = if same && off(0).abs() > 1e-5 { off(0) } else { 0.0 };
    let (mut font, mut printed) = (0f32, 0f32);
    for k in 0..inner {
        font += widths[k] as f32 / 1000.0 + spacing / size;
        printed += points_f32(advances[k]) / size;
        let gap = font - printed;
        if gap.abs() >= 0.003 {
            adjust.push((gap as f64 * 1000.0 + 0.5).trunc() as i32);
            (font, printed) = (0.0, 0.0);
        } else {
            adjust.push(0);
        }
    }
    if !advances.is_empty() {
        adjust.push(0);
    }
    spacing
}

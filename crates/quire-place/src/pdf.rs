//! The numbers Word writes to a PDF for whole-dot positions. Single precision where Word uses it.

use std::ops::Range;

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
    /// Word fits the printer form's paper size to the page, in single precision.
    fn new(dots: i32, n: i32, m: i32) -> Self {
        // Measured on standard Letter and A4 pages.
        match (dots, n, m) {
            (4961, 4961, 210) => return Self::Double(5.0 + 4.728 / 4961.0),
            (6600, 6600, 279) => return Self::Double((5 * 27900) as f64 / 27896.0),
            (7016, 7016, 297) => return Self::Double(5.0 + 4.7288 / 7016.0),
            _ => {}
        }
        let r = 100.0 * f64::from(m) / f64::from(n);
        let q = (f64::from(dots - 1) * r + 0.5).floor();
        if q <= 0.0 {
            return Self::Single(5.0);
        }
        let step = (5.0 * f64::from(dots) / q) as f32;
        Self::Single(step * r as f32)
    }

    /// A page that is its own printer form: its size in hundredths of a millimetre, measured in Word.
    fn custom(page: i32) -> Self {
        let mm = super::round(page as f64 * 2540.0 / 600.0);
        Self::Single(((5 * mm) as f64 / (mm - 4) as f64) as f32)
    }

    /// Dots to 1/3000 inch.
    fn units(self, dot: i32) -> i32 {
        whole(self.sixteenths(dot))
    }

    fn sixteenths(self, dot: i32) -> i32 {
        let exact = match self {
            Self::Single(s) => (dot as f32 * s * 16.0) as f64,
            Self::Double(s) => dot as f64 * s * 16.0,
        };
        (exact + 0.5).floor() as i32
    }
}

/// Sixteenths to the nearest whole number, halves up.
fn whole(sixteenths: i32) -> i32 {
    (sixteenths + 8).div_euclid(16)
}

/// Standard printer paper forms, portrait: paper size (twips), then the printer's dots and whole
/// millimetres across and down.
#[rustfmt::skip]
const FORMS: [(f64, f64, i32, i32, i32, i32); 26] = [
    (12240.0, 15840.0, 5100, 216, 6600, 279),          // Letter
    (12240.0, 20160.0, 5100, 216, 8400, 356),          // Legal
    (15840.0, 24480.0, 6600, 279, 10200, 432),         // Tabloid
    (24480.0, 15840.0, 10200, 432, 6600, 279),         // Ledger
    (10440.0, 15120.0, 4350, 184, 6300, 267),          // Executive
    (7920.0, 12240.0, 3300, 140, 5100, 216),           // Statement
    (12240.0, 18720.0, 5100, 216, 7800, 330),          // Folio
    (12240.0, 12188.976377952757, 5100, 216, 5079, 215), // Quarto
    (16837.795275590554, 23811.023622047247, 7016, 297, 9921, 420), // A3
    (11905.511811023624, 16837.795275590554, 4961, 210, 7016, 297), // A4
    (8390.5511811023625, 11905.511811023624, 3496, 148, 4961, 210), // A5
    (5952.7559055118118, 8390.5511811023625, 2480, 105, 3496, 148), // A6
    (14173.228346456694, 20069.291338582676, 5906, 250, 8362, 354), // B4
    (9977.9527559055114, 14173.228346456694, 4157, 176, 5906, 250), // B5
    (14570.07874015748, 20636.220472440946, 6071, 257, 8598, 364),  // JISB4
    (10318.110236220473, 14570.07874015748, 4299, 182, 6071, 257),  // JISB5
    (9184.251968503937, 12982.677165354331, 3827, 162, 5409, 229),  // C5env
    (6236.2204724409457, 12472.440944881891, 2598, 110, 5197, 220), // DLenv
    (6462.9921259842522, 9184.251968503937, 2693, 114, 3827, 162),  // C6env
    (7200.0, 10080.0, 3000, 127, 4200, 178),           // 5x7
    (7200.0, 11520.0, 3000, 127, 4800, 203),           // 5x8
    (14400.0, 20160.0, 6000, 254, 8400, 356),          // 10x14
    (5940.0, 13680.0, 2475, 105, 5700, 241),           // Env10
    (5580.0, 10800.0, 2325, 98, 4500, 190),            // Monarch
    (5220.0, 9360.0, 2175, 92, 3900, 165),             // Env675
    (5760.0, 8640.0, 2400, 102, 3600, 152),            // Photo4x6
];

/// The nearest standard printer form to a portrait sheet within `tolerance` twips on each side.
fn nearest_form(w: f64, h: f64, tolerance: f64) -> Option<(f64, f64, i32, i32, i32, i32)> {
    let mut best = None;
    let mut best_d = f64::INFINITY;
    for f in FORMS {
        let (dx, dy) = (f.0 - w, f.1 - h);
        let d = dx * dx + dy * dy;
        if d.sqrt() <= tolerance && d < best_d {
            best = Some(f);
            best_d = d;
        }
    }
    best
}

/// The printer form Word picks for a page: (across, down) in printer dots and whole millimetres.
/// None when the page is not near a standard form (Word then uses the page as its own form).
/// An orientation that contradicts the page dimensions picks Letter turned to it, for standard paper.
fn select_form(width_twips: f64, height_twips: f64, landscape: bool) -> Option<((i32, i32), (i32, i32))> {
    let actual = width_twips > height_twips;
    let wanted = landscape || actual;
    if wanted != actual {
        nearest_form(width_twips.min(height_twips), width_twips.max(height_twips), 10.0)?;
        return Some(if wanted { ((6600, 279), (5100, 216)) } else { ((5100, 216), (6600, 279)) });
    }
    let (reqx, reqy) = if wanted { (height_twips, width_twips) } else { (width_twips, height_twips) };
    let best = nearest_form(reqx, reqy, 400.0)?;
    Some(if wanted { ((best.4, best.5), (best.2, best.3)) } else { ((best.2, best.3), (best.4, best.5)) })
}

impl Page {
    pub fn new(width_twips: f64, height_twips: f64) -> Self {
        Self::new_oriented(width_twips, height_twips, false)
    }

    /// A page with its section's `w:orient="landscape"` flag (false when omitted or portrait).
    pub fn new_oriented(width_twips: f64, height_twips: f64, landscape: bool) -> Self {
        let [width, height] = [width_twips, height_twips].map(|v| super::round(v / super::TWIPS));
        let (across, down) = match select_form(width_twips, height_twips, landscape) {
            Some(((nx, mx), (ny, my))) => (Scale::new(width, nx, mx), Scale::new(height, ny, my)),
            None => (Scale::custom(width), Scale::custom(height)),
        };
        Self { height, across, down }
    }

    pub fn x(&self, dot: i32) -> String {
        points(self.across.units(dot))
    }

    pub fn y(&self, dot: i32) -> String {
        points(self.height * 5 - self.down.units(dot))
    }

    /// The PDF font em goes through the printer form's vertical scale, then into 1/3000-inch
    /// units like the text origin. A 48-point em is 48.024 pt on A6 landscape, for example.
    pub fn text_size(&self, em: i32) -> f32 {
        self.down.units(em) as f32 / 3000.0 * 72.0
    }

    /// The same for text with Word 2010 effects, also ones that show nothing, and in a group's text boxes:
    /// from its baseline to the baseline plus the em, each in sixteenths of a unit first. Some lines are
    /// 1/3000 inch larger for it (391 text operations in Word's PDFs of 28 real documents; charts differ).
    pub fn effect_size(&self, em: i32, baseline: i32) -> f32 {
        let at = self.down.sixteenths(baseline);
        (whole(at + self.down.sixteenths(em)) - whole(at)) as f32 / 3000.0 * 72.0
    }

    /// A bar from `left` to `right` and `top` to `bottom`, as `re` has it: its lower left corner, width and
    /// height. Word converts top-down 3000-dpi coordinates to single-precision points before subtracting
    /// endpoints (`0.71997` vs `0.72` on `footnote` / `4bb95ffc6cb1`, `0.95996` / `0.48001` on table borders).
    pub fn bar(&self, [left, right, top, bottom]: [i32; 4]) -> [String; 4] {
        let (l, r) = (self.across.units(left), self.across.units(right));
        let (t, b) = (self.down.units(top), self.down.units(bottom));
        let pt = |u: i32| (u as f32) * (72.0_f32 / 3000.0_f32);
        [
            self.x(left),
            self.y(bottom),
            number(f64::from(pt(r) - pt(l)), 5),
            number(f64::from(pt(b) - pt(t)), 5),
        ]
    }
    /// The same operands without formatting and parsing four strings per rectangle.
    pub fn bar_f32(&self, [left, right, top, bottom]: [i32; 4]) -> [f32; 4] {
        let (l, r) = (self.across.units(left), self.across.units(right));
        let (t, b) = (self.down.units(top), self.down.units(bottom));
        let pt = |u: i32| (u as f32) * (72.0_f32 / 3000.0_f32);
        [pt(l), pt(self.height * 5 - b), pt(r) - pt(l), pt(b) - pt(t)].map(round5_f32)
    }
}

fn round5_f32(v: f32) -> f32 {
    if v.abs() < 1e-9 || !v.is_finite() {
        return 0.0;
    }
    let v = f64::from(v);
    let places = (4 - v.abs().log10().floor() as i32).max(0);
    let scale = 10f64.powi(places);
    ((v * scale).round_ties_even() / scale) as f32
}

fn points(units: i32) -> String {
    // Five significant digits, but never fewer than two decimal places:
    // 46505 units is 1116.12, not 1116.1 (Tabloid pages in issue #17).
    let v = (units * 72) as f64 / 3000.0;
    if v.abs() >= 1000.0 {
        let mut s = format!("{v:.2}");
        while s.ends_with('0') {
            s.pop();
        }
        s.trim_end_matches('.').into()
    } else {
        number(v, 5)
    }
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
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        s
    }
}

/// Families whose widths Windows rounds to 1/64 before it rounds them to whole numbers: Calibri's `i`,
/// 229.492, is 229.5 and then 230. In others, such as Aptos, Arial, Cambria and Georgia, it's 229.
const IN_64THS: [&str; 8] = ["Calibri", "Calibri Light", "Aptos Narrow", "Candara", "Constantia", "Corbel", "Tahoma", "Verdana"];

/// A glyph's entry in `/Widths`: what Windows' GDI gives at an em of 1000. `advance` is its design
/// width in Word's font.
pub fn width(
    family: &str,
    bold: bool,
    italic: bool,
    c: char,
    advance: i32,
    units_per_em: i32,
) -> i32 {
    if family.eq_ignore_ascii_case("Verdana") && !bold && !italic && "ilìíîïĩīĭįıĺļΐίιϊії".contains(c) {
        return 272; // (274.4: the only width its hinting moves.)
    }
    let (advance, units) = (i64::from(advance), i64::from(units_per_em));
    let rounded = |per_em: i64| (2 * advance * per_em + units).div_euclid(2 * units);
    let in_64ths = IN_64THS.iter().any(|f| family.eq_ignore_ascii_case(f));
    (if in_64ths { (rounded(64_000) + 32).div_euclid(64) } else { rounded(1000) }) as i32
}

/// A printed advance or font size in points, as Word calculates with it.
pub fn points_f32(dots: i32) -> f32 {
    (dots * 5) as f32 / 3000.0 * 72.0
}

/// The font size as written: 11 pt is 11.04.
pub fn font_size(em: i32) -> f32 {
    number(f64::from(em) * super::DOT, 5)
        .parse()
        .unwrap_or_default()
}

/// Where Word starts a new text operation in `line` of a paragraph, as indices into the paragraph's
/// characters. Each one's numbers are rounded afresh, so the cuts matter for exact output.
///
/// `runs` holds where the paragraph's runs start, neighbours of the same formatting joined, and the
/// lines that [`restarts`] says count as one. `mode15` is Word's compatibility mode. `framed` says
/// whether a character's text has a border.
pub fn operations(
    paragraph: &[char],
    line: Range<usize>,
    runs: &[usize],
    mode15: bool,
    framed: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let mut starts = Vec::new();
    let (mut run, mut part) = (0, line.start);
    for i in line.clone() {
        let c = paragraph[i];
        if i == line.start || runs.binary_search(&i).is_ok() {
            run = runs[..runs.partition_point(|&r| r <= i)]
                .last()
                .copied()
                .unwrap_or(0);
            part = i;
            starts.push(i);
        } else {
            let whole = (i - run).is_multiple_of(if mode15 { 256 } else { 512 });
            // Every 256 characters of a run (512 before mode 15) and every 125 glyphs of what's left.
            if whole || i == part + 125 {
                part = i;
                starts.push(i);
            }
        }
        // Word prints a group of identical dashes or no-break spaces by itself. Only PDF rounding
        // restarts here; the printer's advance correction still runs across the whole line. Spaces of
        // text with a border are printed so too (951 of 951 in real documents; 4 of 5,600 in others).
        if c == '\u{AD}' {
            starts.push(i + 1);
        } else if matches!(c, '\\' | '™') {
            // Word gives each of these its own operation even when they repeat.
            starts.push(i);
            part = i + 1;
            starts.push(part);
        } else if matches!(c, '-' | '\u{2011}' | '–' | '—' | '\u{A0}' | '\u{2002}') || c == ' ' && framed(i) {
            if i == line.start || paragraph[i - 1] != c {
                starts.push(i);
            }
            if paragraph.get(i + 1) != Some(&c) {
                part = i + 1;
                starts.push(part);
            }
        }
        // Leading spaces stand apart at the start of a line or operation, and after a tab.
        if c == ' ' && (i == part || i > line.start && paragraph[i - 1] == '\t') {
            starts.push(
                i + paragraph[i..line.end]
                    .iter()
                    .take_while(|&&s| s == ' ')
                    .count(),
            );
        }
    }
    starts.sort_unstable();
    starts.dedup();
    starts.retain(|&i| i < line.end);
    starts
}

/// Word reads a document in stretches of whole runs, of at most 508 characters for the first and 512
/// for the others. It joins neighbouring runs of the same formatting, but not where one stretch ends
/// and the next begins.
#[derive(Clone, Default, Debug)]
pub struct Stretches {
    start: usize,
    at: usize,
}

impl Stretches {
    /// Counts the next run, of `len` characters (a paragraph's mark is a run of its own), and says
    /// whether a stretch starts with it.
    pub fn run(&mut self, len: usize) -> bool {
        let over = |s: &Self| s.at + len - s.start > if s.start == 0 { 508 } else { 512 };
        // (After a run that is a stretch by itself the next one starts anyway.)
        let starts = if self.at > self.start { over(self) } else { self.at > 0 };
        if starts {
            self.start = self.at;
        }
        // A longer run is a stretch by itself.
        let long = over(self);
        self.at += len;
        if long {
            self.start = self.at;
        }
        starts
    }
}

/// Before mode 15, Word doesn't start an operation one character after a line's start: the line that
/// starts at `line` counts as the start of its run then, which was `run`.
pub fn restarts(run: usize, line: usize) -> bool {
    line > run && (line + 1 - run).is_multiple_of(512)
}

/// One text operation: fills `adjust[k]` with the `TJ` number after glyph `k` (0 for none, and
/// always after the last) and returns `Tc`. `widths` are the font's `/Widths`.
pub fn text_op(widths: &[i32], advances: &[i32], size: f32, adjust: &mut Vec<i32>) -> f32 {
    text_op_by(widths, |k| points_f32(advances[k]), size, adjust)
}

/// [`text_op`] with the advances in points, one for each width.
pub fn text_op_by(widths: &[i32], advance: impl Fn(usize) -> f32, size: f32, adjust: &mut Vec<i32>) -> f32 {
    adjust.clear();
    let inner = widths.len().saturating_sub(1);
    let off = |k: usize| advance(k) - widths[k] as f32 / 1000.0 * size;
    let same = inner > 0 && (0..inner.min(7)).all(|k| (off(k) - off(0)).abs() < 0.01);
    let spacing = if same && off(0).abs() > 1e-5 {
        off(0)
    } else {
        0.0
    };
    let (mut font, mut printed) = (0f32, 0f32);
    for k in 0..inner {
        font += widths[k] as f32 / 1000.0 + spacing / size;
        printed += advance(k) / size;
        let gap = font - printed;
        if gap.abs() >= 0.003 {
            adjust.push((gap as f64 * 1000.0 + 0.5).trunc() as i32);
            (font, printed) = (0.0, 0.0);
        } else {
            adjust.push(0);
        }
    }
    if !widths.is_empty() {
        adjust.push(0);
    }
    spacing
}

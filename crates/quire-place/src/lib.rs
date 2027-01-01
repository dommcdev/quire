//! Puts a finished line where Word prints it: glyph advances, line starts and baselines in whole
//! dots of a 600 dpi printer.
//!
//! The rules and how they were measured are in `docs/research/word-text.md`; the numbered comments
//! refer to its rules. `tools/word_text.py` is the same model in Python, and the order of every
//! floating-point operation here follows it, because exact half dots are common.
//!
//! Exact positions are `f64` dots (1 dot = 2.4 twips = 0.12 pt); printed ones are `i32` dots.

pub mod hinted;
pub mod marks;
pub mod pages;
pub mod pdf;

/// Points per dot.
pub const DOT: f64 = 0.12;
/// Twips per dot.
pub const TWIPS: f64 = 2.4;

/// A correction window never ends past this many dots.
const CAP: i32 = 1023;
/// From an exact width to dots, inside a window.
const SCALE: f64 = 1.0 + 1.0 / 12800.0;
/// 1/4096 pt, per dot: every height and vertical position is a whole number of these.
const FINE: f64 = 4096.0 * DOT;

fn round(v: f64) -> i32 {
    (v + 0.5).floor() as i32
}

fn fine(v: f64) -> i32 {
    round(v * FINE + 1e-7)
}

/// Rounds dots to 1/4096 pt.
pub fn snap(v: f64) -> f64 {
    fine(v) as f64 / FINE
}

/// Floors dots to 1/4096 pt (used for document grid line advances).
fn floor_fine(v: f64) -> f64 {
    (v * FINE + 1e-7).floor() / FINE
}

/// An exact position or height in points, as a whole number of 1/4096 pt. `f32` holds those exactly up
/// to 4096 pt, and their sums.
pub fn points(v: f64) -> f32 {
    fine(v) as f32 / 4096.0
}

/// Points rounded to 1/4096 pt.
pub fn snap_points(pt: f32) -> f32 {
    points(from_points(pt))
}

/// Points in dots.
pub fn from_points(pt: f32) -> f64 {
    f64::from(pt) / DOT
}

/// An exact position or height in whole dots.
pub fn dots(v: f64) -> i32 {
    round(fine(v) as f64 / FINE)
}

/// The printed font size (rule 1).
pub fn em_dots(size_pt: f64) -> i32 {
    round(size_pt / DOT + 1e-9)
}

/// The exact width in dots of a design advance in 1/2048 em.
pub fn exact(advance: f64, size_pt: f64) -> f64 {
    advance * size_pt / 2048.0 / DOT
}

/// The starting advance of a glyph from a run with kerning or ligatures on: its shaped design
/// advance at the printed size (rule 4).
pub fn shaped_advance(advance: f64, em: i32) -> i32 {
    round(advance * em as f64 / 2048.0)
}

/// What an old `kern` table adds to the starting advance of a pair's first glyph (rule 8). Unlike
/// shaped advances it scales with the nominal size.
pub fn old_kern(kern: f64, size_pt: f64) -> i32 {
    round(kern * size_pt / 2048.0 / DOT)
}

/// What letter spacing (`w:spacing`, in twips) adds to a character's exact width and to its starting
/// advance (rule 22). The first is a whole number of 1/4096 pt; the second rounds the twips
/// themselves, halves away from zero. Spaced text has no ligatures: one glyph per character.
pub fn letter_spacing(twips: f64) -> (f64, i32) {
    let step = round(twips.abs() / TWIPS + 1e-9);
    let step = if twips < 0.0 { -step } else { step };
    (snap(twips / TWIPS), step)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    /// Layout width in dots: the shaped advance at the nominal size.
    pub exact: f64,
    /// Starting advance: the font's own width at the printed size.
    pub native: i32,
    pub space: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Exact width of the text area minus indents, in dots.
    pub width: f64,
    /// The same in whole dots: `dots(text area) - dots(indents)`.
    pub end: i32,
    pub align: Align,
    /// The paragraph's last line, which isn't stretched.
    pub last: bool,
    /// Compatibility mode 15: justified spaces of unequal width grow in proportion first.
    pub mode15: bool,
}

/// Writes the printed advance of every glyph to `out` and returns the dots between the line's
/// left edge and its first glyph (rules 5 to 7). Trailing spaces are included and hang.
pub fn place(glyphs: &[Glyph], line: &Line, out: &mut Vec<i32>) -> i32 {
    out.clear();
    let shown = glyphs.iter().rposition(|g| !g.space).map_or(0, |i| i + 1);
    let count = glyphs[..shown].iter().filter(|g| g.space).count();
    let free = line.width - glyphs[..shown].iter().fold(0.0, |t, g| t + g.exact);
    // A last line too is squeezed when that keeps a word on it.
    let fitted = !line.last || line.mode15 && free < 0.0;
    if line.align == Align::Justify && fitted && count > 0 {
        let mut wider = glyphs.to_vec();
        widen(wider[..shown].iter_mut().filter(|g| g.space).collect(), free, line.mode15);
        advances(wider.len(), out, |i| (wider[i].exact, wider[i].native));
        fit_end(out, shown, line.end, true);
        return 0;
    }
    advances(glyphs.len(), out, |i| (glyphs[i].exact, glyphs[i].native));
    fit_end(out, shown, line.end, false);
    let free = line.end - out[..shown].iter().sum::<i32>();
    match line.align {
        Align::Right => free,
        Align::Center => free.div_euclid(2),
        Align::Left | Align::Justify => 0,
    }
}


/// Shares `free` dots among a justified line's spaces in whole 1/4096 pt (rule 7). From mode 15 on they
/// grow in proportion to their widths, up to half, then equally; the running total is cut to whole
/// units. Before, all grow equally, and the first spaces take the units left over.
pub fn widen(spaces: Vec<&mut Glyph>, free: f64, mode15: bool) {
    let (units, count) = (fine(free), spaces.len() as i32);
    let total = spaces.iter().fold(0.0, |t, g| t + g.exact);
    let in_proportion = f64::from(units).min(total * FINE / 2.0);
    let equal = (f64::from(units) - in_proportion) / f64::from(count);
    let (mut passed, mut given) = (0.0, 0);
    for (i, g) in (0..).zip(spaces) {
        let more = if mode15 {
            passed += g.exact;
            let sum = in_proportion * passed / total + equal * f64::from(i + 1);
            let sum = (sum + 1e-6f64.copysign(sum)) as i32;
            sum - std::mem::replace(&mut given, sum)
        } else {
            units.div_euclid(count) + i32::from(i < units.rem_euclid(count))
        };
        let more = f64::from(more) / FINE;
        g.exact += more;
        g.native += stretch(more);
    }
}

/// Places a line containing inline pictures beside its letters (uniformly measured in Word):
/// picture advances are `floor(layout width / 2.4)` dots, text correction windows run across
/// pictures without counting them, and alignment uses the combined printed width. `out` has one
/// advance per glyph (pictures included); returns the shift from the line's left edge in dots.
pub fn place_with_pictures(glyphs: &[Glyph], picture: &[bool], sync_at: &[bool], line: &Line, out: &mut Vec<i32>) -> i32 {
    let shown = glyphs.iter().rposition(|g| !g.space).map_or(0, |i| i + 1);
    let count = (0..shown).filter(|&i| !picture[i] && glyphs[i].space).count();
    let free = line.width - glyphs[..shown].iter().fold(0.0, |t, g| t + g.exact);
    let fitted = !line.last || line.mode15 && free < 0.0;
    if line.align == Align::Justify && fitted && count > 0 {
        let mut gs = glyphs.to_vec();
        widen(gs[..shown].iter_mut().zip(picture).filter(|(g, p)| g.space && !**p).map(|(g, _)| g).collect(), free, line.mode15);
        advances_with_pictures(&gs, picture, sync_at, out);
        return 0;
    }
    advances_with_pictures(glyphs, picture, sync_at, out);
    let free = line.end - out[..shown].iter().sum::<i32>();
    match line.align {
        Align::Right => free,
        Align::Center => free.div_euclid(2),
        Align::Left | Align::Justify => 0,
    }
}

/// Pulls text advances back towards their exact widths window by window, ignoring pictures: at
/// each picture the preceding text is finished to its exact width, and the picture keeps its
/// whole-dot advance.
fn advances_with_pictures(glyphs: &[Glyph], picture: &[bool], sync_at: &[bool], out: &mut Vec<i32>) {
    out.clear();
    out.resize(glyphs.len(), 0);
    let mut window: Vec<usize> = Vec::new();
    let (mut xs, mut ptext) = (0.0f64, 0i32);
    let sync = |window: &[usize], out: &mut Vec<i32>, xs: f64, ptext: &mut i32| {
        if let Some(&last) = window.last() {
            let target = round(xs * SCALE);
            let diff = target - *ptext;
            if diff != 0 {
                out[last] += diff;
                *ptext = target;
            }
        }
    };
    for i in 0..glyphs.len() {
        if picture[i] {
            if sync_at[i] {
                sync(&window, out, xs, &mut ptext);
            }
            out[i] = glyphs[i].native;
            continue;
        }
        let g = glyphs[i];
        if !window.is_empty() && round((xs + g.exact) * SCALE) > CAP {
            sync(&window, out, xs, &mut ptext);
            window.clear();
            xs = 0.0;
            ptext = 0;
        }
        window.push(i);
        out[i] = g.native;
        xs += g.exact;
        ptext += g.native;
        if window.len() > 1 {
            let e = ptext - round(xs * SCALE);
            if e.abs() >= 2 {
                let c = e.signum();
                let prev = window[window.len() - 2];
                out[prev] -= c;
                ptext -= c;
            }
        }
    }
    sync(&window, out, xs, &mut ptext);
}

/// Text after a tab, up to the next one (rule 9): a piece of its own, whose correction starts afresh.
/// Writes its advances to `out` and returns its start relative to the text area's printed edge.
/// `stop` is the tab stop's exact distance from that edge, in dots; `align` is the stop's own. Spaces
/// that end the text don't count at a centred or right stop.
pub fn place_after_tab(glyphs: &[Glyph], stop: f64, align: Align, out: &mut Vec<i32>) -> i32 {
    out.clear();
    advances(glyphs.len(), out, |i| (glyphs[i].exact, glyphs[i].native));
    let shown = glyphs.iter().rposition(|g| !g.space).map_or(0, |i| i + 1);
    let width: i32 = out[..shown].iter().sum();
    match align {
        Align::Right => dots(stop) - width,
        Align::Center => dots(stop) - width.div_euclid(2),
        Align::Left | Align::Justify => dots(stop),
    }
}

/// Pulls starting advances back towards the exact widths, window by window (rule 5).
fn advances(len: usize, out: &mut Vec<i32>, glyph: impl Fn(usize) -> (f64, i32)) {
    let mut start = 0;
    while start < len {
        let (mut x, mut printed) = (0.0, 0);
        let mut i = start;
        while i < len {
            let (exact, native) = glyph(i);
            let target = round((x + exact) * SCALE);
            if i > start && target > CAP {
                break;
            }
            x += exact;
            printed += native;
            out.push(native);
            let off = printed - target;
            if i > start && off.abs() >= 2 {
                out[i - 1] -= off.signum();
                printed -= off.signum();
            }
            i += 1;
        }
        out[i - 1] -= printed - round(x * SCALE);
        start = i;
    }
}

/// What widening a space by `more` dots adds to its starting advance (rule 7).
pub fn stretch(more: f64) -> i32 {
    if more == 0.0 { 0 } else { round(more * SCALE) }
}

/// The last visible glyph of a justified line ends on the margin; no other line may pass it. Each of
/// the last glyphs takes one dot, as many as it's off by, and the last what's left.
pub fn fit_end(out: &mut [i32], shown: usize, end: i32, justified: bool) {
    let mut off = out[..shown].iter().sum::<i32>() - end;
    if shown == 0 || off == 0 || off < 0 && !justified {
        return;
    }
    let first = shown - shown.min(off.unsigned_abs() as usize);
    for advance in &mut out[first..shown - 1] {
        *advance -= off.signum();
        off -= off.signum();
    }
    out[shown - 1] -= off;
}

/// Left edge and width of a newspaper column, in whole dots (rule 18). `margin` is the page's left
/// margin; `before` has the width and following space of every column to the left. All in twips.
/// Equal columns are cut to whole twips: `floor((text width - spaces) / count)`.
pub fn column(margin: f64, before: &[(f64, f64)], width: f64) -> (i32, i32) {
    let left = before
        .iter()
        .fold(snap(margin / TWIPS), |x, (w, s)| x + snap((w + s) / TWIPS));
    (dots(left), dots(width / TWIPS))
}

/// Line spacing, with `w:line` in twips, or in 1/240 of a line for `Multiple`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spacing {
    Multiple(f64),
    AtLeast(f64),
    Exact(f64),
}

/// The vertical parts of a line, exact, in dots. They round separately, so they stay apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineBox {
    /// Paragraph space above, on its first line.
    pub before: f64,
    /// Includes the font's line gap and `lead`.
    pub ascent: f64,
    /// The part of the ascent that "at least" spacing added.
    pub lead: f64,
    pub descent: f64,
    /// What multiple spacing adds below.
    pub extra: f64,
    /// Document grid line advance snaps down (`floor`) to 1/4096 pt instead of nearest.
    pub snap_down: bool,
}

impl LineBox {
    /// `ascent` and `descent`: the largest on the line, exact, in dots, the ascent with the font's
    /// line gap (rules 10 to 12). `tallest`: the largest sum of the two in a single run, which is
    /// less than theirs when they come from different runs.
    pub fn new(ascent: f64, descent: f64, tallest: f64, spacing: Spacing, before: f64) -> Self {
        let part = |ascent, descent| Self {
            before: snap(before),
            ascent,
            lead: 0.0,
            descent,
            extra: 0.0,
            snap_down: false,
        };
        match spacing {
            Spacing::Exact(line) => {
                let height = fine(line / TWIPS);
                let below = height.div_euclid(5);
                part((height - below) as f64 / FINE, below as f64 / FINE)
            }
            Spacing::AtLeast(line) => {
                let taller = ascent.max(line / TWIPS - descent);
                Self {
                    lead: taller - ascent,
                    ..part(taller, descent)
                }
            }
            Spacing::Multiple(line) => {
                // The multiple counts the tallest run alone.
                let k = line / 240.0;
                let more = tallest * (k - 1.0);
                if k <= 1.0 {
                    part(ascent + descent + more - descent * k, descent * k)
                } else {
                    Self {
                        extra: more,
                        ..part(ascent, descent)
                    }
                }
            }
        }
    }

    /// Line box on an active vertical document grid (`w:docGrid`, `word-pages.md` Part 3).
    /// `pitch` is `Some(twips)` for a positive `w:linePitch` (lowered to 1/4096 pt), or `None`
    /// when `w:linePitch` is omitted/0 (per-line natural whole-dot pitch). `Exact` ignores the grid.
    pub fn grid(
        ascent: f64,
        descent: f64,
        pitch: Option<i32>,
        spacing: Spacing,
        before: f64,
    ) -> Self {
        if matches!(spacing, Spacing::Exact(_)) {
            return Self::new(ascent, descent, ascent + descent, spacing, before);
        }
        let natural = ascent + descent;
        let p = match pitch {
            Some(tw) => (f64::from(tw) * 204.8 + 1e-9).floor() / FINE,
            None => f64::from(dots(ascent) + dots(descent)),
        };
        if p <= 0.0 {
            return Self::new(ascent, descent, natural, spacing, before);
        }
        let k = (snap(natural) / snap(p) - 1e-9).ceil().max(1.0);
        let base = k * p;
        let (h, baseline) = match spacing {
            Spacing::AtLeast(line) => {
                // `atLeast 0` turns the grid's extra space off (`web/dc066d4d7ec5.doc`).
                let base = if line == 0.0 { natural } else { base };
                let h = base.max(line / TWIPS);
                // Extra space beyond the grid multiple goes above the baseline.
                (h, ascent + (base - natural) / 2.0 + (h - base))
            }
            Spacing::Multiple(line) => {
                let h = base.max(p * (line / 240.0));
                (h, ascent + (h - natural) / 2.0)
            }
            Spacing::Exact(_) => unreachable!(),
        };
        let desc = descent.min(h - baseline);
        let extra = (h - baseline - desc).max(0.0);
        Self {
            before: snap(before),
            ascent: baseline,
            lead: baseline - ascent,
            descent: desc,
            extra,
            snap_down: true,
        }
    }

    /// The next line's top is this one's plus `height()` and `snap(space after)`.
    pub fn height(&self) -> f64 {
        let total = self.ascent + self.descent + self.extra;
        self.before + if self.snap_down { floor_fine(total) } else { snap(total) }
    }

    /// What has to fit on the page: neither extra nor space after (rule 15).
    pub fn fit(&self) -> f64 {
        self.before + snap(self.ascent + self.descent)
    }

    /// The printed baseline of a line whose exact top is `top`, with paragraph space `after`
    /// below it (rule 14).
    pub fn baseline(&self, top: f64, after: f64) -> i32 {
        let (t, before, lead) = (dots(top), dots(self.before), dots(self.lead));
        let descent = dots(self.descent);
        let below = dots(self.extra + after);
        let height = self.height() + snap(after);
        if below != 0 {
            // The parts' whole dots may miss the height's. One dot of that moves the line.
            let ascent = dots(self.before + self.lead) + dots(self.ascent - self.lead);
            let off = dots(height) - below - descent - ascent;
            return t + ascent + (off > 0) as i32 - (off < -1) as i32;
        }
        // One dot too many: the descent gives it up if its fraction is the smaller, or on a tie.
        let one_over = before + dots(self.ascent) + descent > dots(height);
        let cut = one_over
            && before == 0
            && lead == 0
            && self.descent % 1.0 < self.ascent % 1.0 + 1.0 / FINE;
        (t + dots(height)).min(dots(top + height)) - descent + cut as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Line = Line {
        width: 200.0,
        end: 200,
        align: Align::Left,
        last: false,
        mode15: true,
    };

    fn run(text: &str, exact: f64, native: i32, line: Line) -> (i32, Vec<i32>) {
        let glyphs: Vec<_> = text
            .chars()
            .map(|c| Glyph {
                exact,
                native,
                space: c == ' ',
            })
            .collect();
        let mut out = vec![7];
        let shift = place(&glyphs, &line, &mut out);
        (shift, out)
    }

    #[test]
    fn empty_and_blank_lines() {
        for align in [Align::Left, Align::Justify] {
            assert_eq!(run("", 10.0, 10, Line { align, ..LEFT }), (0, vec![]));
            assert_eq!(
                run("  ", 10.0, 10, Line { align, ..LEFT }),
                (0, vec![10, 10])
            );
        }
        assert_eq!(
            run(
                "  ",
                10.0,
                10,
                Line {
                    align: Align::Right,
                    ..LEFT
                }
            )
            .0,
            200
        );
    }

    #[test]
    fn alignment_uses_printed_widths() {
        assert_eq!(
            run(
                "aaaaaaaaaa",
                10.4,
                10,
                Line {
                    align: Align::Center,
                    ..LEFT
                }
            )
            .0,
            48
        );
    }

    #[test]
    fn a_justified_line_ends_on_the_margin() {
        let (_, dx) = run(
            "aa aa aa  ",
            21.3,
            21,
            Line {
                align: Align::Justify,
                ..LEFT
            },
        );
        assert_eq!(dx[..8].iter().sum::<i32>(), 200);
    }

    #[test]
    fn justified_spaces_grow_in_whole_units() {
        // Free widths from Word's lines: 1/4096 pt, and what each space got of it.
        let grown = |widths: &[f64], free: f64, mode15| {
            let mut spaces: Vec<_> = widths.iter().map(|w| Glyph { exact: w / FINE, native: 0, space: true }).collect();
            widen(spaces.iter_mut().collect(), free / FINE, mode15);
            spaces.iter().zip(widths).map(|(g, w)| (g.exact * FINE - w).round() as i32).collect::<Vec<_>>()
        };
        assert_eq!(grown(&[4096.0; 18], 20012.8, false), [[1112; 15].as_slice(), &[1111; 3]].concat());
        assert_eq!(grown(&[1024.0, 2048.0, 1024.0], 1001.0, true), [250, 500, 251]);
        assert_eq!(grown(&[1024.0; 3], -500.0, true), [-166, -167, -167]);
        assert_eq!(grown(&[1000.0, 3000.0], 3001.0, true), [1000, 2001]);
    }

    #[test]
    fn the_last_letters_share_what_the_line_is_off_by() {
        let ends = |end| {
            let mut out = [20; 5];
            fit_end(&mut out, 5, end, true);
            out
        };
        assert_eq!(ends(99), [20, 20, 20, 20, 19]);
        assert_eq!(ends(98), [20, 20, 20, 19, 19]);
        assert_eq!(ends(97), [20, 20, 19, 19, 19]);
    }

    #[test]
    fn text_after_a_tab_starts_from_the_stop() {
        let glyphs = [Glyph {
            exact: 10.4,
            native: 10,
            space: false,
        }; 5];
        let mut out = vec![];
        let starts = [Align::Left, Align::Center, Align::Right]
            .map(|a| place_after_tab(&glyphs, 300.0, a, &mut out));
        assert_eq!((starts, out.iter().sum::<i32>()), ([300, 274, 248], 52));
    }

    #[test]
    fn columns() {
        // Measured: a half dot that only comes out right if every column is rounded on its own.
        assert_eq!(
            column(
                1535.0,
                &[(1521.0, 345.0), (1799.0, 348.0), (1450.0, 160.0)],
                1492.0
            ),
            (2983, 622)
        );
        assert_eq!(column(1460.0, &[(2879.0, 438.0); 2], 2879.0), (3373, 1200));
    }

    #[test]
    fn half_dots_round_by_their_twips() {
        let up = |t: f64| dots(t / TWIPS) - (t / TWIPS) as i32;
        assert_eq!([6.0, 18.0, 30.0, 42.0, 54.0].map(up), [1, 0, 1, 1, 0]);
    }

    #[test]
    fn starting_advances() {
        assert_eq!((em_dots(11.0), em_dots(10.5)), (92, 88));
        assert_eq!(shaped_advance(1139.0, 92), 51);
        // Tahoma "To" at 10 pt: 8.504 dots at the nominal size, 8.470 at the printed one.
        assert_eq!(old_kern(-209.0, 10.0), -9);
    }

    #[test]
    fn letter_spacing_rounds_twice() {
        let spacing = [18.0, -18.0, 1.0, -6.0, 0.0].map(letter_spacing);
        assert_eq!(spacing.map(|s| s.1), [8, -8, 0, -3, 0]);
        assert_eq!(spacing.map(|s| fine(s.0)), [3686, -3686, 205, -1229, 0]);
    }

    #[test]
    fn widths_in_the_pdf() {
        let width = |family, c, advance| pdf::width(family, false, false, c, advance, 2048);
        assert_eq!(
            (
                width("Arial", 'a', 1139),
                width("Calibri", 'i', 470),
                width("Verdana", 'l', 562)
            ),
            (556, 230, 272)
        );
    }

    #[test]
    fn documents_are_read_in_stretches() {
        let starts = |runs: &[usize]| {
            let mut s = pdf::Stretches::default();
            runs.iter().map(|&r| s.run(r)).collect::<Vec<_>>()
        };
        assert_eq!(starts(&[200, 308, 92, 420, 80]), [false, false, true, false, true]);
        assert_eq!(starts(&[200, 309, 91]), [false, true, false]);
        // A long run is a stretch by itself.
        assert_eq!(starts(&[900, 50, 50]), [false, true, false]);
        assert_eq!(starts(&[100, 900, 512, 1]), [false, true, true, true]);
    }

    #[test]
    fn operations_are_cut_by_length_and_at_hyphens() {
        let cut = |text: &str, line, runs: &[usize]| {
            pdf::operations(&text.chars().collect::<Vec<_>>(), line, runs, true, |_| false)
        };
        assert_eq!(cut("a well-known b - c", 0..18, &[0, 13]), [0, 6, 7, 13, 15, 16, 17]);
        assert_eq!(cut("a -- b", 0..6, &[0]), [0, 2, 4, 5]);
        assert_eq!(cut("a well-known", 0..7, &[0]), [0, 6]);
        assert_eq!(cut(&"x".repeat(300), 10..300, &[0]), [10, 135, 256]);
        assert_eq!(
            cut(&(" ".repeat(256) + " always"), 250..263, &[0]),
            [250, 256, 257]
        );
        assert_eq!(cut("", 0..0, &[0]), [0; 0]);
        // A space that starts a run stands alone, and so does a hyphen that doesn't break.
        assert_eq!(cut("two runs", 0..8, &[0, 3]), [0, 3, 4]);
        assert_eq!(cut("a\u{2011}b\u{AD}c", 0..5, &[0]), [0, 1, 2, 4]);
        // Word's separator probes split consecutive backslashes and trademark signs,
        // and the following space, but leave forward slashes in their text.
        assert_eq!(cut(r"a\\ b/c™™d", 0..10, &[0]), [0, 1, 2, 3, 4, 7, 8, 9]);
        // Every space stands alone in text with a border.
        let text: Vec<char> = "a few  words".chars().collect();
        assert_eq!(pdf::operations(&text, 0..12, &[0], true, |i| i > 1), [0, 5, 7]);
        // Before mode 15, a line that starts at character 511 counts as a run's start.
        assert!(pdf::restarts(0, 511) && pdf::restarts(511, 1022) && !pdf::restarts(0, 512) && !pdf::restarts(0, 0));
    }

    #[test]
    fn numbers_as_word_writes_them() {
        let five = |v| pdf::number(v, 5);
        assert_eq!(
            [
                five(0.0),
                five(72.024),
                five(545.952),
                five(9.99996),
                five(100.0)
            ],
            ["0", "72.024", "545.95", "10", "100"]
        );
    }

    #[test]
    fn doc_grid_line_boxes_match_word() {
        // Arial 10 pt (usWinAscent 1854 + gap 67, usWinDescent 434, upm 2048), Word probes
        // `r5b_a10_lp312_l300_20`, `g2_al_a10_480`, `g5_lines_nopitch`, `g1_exact300_lp360`.
        let asc = (1854.0 + 67.0) * 10.0 / 2048.0 / DOT;
        let desc = 434.0 * 10.0 / 2048.0 / DOT;
        // linePitch=312 lowers to 63897/4096 pt; auto 300 snaps down to 79871/4096 pt.
        let g300 = LineBox::grid(asc, desc, Some(312), Spacing::Multiple(300.0), 0.0);
        assert_eq!((g300.height() * FINE).round() as i32, 79871);
        // atLeast 480 (200 dots) on linePitch=360 (150 dots): extra 50 dots goes above baseline
        // (`g2_al_a10_480`: 600 + round(78.17 + (150 - 95.83)/2 + 50) = 755 dots).
        let al = LineBox::grid(asc, desc, Some(360), Spacing::AtLeast(480.0), 0.0);
        assert_eq!(al.baseline(600.0, 0.0), 755);
        // Active grid without linePitch snaps to whole-dot natural height (dots(asc)+dots(desc)=96).
        let nat = LineBox::grid(asc, desc, None, Spacing::Multiple(240.0), 0.0);
        assert_eq!(dots(nat.height()), dots(asc) + dots(desc));
        // Exact bypasses the grid entirely.
        let ex = LineBox::grid(asc, desc, Some(360), Spacing::Exact(300.0), 0.0);
        assert_eq!(ex, LineBox::new(asc, desc, asc + desc, Spacing::Exact(300.0), 0.0));
    }
}

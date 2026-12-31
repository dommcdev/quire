//! Lines and fills that go with placed text: underlines, strikethrough and highlights (rules 19 to 21).
//!
//! All start and end where the text they cover is printed. None covers a line's trailing spaces.

use crate::{LineBox, dots, round};

/// A horizontal bar in whole dots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    /// Its upper edge below the baseline; negative is above.
    pub top: i32,
    pub height: i32,
}

/// One run's part of an underline. Font values are in 1/2048 em.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Underlined {
    /// `post.underlinePosition` with its sign turned: positive is below the baseline.
    pub position: f64,
    /// `post.underlineThickness`.
    pub thickness: f64,
    pub em: i32,
    /// From [`windows_descent`].
    pub descent: i32,
    /// Printed width of the run's part, with trailing spaces.
    pub width: i32,
}

fn scaled(v: f64, em: i32) -> i32 {
    round(v * em as f64 / 2048.0)
}

/// The mean of what `value` gives for each run, weighted by printed width.
fn mean(runs: &[Underlined], value: impl Fn(&Underlined) -> i32) -> i32 {
    let total: i64 = runs.iter().map(|r| r.width as i64).sum();
    if total == 0 {
        return runs.first().map_or(0, value);
    }
    let sum: i64 = runs.iter().map(|r| value(r) as i64 * r.width as i64).sum();
    round(sum as f64 / total as f64)
}

/// The one line under neighbouring underlined runs (rule 19).
pub fn underline(runs: &[Underlined]) -> Bar {
    let height = |r: &Underlined| scaled(r.thickness, r.em).max(1);
    Bar {
        top: mean(runs, |r| {
            scaled(r.position, r.em).min(r.descent - height(r))
        }),
        height: mean(runs, height),
    }
}

/// The two lines of a double underline (rule 19).
pub fn double_underline(runs: &[Underlined]) -> [Bar; 2] {
    // Upper line's top, both heights and the gap between them, for one run.
    let parts = |r: &Underlined| {
        let position = scaled(r.position, r.em);
        let single = scaled(r.thickness, r.em).max(1);
        let height = (single + 1).div_euclid(2);
        let upper = (position + 1).div_euclid(2);
        let lower = (position + single / 2).max(upper + height + 8);
        let over = (lower + height - r.descent).max(0);
        if upper < over {
            let height = height.min((r.descent - 8).div_euclid(2));
            return (0, height, r.descent - 2 * height);
        }
        (upper - over, height, lower - upper - height)
    };
    let top = mean(runs, |r| parts(r).0);
    let height = mean(runs, |r| parts(r).1);
    let gap = mean(runs, |r| parts(r).2);
    [top, top + height + gap].map(|top| Bar { top, height })
}

/// A run's strikethrough (rule 20), from `OS/2.yStrikeoutPosition` and `yStrikeoutSize` in 1/2048
/// em. Neighbours whose bars are equal are drawn as one.
pub fn strikethrough(position: f64, size: f64, em: i32) -> Bar {
    Bar {
        top: -scaled(position, em),
        height: scaled(size, em).max(1),
    }
}

/// The same for double strikethrough: one height above and one below the single line.
pub fn double_strikethrough(position: f64, size: f64, em: i32) -> [Bar; 2] {
    let Bar { top, height } = strikethrough(position, size, em);
    [top - height, top + height].map(|top| Bar { top, height })
}

/// Vertical text alignment mode (`w:textAlignment`), for [`text_alignment_offset`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Top,
    Center,
    Bottom,
}

/// Windows' GDI vertical metrics `(tmAscent, tmDescent)` in whole dots at a printed size `em`:
/// when `USE_TYPO_METRICS` is set (e.g. Aptos), scaled typographic metrics; otherwise from the
/// font's `VDMX` table if it lists `em` (skipping charset 0), or scaled `OS/2.usWinAscent`/`usWinDescent`
/// (in 1/2048 em).
pub fn windows_vertical_metrics(
    vdmx: Option<&[u8]>,
    use_typo: bool,
    ascent_2048: f64,
    descent_2048: f64,
    em: i32,
) -> (i32, i32) {
    if !use_typo
        && let Some((a, d)) = vdmx.and_then(|table| listed_metrics(table, em))
    {
        return (a, d);
    }
    (scaled(ascent_2048, em), scaled(descent_2048, em))
}

/// Downward baseline offset, in whole dots, from a line's vertical alignment anchor line
/// (`w:textAlignment`: `top`, `center`, `bottom`) for a run with GDI `(ascent, descent)` from
/// [`windows_vertical_metrics`] (measured in Word, modes 11-15).
pub fn text_alignment_offset(align: TextAlign, ascent: i32, descent: i32) -> i32 {
    match align {
        TextAlign::Top => ascent - 1,
        TextAlign::Center => (ascent - descent + 1).div_euclid(2),
        TextAlign::Bottom => -(descent.div_euclid(2)),
    }
}

/// Windows' descent of a font at a printed size, which underlines don't pass: from the font's
/// `VDMX` table if it lists that size, or `OS/2.usWinDescent` (in 1/2048 em).
pub fn windows_descent(vdmx: Option<&[u8]>, win_descent: f64, em: i32) -> i32 {
    vdmx.and_then(|table| listed_metrics(table, em).map(|(_, d)| d))
        .unwrap_or_else(|| scaled(win_descent, em))
}

fn listed_metrics(table: &[u8], em: i32) -> Option<(i32, i32)> {
    let word = |at: usize| Some(u16::from_be_bytes([*table.get(at)?, *table.get(at + 1)?]));
    let count = word(4)? as usize;
    let ratio = (0..count).find(|i| {
        let Some(&[charset, x, low, high]) = table.get(6 + i * 4..10 + i * 4) else {
            return false;
        };
        // Charset 0 is for other characters: Windows passes over it (Tahoma).
        charset != 0 && ((x, low, high) == (0, 0, 0) || x == 1 && low <= 1 && high >= 1)
    })?;
    let group = word(6 + count * 4 + ratio * 2)? as usize;
    (0..word(group)? as usize)
        .map(|i| group + 4 + i * 6)
        .find(|&at| word(at).map(i32::from) == Some(em))
        .and_then(|at| Some((i32::from(word(at + 2)? as i16), -i32::from(word(at + 4)? as i16))))
}

impl LineBox {
    /// Top and bottom, in dots, of a highlight on this line (rule 21): its text's height without
    /// the space above and below. `baseline` is what [`LineBox::baseline`] gave for `top` and `after`.
    pub fn highlight(&self, top: f64, baseline: i32, after: f64) -> (i32, i32) {
        let t = dots(top);
        let above = dots(self.before + self.lead);
        let (ascent, descent) = (dots(self.ascent - self.lead), dots(self.descent));
        let below = dots(self.extra + after);
        let height = self.height() + crate::snap(after);
        let end = dots(top + height);
        let start = match above {
            0 => t,
            _ => {
                let short = below == 0 && t + dots(height) > end;
                (t + above - short as i32).min(baseline - ascent)
            }
        };
        if below == 0 {
            return (start, end);
        }
        let over = dots(height) < above + ascent + descent + below;
        (start, (baseline + descent).max(end - below + over as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descents_from_the_table() {
        // Two ranges (charset 0, then 1) sharing one group with sizes 67 and 71.
        let table = [
            0, 0, 0, 1, 0, 2, 0, 1, 1, 1, 1, 1, 1, 1, 0, 18, 0, 18, 0, 2, 67, 71, 0, 67, 0, 60,
            0xff, 0xf1, 0, 71, 0, 64, 0xff, 0xf0,
        ];
        let at = |em| windows_descent(Some(&table), 434.0, em);
        assert_eq!([at(67), at(71), at(75)], [15, 16, 16]);
        assert_eq!(windows_descent(None, 434.0, 67), 14);
        assert_eq!(windows_descent(Some(&table[..20]), 434.0, 67), 14);
    }

    #[test]
    fn nothing_underlined() {
        assert_eq!(underline(&[]), Bar { top: 0, height: 0 });
    }
}

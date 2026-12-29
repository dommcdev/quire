//! Breaks paragraphs into pages the way Word does (`docs/research/word-text.md`, rules 15 to 17).

use crate::{LineBox, snap};

/// A paragraph's lines and spacing, in dots.
#[derive(Clone, Copy, Debug, Default)]
pub struct Paragraph<'a> {
    /// Without the paragraph's space before.
    pub lines: &'a [LineBox],
    pub before: f64,
    pub after: f64,
    pub widow_control: bool,
    pub keep_lines: bool,
    pub keep_next: bool,
    /// "Page break before", or a page break as its first character.
    pub page_break: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedLine {
    pub page: usize,
    /// From the top of the text area. `line.baseline(area_top + top, after)` is the printed baseline.
    pub top: f64,
    /// With its share of paragraph space before.
    pub line: LineBox,
    pub after: f64,
}

struct Row {
    paragraph: usize,
    line: usize,
    before: f64,
    after: f64,
}

/// `height`: the text area's, exact. `normal`: an empty paragraph in the document's default style;
/// Word wants room for it below a last paragraph that is kept with the next.
pub fn paginate(
    paragraphs: &[Paragraph],
    height: f64,
    mode15: bool,
    normal: Paragraph,
) -> Vec<PlacedLine> {
    let closing = paragraphs.last().is_some_and(|p| p.keep_next);
    let paragraph = |i: usize| paragraphs.get(i).unwrap_or(&normal);
    let mut rows = Vec::new();
    let mut previous = 0.0;
    for i in 0..paragraphs.len() + closing as usize {
        let p = paragraph(i);
        rows.extend((0..p.lines.len()).map(|line| Row {
            paragraph: i,
            line,
            before: if line == 0 {
                snap((p.before - previous).max(0.0))
            } else {
                0.0
            },
            after: if line + 1 == p.lines.len() {
                snap(p.after)
            } else {
                0.0
            },
        }));
        previous = p.after;
    }

    // May a page that starts at `start` end before row `at`, if row `full` didn't fit? Higher
    // levels give up keep with next, then keep lines, then widow control.
    let may_end = |start: usize, at: usize, full: usize, level: u8| {
        let Row {
            paragraph: i, line, ..
        } = rows[at];
        let p = paragraph(i);
        if line == 0 {
            return level > 0 || p.page_break || !paragraph(rows[at - 1].paragraph).keep_next;
        }
        if !mode15 && level == 0 && p.keep_next && rows[full].paragraph != i {
            return false;
        }
        let two_each = line.min(at - start) >= 2 && p.lines.len() - line >= 2;
        level > 2 || (level > 1 || !p.keep_lines) && (!p.widow_control || two_each)
    };

    let height = snap(height) + 1e-9;
    let mut placed: Vec<PlacedLine> = Vec::with_capacity(rows.len());
    let (mut start, mut page) = (0, 0);
    while start < rows.len() {
        let mut top = 0.0;
        let mut end = start;
        while let Some(row) = rows.get(end) {
            let p = paragraph(row.paragraph);
            let forced = row.line == 0 && p.page_break;
            if end > start && forced {
                break;
            }
            // Space before is dropped at the top of a page, but still takes part in rounding.
            if end == start && page > 0 && (mode15 || !forced) {
                top -= row.before;
            }
            let line = LineBox {
                before: row.before,
                ..p.lines[row.line]
            };
            if end > start && top + line.fit() > height {
                break;
            }
            placed.push(PlacedLine {
                page,
                top,
                line,
                after: row.after,
            });
            top += line.height() + row.after;
            end += 1;
        }
        if rows
            .get(end)
            .is_some_and(|r| r.line > 0 || !paragraph(r.paragraph).page_break)
        {
            let best = (0..4).find_map(|level| {
                (start + 1..=end)
                    .rev()
                    .find(|&at| may_end(start, at, end, level))
            });
            end = best.unwrap_or(end);
            placed.truncate(end);
        }
        start = end;
        page += 1;
    }
    placed.truncate(rows.len() - if closing { normal.lines.len() } else { 0 });
    placed
}

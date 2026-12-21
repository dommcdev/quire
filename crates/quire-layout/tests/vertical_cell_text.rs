//! Turned table-cell text (`w:textDirection`), measured in Word with 75pt wide cells: it never makes
//! a row that has upright cells taller but wraps to the height they give it (all rows of a merged
//! cell), its lines are 1/32 em taller than upright ones, start at the near side's margin or end at
//! the far border, and are cut off at the cell.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const WORDS: &str = "one two three four five six seven eight nine ten";

fn para(text: &str) -> Block {
    let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all("Calibri"), size: Some(22), ..Default::default() }));
    p.props.space_before = Some(0);
    p.props.space_after = Some(0);
    p.props.line = Some(LineSpacing::Multiple(1.0));
    Block::para(p)
}

struct Turned {
    lines: Vec<String>,
    /// From the first line's top to the last one's bottom.
    height: f32,
    /// How far the first line starts from the side the lines stack away from.
    start: f32,
    cell: (f32, f32),
    clip: bool,
}

/// A bordered table with turned `WORDS` at the left and an upright letter at the right, its rows at
/// least `heights` twips tall, and the turned cell merged down all of them.
fn table(heights: &[i32], dir: TextDirection, align: VAlign) -> (Turned, f32) {
    let mut t = Table::new(heights.len(), 2, 3000, Arc::default());
    t.props.cell_margins = Margins { left: Some(100), right: Some(300), top: Some(0), bottom: Some(0) };
    for (ri, r) in t.rows.iter_mut().enumerate() {
        r.props.height = (heights[ri] > 0).then_some((heights[ri], HeightRule::AtLeast));
        r.cells[1].blocks = vec![para("x")];
        let p = &mut r.cells[0].props;
        (p.text_dir, p.v_align) = (dir, align);
        if heights.len() > 1 {
            p.v_merge = if ri == 0 { VMerge::Restart } else { VMerge::Continue };
        }
    }
    t.rows[0].cells[0].blocks = vec![para(WORDS)];
    let d = Document { body: vec![Block::Table(Arc::new(t)), para("")], ..Default::default() };
    let l = Engine::new().layout(&d);
    let turned = l.pages[0].items.iter().find_map(|it| {
        let Item::Shape { w, h, text, .. } = it else { return None };
        let s = text.first()?;
        let Item::Para(p) = s.items.first()? else { return None };
        let text = WORDS;
        let lines = &p.layout.lines;
        Some(Turned {
            lines: lines.iter().map(|l| text[l.bytes.start as usize..l.bytes.end as usize].trim().to_string()).collect(),
            height: lines.iter().map(|l| l.height).sum(),
            start: p.line_top(0) - (s.cy - w / 2.0),
            cell: (*w, *h),
            clip: s.clip,
        })
    });
    (turned.expect("turned text"), l.tables[0].bottom - l.tables[0].top)
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.3, "{a} vs {b}");
}

#[test]
fn turned_text_wraps_to_the_row_and_has_taller_lines() {
    let (t, _) = table(&[1400], TextDirection::BtLr, VAlign::Top);
    assert_eq!(t.lines, ["one two three", "four five six", "seven eight", "nine ten"]);
    close(t.height, 4.0 * 13.8);
    close(t.start, 5.0);
    assert!(t.clip);
    // The lines of tbRl text stack from the right margin.
    close(table(&[1400], TextDirection::TbRl, VAlign::Top).0.start, 15.0);
}

#[test]
fn turned_text_does_not_make_a_row_taller() {
    let (t, h) = table(&[0], TextDirection::BtLr, VAlign::Top);
    assert!(t.lines.len() > 10, "{:?}", t.lines);
    assert!(h < 16.0, "{h}");
}

#[test]
fn merged_turned_text_runs_along_all_its_rows() {
    let (t, h) = table(&[1000, 1200], TextDirection::BtLr, VAlign::Top);
    assert!(t.cell.1 > 109.0, "{:?}", t.cell);
    // The first row alone would need five.
    assert!(t.lines.len() <= 3, "{:?}", t.lines);
    assert!((109.0..114.0).contains(&h), "{h}");
}

#[test]
fn turned_text_aligns_against_the_far_border_and_overflows_both_ways() {
    let (t, _) = table(&[1400], TextDirection::BtLr, VAlign::Bottom);
    close(t.start + t.height, t.cell.0);
    let (t, _) = table(&[1400], TextDirection::BtLr, VAlign::Center);
    close(t.start, 5.0 + (t.cell.0 - 5.0 - t.height) / 2.0);
    let (t, _) = table(&[500], TextDirection::BtLr, VAlign::Center);
    assert!(t.start < 0.0 && t.start + t.height > t.cell.0, "{} {}", t.start, t.height);
}

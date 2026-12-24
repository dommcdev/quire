//! What counts for the least height of a line or a row, and how columns in percent make room for
//! the words of others (all measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn exact(text: &str, line: f32) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props = ParaProps { line: Some(LineSpacing::Exact((line * 20.0) as i32)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    p
}

/// The top of the second of two paragraphs, the first being `p`.
fn below(p: Paragraph) -> f32 {
    let mut doc = Document::default();
    doc.body = vec![Block::para(p), Block::para(Paragraph::new("x", Arc::default()))];
    let page = &Engine::new().layout(&doc).pages[0];
    page.items.iter().filter_map(|it| if let Item::Para(p) = it { Some(p.oy) } else { None }).fold(0.0, f32::max)
}

#[test]
fn the_mark_of_a_comment_takes_no_part_in_the_height_of_its_line() {
    let size = |half: u32| Arc::new(CharProps { size: Some(half as _), ..Default::default() });
    let with = |text: &str, half| {
        let mut p = Paragraph::new(text, size(40));
        p.mark = size(40);
        p.insert_object(text.len(), Inline::CommentRef(1), &size(half));
        p
    };
    let mut plain = Paragraph::new("", size(40));
    plain.mark = size(40);
    let empty = below(plain);
    for half in [16, 60] {
        assert!((below(with("", half)) - empty).abs() < 0.01, "{half}: {} not {empty}", below(with("", half)));
        assert!((below(with("x", half)) - empty).abs() < 0.01);
    }
}

#[test]
fn a_row_of_a_least_height_has_its_top_border_besides() {
    // Rows of 20pt between lines of 3pt, the last with its lower one.
    let rows = |room: f32| {
        let mut doc = Document::default();
        let s = Arc::make_mut(&mut doc.final_section);
        (s.page_w, s.page_h) = (11906, 8391);
        (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
        let mut t = Table::new(2, 1, 9016, Arc::default());
        let line = Some(Border { style: BorderStyle::Single, size: 24, space: 0, color: Color::Auto });
        t.props.borders = Some(Borders { top: line, bottom: line, between: line, ..Default::default() });
        for row in &mut t.rows {
            row.props.height = Some((400, HeightRule::AtLeast));
            row.cells[0].blocks = vec![Block::para(exact("x", 10.0))];
        }
        doc.body = vec![Block::para(exact("filler", 275.55 - room)), Block::Table(Arc::new(t))];
        Engine::new().layout(&doc).pages[0].items.iter().filter(|it| matches!(it, Item::Para(_))).count() - 1
    };
    assert_eq!(rows(49.5), 2);
    assert_eq!(rows(48.5), 1);
    assert_eq!(rows(46.5), 1);
}

const WORD: &str = "Incomprehensibly";

/// The widths of the columns of a 300pt table holding `cells`: their text and width in percent.
fn widths(cells: &[(&str, Option<i32>)]) -> Vec<f32> {
    let mut t = Table::new(1, cells.len(), 3000, Arc::default());
    t.props.width = TblWidth { w: 6000, kind: WidthType::Dxa };
    for (cell, (text, pct)) in t.rows[0].cells.iter_mut().zip(cells) {
        cell.blocks = vec![Block::para(Paragraph::new(text, Arc::default()))];
        cell.props.width = pct.map_or(TblWidth { w: 0, kind: WidthType::Auto }, |p| TblWidth { w: p * 50, kind: WidthType::Pct });
    }
    let mut doc = Document::default();
    doc.body = vec![Block::Table(Arc::new(t))];
    let edges = Engine::new().layout(&doc).tables[0].edges.clone();
    edges.windows(2).map(|e| e[1] - e[0]).collect()
}

fn close(got: &[f32], expected: &[f32]) {
    assert!(got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.3), "{got:?}, not {expected:?}");
}

#[test]
fn what_a_word_needs_over_its_percentage_comes_from_the_others_alike() {
    let w = widths(&[("a", Some(50)), (WORD, Some(10)), ("b", Some(40))]);
    let lack = (w[1] - 30.0) / 2.0;
    assert!(lack > 10.0);
    close(&w, &[150.0 - lack, w[1], 120.0 - lack]);
    // Percentages that don't add up to a whole are stretched first.
    let w = widths(&[("a", Some(25)), (WORD, Some(5)), ("b", Some(20))]);
    close(&w, &[150.0 - lack, w[1], 120.0 - lack]);
}

#[test]
fn percentages_shrink_alike_where_the_words_of_others_leave_too_little() {
    let w = widths(&[("a", Some(60)), ("b", Some(30)), (WORD, None)]);
    close(&w, &[(300.0 - w[2]) * 2.0 / 3.0, (300.0 - w[2]) / 3.0, w[2]]);
}

#[test]
fn a_column_may_be_as_narrow_as_a_word_parted_at_its_soft_hyphen() {
    let width = |text| widths(&[("a", Some(98)), (text, Some(2))])[1];
    let (parted, whole) = (width("Incompre\u{AD}hensibly"), width("Incomprehensibly"));
    assert!((parted - width("Incompre-")).abs() < 0.3, "{parted}");
    assert!(whole > parted + 10.0);
}

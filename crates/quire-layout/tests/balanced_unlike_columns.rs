//! Balanced columns before Word 2013 whose text doesn't fit when divided evenly, for their widths or their lines of
//! several heights. Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// How many lines the first column has, and how far below its top the text after the columns starts, for
/// lines of these heights.
fn first_column(heights: &[(usize, i32)], text: &str, widths: Vec<(i32, i32)>, widows: bool) -> (usize, f32) {
    let para = |text: &str, height: i32| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props = ParaProps { line: Some(LineSpacing::Exact(height * 20)), widow_control: Some(widows), ..Default::default() };
        p
    };
    let section = |columns, start, column_widths| Section { page_w: 12240, page_h: 15840, margin_left: 1022, margin_right: 1022, margin_top: 1440, margin_bottom: 1440, columns, column_space: 720, start, column_widths, ..Default::default() };
    let mut paras: Vec<Paragraph> = heights.iter().flat_map(|&(n, h)| (0..n).map(move |_| h)).map(|h| para(if h > 30 { text } else { "x" }, h)).collect();
    paras.last_mut().unwrap().section = Some(Arc::new(section(2, SectionStart::NextPage, widths)));
    paras.push(para("after", 10));
    let mut d = Document { body: paras.into_iter().map(Block::para).collect(), ..Default::default() };
    d.final_section = Arc::new(section(1, SectionStart::Continuous, vec![]));
    Arc::make_mut(&mut d.settings).compat_mode = 11;
    let l = Engine::new().layout(&d);
    let paras = || l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p) } else { None });
    let last = paras().last().unwrap();
    let first = paras().filter(|p| p.x < 130.0 && p.path != last.path).map(|p| p.lines.len()).sum();
    (first, last.oy + last.layout.lines[last.lines.start as usize].top - 72.0)
}

#[test]
fn a_line_that_nearly_fits_stays_in_the_first_column() {
    // Divided evenly 152pt: 11 lines and the others would need 157pt, and Word goes on to 160.
    let (n, y) = first_column(&[(12, 13), (9, 16)], "x", vec![], true);
    assert_eq!(n, 12);
    assert!((y - 156.0).abs() < 0.6, "{y}");
    // But a tall one doesn't.
    assert_eq!(first_column(&[(3, 13), (3, 48), (6, 16)], "x", vec![], true).0, 5);
}

#[test]
fn columns_of_other_widths_are_as_low_as_their_own_lines() {
    let widths = vec![(1408, 270), (8518, 0)];
    // The heading has several lines in the first column and one in the second.
    let (n, y) = first_column(&[(9, 13), (2, 32), (5, 16)], "Barrow County Board", widths.clone(), true);
    assert_eq!(n, 9);
    assert!((y - 144.0).abs() < 0.6, "{y}");
}

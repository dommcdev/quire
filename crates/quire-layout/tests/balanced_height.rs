//! Where the text below balanced columns starts. Before Word 2013 the columns are at least as high
//! as the section's lines and spacing divided evenly, and the last space after adds nothing to
//! that; from Word 2013 on it does. Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// How far below the page's top margin the text after a section with this many columns and lines
/// (12pt each) and this space after starts, and how many lines its first column has.
fn below(compat: u8, columns: u16, lines: usize, after: i32) -> (f32, usize) {
    let para = |lines: usize, after: i32| {
        let mut p = Paragraph::new(&vec!["x"; lines].join(&LINE_BREAK.to_string()), Arc::default());
        p.props = ParaProps { line: Some(LineSpacing::Exact(240)), space_before: Some(0), space_after: Some(after * 20), widow_control: Some(false), ..Default::default() };
        p
    };
    let section = |columns, start| Section { page_w: 12240, page_h: 15840, margin_left: 1440, margin_right: 1440, margin_top: 1440, margin_bottom: 1440, columns, column_space: 360, start, ..Default::default() };
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    let mut columns_text = para(lines, after);
    columns_text.section = Some(Arc::new(section(columns, SectionStart::NextPage)));
    d.body = [columns_text, para(1, 0)].map(Block::para).to_vec();
    d.final_section = Arc::new(section(1, SectionStart::Continuous));
    let l = Engine::new().layout(&d);
    let mut paras = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p) } else { None });
    let first = paras.next().unwrap().lines.len();
    let last = paras.last().unwrap();
    (last.oy + last.layout.lines[last.lines.start as usize].top - 72.0, first)
}

#[test]
fn text_below_balanced_columns() {
    // (columns, lines, space after), then Word 2010 and Word 2013.
    for (case, old, new) in [
        // (Fewer lines than columns, whose height is then one line's.)
        ((2, 1, 20), (32.0, 1), (32.0, 1)),
        ((2, 5, 5), (36.0, 3), (36.0, 3)),
        ((2, 5, 20), (40.0, 3), (44.0, 3)),
        ((2, 5, 50), (55.0, 4), (74.0, 3)),
        ((2, 6, 10), (41.0, 3), (46.0, 3)),
        ((3, 15, 10), (63.4, 5), (70.0, 5)),
        ((3, 16, 20), (72.0, 6), (72.0, 6)),
        ((3, 17, 50), (84.7, 7), (110.0, 6)),
    ] {
        for (compat, word) in [(12, old), (14, old), (15, new)] {
            let (y, n) = below(compat, case.0, case.1, case.2);
            assert!((y - word.0).abs() < 0.2 && n == word.1, "{compat} {case:?}: {y} {n}, Word {word:?}");
        }
    }
}

//! Run shading and highlight fill the line's text height, not the run's own, and stop before the
//! spaces ending a line. Spaces don't size a line whatever their font size. Measured in Word.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn sized(size: u16, yellow: bool) -> Arc<CharProps> {
    let highlight = yellow.then_some(Highlight::Rgb(Rgb(0xFFFF00)));
    Arc::new(CharProps { size: Some(size), highlight, fonts: Fonts::all("Liberation Serif"), ..Default::default() })
}

fn lay(runs: &[(&str, u16, bool)], line: LineSpacing) -> Arc<ParaLayout> {
    let mut p = Paragraph::new("", Arc::default());
    for &(t, size, yellow) in runs {
        p.insert_str(p.len(), t, &sized(size, yellow));
    }
    p.props.line = Some(line);
    let mut d = Document::default();
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else { panic!("expected a paragraph") };
    pp.layout.clone()
}

/// The highlighted boxes, `(x, y from the line's top, w, h)`.
fn boxes(pl: &ParaLayout) -> Vec<(f32, f32, f32, f32)> {
    let lit = pl.frags.iter().filter(|f| pl.shaped.styles[f.style as usize].highlight.is_some());
    lit.filter_map(|f| highlight_box(pl, f)).map(|(x, y, w, h)| (x, y + pl.lines[0].baseline, w, h)).collect()
}

#[test]
fn highlight_is_as_tall_as_the_lines_text() {
    let cases = [
        // (spacing, top, height) with 22pt text beside an 11pt highlight.
        (LineSpacing::Multiple(1.0), 0.0, 25.3),
        (LineSpacing::Multiple(2.0), 0.0, 25.3),
        (LineSpacing::Multiple(200.0 / 240.0), 0.0, 21.1),
        (LineSpacing::Exact(800), 0.0, 40.0),
        (LineSpacing::Exact(300), 0.0, 15.0),
        (LineSpacing::AtLeast(800), 14.7, 25.3),
    ];
    for (line, top, height) in cases {
        let pl = lay(&[("ab", 22, false), ("cd", 22, true), ("Ef", 44, false)], line);
        let b = boxes(&pl);
        assert_eq!(b.len(), 1);
        assert!((b[0].1 - top).abs() < 0.3 && (b[0].3 - height).abs() < 0.3, "{line:?}: {b:?}");
    }
}

#[test]
fn spaces_neither_size_a_line_nor_show_a_highlight_at_its_end() {
    let one = LineSpacing::Multiple(1.0);
    let plain = lay(&[("ab", 22, false)], one).lines[0].height;
    let pl = lay(&[("ab", 22, false), (" ", 144, true), ("cd", 22, false), ("  ", 144, true)], one);
    assert_eq!(pl.lines[0].height, plain);
    let b = boxes(&pl);
    assert_eq!(b.len(), 1);
    assert!((b[0].3 - plain).abs() < 0.1);

    for (space, tall) in [("\u{2002}", false), ("\u{2003}", false), ("\u{2005}", false), ("\u{2004}", true), ("\u{2009}", true), ("\u{A0}", true)] {
        let h = lay(&[("ab", 22, false), (space, 96, false)], one).lines[0].height;
        assert_eq!(h > plain + 1.0, tall, "U+{:04X}: {h}", space.chars().next().unwrap() as u32);
    }
}

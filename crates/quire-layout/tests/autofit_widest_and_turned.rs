//! The widest an autofit table and its lines get, and columns of turned text. Measured in Word.

use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

fn columns(mode: u8, width: TblWidth, cells: Vec<(CellProps, Paragraph)>) -> Vec<f32> {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = mode;
    let mut t = Table::new(1, cells.len(), 9360, Arc::default());
    t.props.width = width;
    t.props.cell_margins = Margins { left: Some(108), right: Some(108), ..Default::default() };
    let b = Some(Border { style: BorderStyle::Single, size: 4, color: Color::Auto, space: 0 });
    t.props.borders = Some(Borders { left: b, right: b, inside_v: b, ..Default::default() });
    for (cell, (props, p)) in t.rows[0].cells.iter_mut().zip(cells) {
        cell.props = props;
        cell.blocks = vec![Block::para(p)];
    }
    doc.body = vec![Block::Table(Arc::new(t))];
    Engine::new().layout(&doc).tables[0].edges.windows(2).map(|e| e[1] - e[0]).collect()
}

#[test]
fn lines_and_tables_stop_at_22_inches_with_the_margins_of_cells() {
    let (page, wider) = (TblWidth { w: 5000, kind: WidthType::Pct }, TblWidth { w: 12000, kind: WidthType::Dxa });
    for (mode, width, expected) in [(12, page, 59.16), (14, page, 59.16), (15, page, 57.96), (12, wider, 176.18), (14, wider, 176.18), (15, wider, 176.19)] {
        let text = |n: usize| {
            let run = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(16), ..Default::default() });
            let props = CellProps { extra: Some("<w:noWrap/>".into()), ..Default::default() };
            (props, Paragraph::new(&"wordy ".repeat(n / 6 + 1)[..n], run))
        };
        let w = columns(mode, width, vec![text(47), text(599)]);
        assert!((w[0] - expected).abs() < 0.12, "{mode}: {w:?}");
    }
}

#[test]
fn turned_text_takes_six_twips_more_than_its_lines() {
    for mode in [12, 15] {
        for (line, expected) in [(300, 26.1), (310, 26.6), (400, 31.1)] {
            let cell = || {
                let mut p = Paragraph::new("word", Arc::default());
                let props = ParaProps { space_before: Some(0), space_after: Some(0), line: Some(LineSpacing::Exact(line)), ..Default::default() };
                p.props = props;
                (CellProps { text_dir: TextDirection::BtLr, ..Default::default() }, p)
            };
            let w = columns(mode, TblWidth::default(), vec![cell(), cell()]);
            assert!(w.iter().all(|w| (w - expected).abs() < 0.03), "{mode} {line}: {w:?}");
        }
    }
}

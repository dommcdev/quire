use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn very_long_lines_stop_widening_a_column() {
    let mut engine = Engine::new();
    for mode in [11, 14, 15] {
        for (font, expected) in [("Arial", 374.75), ("Times New Roman", 385.75)] {
            for count in [200, 400] {
                let mut doc = Document::default();
                Arc::make_mut(&mut doc.settings).compat_mode = mode;
                let mut t = Table::new(1, 2, 9000, Arc::default());
                t.props.width = TblWidth { w: 9000, kind: WidthType::Dxa };
                t.props.cell_margins = Margins { left: Some(0), right: Some(0), ..Default::default() };
                let b = Some(Border { style: BorderStyle::Single, size: 8, color: Color::Auto, space: 0 });
                t.props.borders = Some(Borders { left: b, right: b, inside_v: b, ..Default::default() });
                let props = Arc::new(CharProps { fonts: Fonts::all(font), size: Some(24), ..Default::default() });
                for (cell, n) in t.rows[0].cells.iter_mut().zip([count, 30]) {
                    cell.props.width = TblWidth::default();
                    cell.blocks = vec![Block::para(Paragraph::new("a ".repeat(n).trim_end(), props.clone()))];
                }
                doc.body = vec![Block::Table(Arc::new(t))];
                let layout = engine.layout(&doc);
                let edges = &layout.tables[0].edges;
                // Measured between the centres of 1pt borders in Word.
                let width = edges[1] - edges[0];
                assert!((width - expected).abs() < 0.3, "{mode} {font} {count}: {width}");
            }
        }
    }
}

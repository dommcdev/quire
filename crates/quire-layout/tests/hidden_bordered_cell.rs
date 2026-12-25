use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn empty_bordered_paragraph_keeps_its_cell_mark() {
    // Word: Arial 20 pt, 280/240 line spacing and 6 pt after, with w:hideMark.
    for (edge, expected) in [(Border::NIL, 32.9), (Border::NONE, 0.0)] {
        let mut table = Table::new(1, 1, 4000, Arc::default());
        table.props.borders = Default::default();
        let cell = &mut table.rows[0].cells[0];
        cell.props.hide_mark = true;
        let mut p = Paragraph::new("", Arc::default());
        p.mark = Arc::new(CharProps {
            fonts: Fonts::all("Arial"),
            size: Some(40),
            ..Default::default()
        });
        p.props.borders = Some(Borders {
            top: Some(edge),
            ..Default::default()
        });
        p.props.line = Some(LineSpacing::Multiple(280.0 / 240.0));
        p.props.space_after = Some(120);
        cell.blocks = vec![Block::para(p)];
        let layout = Engine::new().layout(&Document {
            body: vec![Block::Table(Arc::new(table))],
            ..Default::default()
        });
        let height = layout.tables[0].bottom - layout.tables[0].top;
        assert!((height - expected).abs() < 0.5, "{edge:?}: {height}");
    }
}

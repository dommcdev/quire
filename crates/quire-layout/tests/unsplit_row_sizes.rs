//! Editor row dimensions are measured before pagination and repeated headers.
use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn one_measurement_per_logical_row_including_repeated_headers() {
    let mut t = Table::new(40, 2, 3000, Arc::default());
    t.props.borders = None;
    t.props.cell_margins = Margins {
        top: Some(60),
        bottom: Some(100),
        ..Default::default()
    };
    t.rows[0].props.header = true;
    for row in &mut t.rows {
        row.props.height = Some((800, HeightRule::AtLeast));
    }
    let mut doc = Document::default();
    doc.body = vec![Block::Table(Arc::new(t))];
    let layout = Engine::new().layout(&doc);
    assert!(layout.pages.len() > 1);
    let rows = &layout.table_rows[&Path::from_slice(&[0])];
    assert_eq!(rows.len(), 40);
    for row in rows {
        assert_eq!(row.inset, 8.0);
        assert_eq!(row.height, 48.0);
        assert!(row.natural > row.inset && row.natural < row.height);
    }
}

use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn exact_table(spacing: i32, height: i32) -> Table {
    let mut table = Table::new(1, 1, 4800, Arc::default());
    table.props.cell_spacing = Some(spacing);
    let stroke = Some(Border::single(8, Rgb(0)));
    table.props.borders = Some(Borders {
        top: stroke,
        bottom: stroke,
        between: stroke,
        ..Default::default()
    });
    table.props.cell_margins = Margins {
        top: Some(0),
        bottom: Some(0),
        ..Default::default()
    };
    table.rows[0].props.height = Some((height, HeightRule::Exact));
    table.rows[0].cells[0].blocks = ["Hgpy", "Bravo", "Charlie", "Delta"]
        .map(|s| Block::para(Paragraph::new(s, Arc::default())))
        .into();
    table
}

#[test]
fn separated_exact_row_counts_top_spacing_against_text_height() {
    // Word: 24 pt from the table top to the clip bottom. The first row
    // reserves two spacing gaps, a table stroke and a cell stroke above text.
    for (spacing, top, height) in [(20, 4.0, 20.0), (60, 8.0, 16.0), (120, 14.0, 10.0)] {
        let table = exact_table(spacing, 480);
        let doc = Document {
            body: vec![Block::Table(Arc::new(table))],
            ..Default::default()
        };
        let layout = Engine::new().layout(&doc);
        let [_, y, _, h] = layout.pages[0]
            .items
            .iter()
            .find_map(|it| match it {
                Item::Clip(Some(area)) => Some(*area),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            (y - units::twips_to_pt(doc.final_section.margin_top), h),
            (top, height)
        );
    }
}

#[test]
fn legacy_separated_row_keeps_its_insets_when_no_text_fits() {
    // Word: 6 pt spacing and 1 pt strokes give 14 pt at each end.
    // At 4 pt exact height the next paragraph starts 10 pt earlier in mode 15.
    for (mode, after) in [(11, 28.0), (14, 28.0), (15, 18.0)] {
        let table = exact_table(120, 80);
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        doc.body = vec![
            Block::Table(Arc::new(table)),
            Block::para(Paragraph::new("After", Arc::default())),
        ];
        let layout = Engine::new().layout(&doc);
        let top = layout.pages[0]
            .items
            .iter()
            .find_map(|it| match it {
                Item::Para(p) if p.layout.shaped.text == "After" => Some(p.line_top(0)),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            top - units::twips_to_pt(doc.final_section.margin_top),
            after
        );
    }
}

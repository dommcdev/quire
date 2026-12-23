//! Which of a table style's character formatting shows under the Normal style's (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// The formatting of a cell's text; its run has character style R.
fn cell(defaults: CharProps, normal: CharProps, table: CharProps, run: CharProps) -> CharProps {
    let mut n = Style::para("Normal", "Normal");
    n.is_default = true;
    n.chars = normal;
    let mut r = Style::para("R", "R");
    r.kind = StyleKind::Character;
    r.chars = run;
    let mut t = Style::para("T", "T");
    t.kind = StyleKind::Table;
    t.table_cond.push(TableCond { kind: Some(CondKind::WholeTable), chars: table, ..Default::default() });
    let mut doc = Document::default();
    doc.styles = Arc::new(StyleSheet::new(defaults, ParaProps::default(), vec![n, r, t]));
    let mut table = Table::new(1, 1, 6000, Arc::default());
    table.props.style = Some("T".into());
    table.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Test", Arc::new(CharProps { style: Some("R".into()), ..Default::default() })))];
    doc.body = vec![Block::Table(Arc::new(table))];
    let layout = Engine::new().layout(&doc);
    let s = layout.pages[0].items.iter().find_map(|i| match i {
        Item::Para(p) => Some(p.layout.shaped.styles[p.layout.shaped.clusters[0].style as usize].clone()),
        _ => None,
    });
    let s = s.unwrap();
    CharProps { size: Some((s.size * 2.0) as u16), bold: Some(s.bold), color: Some(Color::Rgb(s.color)), ..Default::default() }
}

fn bold(on: Option<bool>) -> CharProps {
    CharProps { bold: on, ..Default::default() }
}

fn size(half_points: u16) -> CharProps {
    CharProps { size: Some(half_points), ..Default::default() }
}

#[test]
fn bold_toggles_through_the_styles() {
    let (n, y, o) = (None, Some(true), Some(false));
    for (defaults, normal, table, run, expected) in [
        (n, y, o, n, true),
        (n, y, y, n, false),
        (n, o, y, n, true),
        (n, y, n, o, true),
        (n, y, y, y, true),
        (n, n, y, o, true),
        (y, o, y, n, false),
        (y, n, o, n, false),
        (y, n, n, y, true),
        (y, n, n, o, false),
        (y, o, o, y, true),
    ] {
        let got = cell(bold(defaults), bold(normal), bold(table), bold(run)).bold;
        assert_eq!(got, Some(expected), "{defaults:?} {normal:?} {table:?} {run:?}");
    }
}

#[test]
fn a_12pt_normal_yields_except_to_10pt() {
    for (defaults, normal, table, expected) in [
        (16, 24, None, 24),
        (16, 24, Some(18), 18),
        (22, 24, Some(20), 24),
        (20, 24, Some(18), 18),
        (16, 22, Some(18), 22),
    ] {
        let table = CharProps { size: table, ..Default::default() };
        assert_eq!(cell(size(defaults), size(normal), table.clone(), CharProps::default()).size, Some(expected), "{defaults} {normal} {table:?}");
    }
    // Any other formatting in the table style brings the document's default size.
    let table = |d| cell(size(d), size(24), bold(Some(true)), CharProps::default()).size;
    assert_eq!((table(16), table(20)), (Some(16), Some(24)));
}

#[test]
fn normals_color_wins() {
    let color = |c| CharProps { color: Some(Color::Rgb(Rgb(c))), ..Default::default() };
    let none = CharProps::default;
    assert_eq!(cell(none(), color(0xFF0000), color(0x0000FF), none()).color, color(0xFF0000).color);
    assert_eq!(cell(none(), none(), color(0x0000FF), none()).color, color(0x0000FF).color);
}

/// A cell without shading of its own shows the table style's, one with `auto` doesn't, and a
/// table's own shading never shows.
#[test]
fn auto_cell_shading_clears_the_styles() {
    let green = Rgb(0x00FF00);
    let mut t = Style::para("T", "T");
    t.kind = StyleKind::Table;
    t.table_cond.push(TableCond { kind: Some(CondKind::WholeTable), shading: Some(Some(green)), ..Default::default() });
    let mut doc = Document::default();
    doc.styles = Arc::new(StyleSheet::new(CharProps::default(), ParaProps::default(), vec![t]));
    let fills = |doc: &Document| Engine::new().layout(doc).pages[0].items.iter().filter(|i| matches!(i, Item::Rect { .. })).count();
    let mut table = Table::new(1, 2, 6000, Arc::default());
    table.props.shading = Some(green);
    doc.body = vec![Block::Table(Arc::new(table.clone()))];
    assert_eq!(fills(&doc), 0);
    table.props.style = Some("T".into());
    table.rows[0].cells[1].props.shading = Some(None);
    doc.body = vec![Block::Table(Arc::new(table))];
    assert_eq!(fills(&doc), 1);
}

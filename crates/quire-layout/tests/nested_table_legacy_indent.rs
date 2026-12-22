//! Legacy table outdenting (`compatibilityMode < 15` / no compat mode): top-level tables with
//! `w:tblInd` or a table style outdent by the first cell's left margin; nested tables never do,
//! and unstyled tables without `w:tblInd` do not outdent (all numbers measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn solid() -> Borders {
    let b = Some(Border { style: BorderStyle::Single, size: 4, space: 0, color: Color::Auto });
    Borders { top: b, left: b, bottom: b, right: b, between: b, inside_v: b, ..Default::default() }
}

fn doc_with_styles(compat: u8, with_normal: bool, normal_indent: Option<i32>, with_grid: bool) -> Document {
    let mut d = Document::default();
    let mut styles: Vec<Style> = d.styles.styles.iter().filter(|s| s.kind != StyleKind::Table).cloned().collect();
    if with_normal {
        let mut normal = Style::para("TableNormal", "Normal Table");
        normal.kind = StyleKind::Table;
        normal.is_default = true;
        normal.table = Some(TableProps {
            indent: normal_indent,
            cell_margins: Margins { top: Some(0), left: Some(108), bottom: Some(0), right: Some(108) },
            ..Default::default()
        });
        styles.push(normal);
    }
    if with_grid {
        let mut grid = Style::para("TableGrid", "Table Grid");
        grid.kind = StyleKind::Table;
        grid.based_on = Some("TableNormal".into());
        grid.table = Some(TableProps { borders: Some(solid()), ..Default::default() });
        styles.push(grid);
    }
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Calibri");
    st.default_chars.size = Some(22);
    d.styles = Arc::new(StyleSheet::new(st.default_chars.clone(), st.default_para.clone(), styles));
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    d.styles_changed();
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    d
}

fn para_xs(layout: &DocLayout) -> Vec<(String, f32)> {
    layout.pages[0]
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Para(pp) => Some((pp.layout.shaped.text.to_string(), pp.x)),
            _ => None,
        })
        .collect()
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.15, "{a} vs {b}");
}

#[test]
fn legacy_nested_tables_do_not_outdent() {
    let mut d = doc_with_styles(14, true, Some(0), true);
    let mut t3 = Table::new(1, 1, 1500, Arc::default());
    t3.props.borders = Some(solid());
    t3.props.cell_margins = Margins::default();
    t3.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Lvl3", Arc::default()))];

    let mut t2 = Table::new(1, 1, 3000, Arc::default());
    t2.props.style = Some("TableGrid".into());
    t2.props.borders = None;
    t2.props.cell_margins = Margins::default();
    t2.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Lvl2", Arc::default())), Block::Table(Arc::new(t3))];

    let mut t1 = Table::new(1, 1, 5000, Arc::default());
    t1.props.style = Some("TableGrid".into());
    t1.props.borders = None;
    t1.props.cell_margins = Margins::default();
    t1.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Lvl1", Arc::default())), Block::Table(Arc::new(t2))];

    d.body = vec![Block::Table(Arc::new(t1))];
    let xs = para_xs(&Engine::new().layout(&d));
    // Word (compat 14): Lvl1 text at 72.02, Lvl2 at 77.66, Lvl3 at 83.30.
    near(xs.iter().find(|(t, _)| t == "Lvl1").unwrap().1, 72.0);
    near(xs.iter().find(|(t, _)| t == "Lvl2").unwrap().1, 77.65);
    near(xs.iter().find(|(t, _)| t == "Lvl3").unwrap().1, 83.30);

    // Explicit tblInd=200 (10pt) on a nested table also aligns the border, not text (Word: 87.62).
    let mut inner = Table::new(1, 1, 2000, Arc::default());
    inner.props.style = Some("TableGrid".into());
    inner.props.borders = None;
    inner.props.cell_margins = Margins::default();
    inner.props.indent = Some(200);
    inner.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("InnerInd", Arc::default()))];
    let mut outer = Table::new(1, 1, 4000, Arc::default());
    outer.props.style = Some("TableGrid".into());
    outer.props.borders = None;
    outer.props.cell_margins = Margins::default();
    outer.rows[0].cells[0].blocks = vec![Block::Table(Arc::new(inner))];
    d.body = vec![Block::Table(Arc::new(outer))];
    let xs = para_xs(&Engine::new().layout(&d));
    near(xs.iter().find(|(t, _)| t == "InnerInd").unwrap().1, 87.65);

    // Right-aligned nested table aligns its border to the outer cell's text edge (Word: 166.58).
    let mut inner_rt = Table::new(1, 1, 2000, Arc::default());
    inner_rt.props.style = Some("TableGrid".into());
    inner_rt.props.borders = None;
    inner_rt.props.cell_margins = Margins::default();
    inner_rt.props.align = Some(Align::Right);
    inner_rt.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("RightInner", Arc::default()))];
    let mut outer_rt = Table::new(1, 1, 4000, Arc::default());
    outer_rt.props.style = Some("TableGrid".into());
    outer_rt.props.borders = None;
    outer_rt.props.cell_margins = Margins::default();
    outer_rt.rows[0].cells[0].blocks = vec![Block::Table(Arc::new(inner_rt))];
    d.body = vec![Block::Table(Arc::new(outer_rt))];
    let xs = para_xs(&Engine::new().layout(&d));
    near(xs.iter().find(|(t, _)| t == "RightInner").unwrap().1, 166.6);
}

#[test]
fn legacy_top_level_outdents_with_style_or_tblind_not_without() {
    // 1. Table style basedOn TableNormal inherits tblInd=0 and outdents (Word: 72.02).
    let mut d = doc_with_styles(14, true, Some(0), true);
    let mut t = Table::new(1, 1, 4000, Arc::default());
    t.props.style = Some("TableGrid".into());
    t.props.borders = None;
    t.props.cell_margins = Margins::default();
    t.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("A", Arc::default()))];
    d.body = vec![Block::Table(Arc::new(t))];
    near(para_xs(&Engine::new().layout(&d))[0].1, 72.0);

    // 2. Default TableNormal without explicit tblInd still outdents (Word: 72.02).
    let mut d2 = doc_with_styles(14, true, None, false);
    let mut t2 = Table::new(1, 1, 4000, Arc::default());
    t2.props.borders = Some(solid());
    t2.props.cell_margins = Margins::default();
    t2.rows[0].cells[0].props.margins.left = Some(200);
    t2.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("A", Arc::default()))];
    d2.body = vec![Block::Table(Arc::new(t2))];
    near(para_xs(&Engine::new().layout(&d2))[0].1, 72.0);

    // 3. No table style in styles.xml and no tblInd: does NOT outdent (Word: 81.98).
    let mut d3 = doc_with_styles(14, false, None, false);
    let mut t3 = Table::new(1, 1, 4000, Arc::default());
    t3.props.borders = Some(solid());
    t3.props.cell_margins = Margins::default();
    t3.rows[0].cells[0].props.margins.left = Some(200);
    t3.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("A", Arc::default()))];
    d3.body = vec![Block::Table(Arc::new(t3))];
    near(para_xs(&Engine::new().layout(&d3))[0].1, 82.0);

    // 4. No table style in styles.xml, but explicit tblInd=0: DOES outdent (Word: 72.02).
    let mut t4 = Table::new(1, 1, 4000, Arc::default());
    t4.props.borders = Some(solid());
    t4.props.cell_margins = Margins::default();
    t4.props.indent = Some(0);
    t4.rows[0].cells[0].props.margins.left = Some(200);
    t4.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("A", Arc::default()))];
    d3.body = vec![Block::Table(Arc::new(t4))];
    near(para_xs(&Engine::new().layout(&d3))[0].1, 72.0);
}

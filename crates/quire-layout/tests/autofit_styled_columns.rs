//! Word sizes autofit columns by their text as it is drawn: with the table style's formatting, its
//! indents and its list label, and without adding the borders. A table too wide for the page takes
//! the excess from the columns' slack over their longest words (all numbers measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn doc(compat: u8) -> Document {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Liberation Serif");
    st.default_chars.size = Some(22);
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    st.default_para.space_after = Some(0);
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    d.styles_changed();
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_left, s.margin_right) = (1440, 1440);
    d
}

/// A one-row table without borders; `props` go to the first cell's paragraph.
fn table(texts: &[&str], grid: &[i32], props: ParaProps) -> Table {
    let mut t = Table::new(1, grid.len(), grid.iter().sum(), Arc::default());
    t.props.borders = None;
    t.props.indent = Some(0);
    t.props.width = TblWidth { w: 0, kind: WidthType::Auto };
    t.props.cell_margins = Margins { left: Some(108), right: Some(108), ..Default::default() };
    t.grid = grid.to_vec();
    t.rows[0].cells = texts
        .iter()
        .zip(grid)
        .map(|(s, &w)| {
            let mut c = Cell::empty(w, Arc::default());
            c.blocks = vec![Block::para(Paragraph::new(s, Arc::default()))];
            c
        })
        .collect();
    let mut p = Paragraph::new(texts[0], Arc::default());
    p.props = props;
    t.rows[0].cells[0].blocks = vec![Block::para(p)];
    t
}

/// Where the text of the cells after the first starts on the page.
fn text_xs(d: &mut Document, t: Table) -> Vec<f32> {
    d.body = vec![Block::Table(Arc::new(t)), Block::para(Paragraph::new("", Arc::default()))];
    let l = Engine::new().layout(d);
    let xs = l.pages[0].items.iter().filter_map(|i| match i {
        Item::Para(p) if p.path.len() > 1 => Some(p.x),
        _ => None,
    });
    xs.skip(1).collect()
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.3, "{a} vs {b}");
}

#[test]
fn table_style_size_counts() {
    let mut d = doc(15);
    let mut styles = d.styles.styles.clone();
    let mut s = styles[0].clone();
    (s.id, s.name, s.kind, s.is_default) = ("T".into(), "T".into(), StyleKind::Table, false);
    s.table_cond = vec![TableCond { kind: Some(CondKind::WholeTable), chars: CharProps { size: Some(36), ..Default::default() }, ..Default::default() }];
    styles.push(s);
    d.styles = Arc::new(StyleSheet::new(d.styles.default_chars.clone(), d.styles.default_para.clone(), styles));
    let mut t = table(&["Alphabetically", "Extraordinary", "ff"], &[720; 3], ParaProps::default());
    t.props.style = Some("T".into());
    let xs = text_xs(&mut d, t);
    near(xs[0], 194.2);
    near(xs[1], 305.1);
}

#[test]
fn indents_count() {
    let ind = |left, first, right| ParaProps { indent_left: Some(left), indent_first: Some(first), indent_right: Some(right), ..Default::default() };
    for (compat, text, props, x) in [
        (15, "Alphabetically", ind(0, 0, 0), 153.0),
        (15, "Alphabetically", ind(300, 0, 0), 168.0),
        (15, "Alphabetically", ind(0, 0, 300), 168.0),
        (15, "Alphabetically", ind(0, 300, 0), 168.0),
        (15, "to Alphabetically", ind(0, 300, 0), 153.0),
        (15, "to Alphabetically", ind(400, -200, 0), 173.1),
        (14, "Alphabetically", ind(0, 300, 0), 147.6),
        (14, "to Alphabetically", ind(400, -200, 0), 157.6),
        // An empty paragraph's indents add nothing.
        (15, "", ind(300, 0, 0), 102.4),
    ] {
        near(text_xs(&mut doc(compat), table(&[text, "ZZ"], &[500, 500], props))[0], x);
    }
}

#[test]
fn list_labels_count() {
    for (compat, left, first, x) in [(15, 720, -360, 189.0), (15, 1000, 0, 225.1), (14, 720, -360, 201.7), (14, 1440, -360, 273.6)] {
        let mut d = doc(compat);
        let level = numbering::Level::new(0, numbering::NumFormat::Decimal, "%1.", left, -first);
        let id = Arc::make_mut(&mut d.numbering).add_levels(vec![level]);
        let props = ParaProps { numbering: Some(Some(NumRef { num_id: id, level: 0 })), ..Default::default() };
        near(text_xs(&mut d, table(&["Alphabetically", "ZZ"], &[500, 500], props))[0], x);
    }
}

#[test]
fn too_wide_table_shrinks_by_slack() {
    let xs = text_xs(&mut doc(15), table(&["Alphabetically", "ZB", "ZC", "ZD"], &[1520, 6000, 3000, 6000], ParaProps::default()));
    for (x, word) in xs.into_iter().zip([153.3, 307.4, 391.0]) {
        near(x, word);
    }
}

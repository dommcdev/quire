//! Rows a table style repeats on every page, borders of the style it's based on, and page numbers in
//! a footer's text box (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// A table of 60 rows in a style based on one with borders, whose first-row part repeats its row.
fn table(change: impl Fn(&mut Style, &mut Table)) -> DocLayout {
    let mut doc = Document::default();
    let mut base = Style { kind: StyleKind::Table, table: Some(TableProps::default()), ..Style::para("Base", "Base") };
    base.table.as_mut().unwrap().borders = Some(Borders { left: Some(Border::single(8, Rgb(1))), right: Some(Border::single(8, Rgb(1))), ..Default::default() });
    let mut own = Style { kind: StyleKind::Table, based_on: Some("Base".into()), table: Some(TableProps::default()), ..Style::para("Own", "Own") };
    own.table_cond.push(TableCond { kind: Some(CondKind::FirstRow), header: Some(true), ..Default::default() });
    let mut t = Table::new(60, 1, 4000, Arc::default());
    t.props.style = Some("Own".into());
    t.props.borders = None;
    for (i, r) in t.rows.iter_mut().enumerate() {
        r.cells[0].blocks = vec![Block::para(Paragraph::new(&format!("row {i}"), Arc::default()))];
    }
    change(&mut own, &mut t);
    let styles = Arc::make_mut(&mut doc.styles);
    styles.upsert(base);
    styles.upsert(own);
    doc.body = vec![Block::Table(Arc::new(t)), Block::para(Paragraph::default())];
    Engine::new().layout(&doc)
}

fn second_page_starts_with(l: &DocLayout) -> String {
    l.pages[1].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.shaped.text.to_string()) } else { None }).unwrap()
}

#[test]
fn a_table_style_repeats_its_first_row() {
    assert_eq!(second_page_starts_with(&table(|_, _| {})), "row 0");
    // Unless the row says it isn't.
    let off = table(|_, t| t.rows[0].props.extra = Some("<w:tblHeader w:val=\"0\"/>".into()));
    assert_ne!(second_page_starts_with(&off), "row 0");
    let unsaid = table(|s, _| s.table_cond[0].header = None);
    assert_ne!(second_page_starts_with(&unsaid), "row 0");
}

#[test]
fn borders_come_from_the_nearest_style_with_any() {
    let lines = |l: &DocLayout| l.pages[0].items.iter().filter(|i| matches!(i, Item::Line { .. })).count();
    assert!(lines(&table(|_, _| {})) > 0);
    // Not side by side: a style with one of its own has just that.
    let top = table(|s, _| {
        s.table.as_mut().unwrap().borders = Some(Borders { top: Some(Border::single(8, Rgb(1))), ..Default::default() });
    });
    let upright = top.pages[0].items.iter().filter(|i| matches!(i, Item::Line { w, h, .. } if h > w)).count();
    assert!(lines(&top) > 0 && upright == 0);
}

#[test]
fn a_footers_text_box_shows_the_pages_number() {
    let mut inner = Paragraph::default();
    inner.insert_object(0, Inline::Field(Field { kind: FieldKind::Page, instr: "PAGE".into(), result: "7".into(), form: None }), &Arc::default());
    let part = ShapePart { rect: [0.0, 0.0, 1.0, 1.0], rot: 0.0, flip_h: false, flip_v: false, geom: Geom::Preset("rect".into(), Vec::new()), fill: None, line: None, line_w: 0.0, image: None, text: vec![Block::para(inner)], insets: [0.0; 4], v_align: VAlign::Top, fit_text: false, no_wrap: false, text_rot: 0.0, warp: None, effects: ShapeEffects::default() };
    let drawing = Drawing { cx: 914400, cy: 457200, anchor: None, parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter { kind: HfKind::Footer, blocks: vec![Block::para(p)] });
    Arc::make_mut(&mut doc.final_section).footers.default = Some(0);
    let mut second = Paragraph::new("two", Arc::default());
    second.props.page_break_before = Some(true);
    doc.body = vec![Block::para(Paragraph::new("one", Arc::default())), Block::para(second)];
    let l = Engine::new().layout(&doc);
    let boxes = l.pages.iter().flat_map(|p| &p.hf_items).filter_map(|i| if let Item::Shape { text, .. } = i { Some(text) } else { None }).flatten();
    let shown: Vec<&str> = boxes
        .flat_map(|t| &t.items)
        .filter_map(|i| if let Item::Para(p) = i { Some(&p.layout.shaped.objects[0]) } else { None })
        .map(|o| if let shape::ObjBox::Text { text, .. } = o { &**text } else { "" })
        .collect();
    assert_eq!(shown, ["1", "2"]);
}

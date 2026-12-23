//! Space before and after in lines of the document grid (`w:beforeLines`, `w:afterLines`), lines
//! in tables that snap to the grid (`w:adjustLineHeightInTable`), and what lines up beside each
//! other in a line (`w:textAlignment`). Measured in Word.
use quire_layout::{Engine, Item, ParaPlace};
use quire_model::*;
use std::sync::Arc;

const GRID: &str = r#"<w:docGrid w:type="lines" w:linePitch="400"/>"#;

fn doc(body: Vec<Block>, grid: bool) -> Document {
    let mut d = Document { body, ..Default::default() };
    if grid {
        Arc::make_mut(&mut d.final_section).extra = Some(GRID.into());
    }
    d
}

fn paras(d: &Document) -> Vec<ParaPlace> {
    let l = Engine::new().layout(d);
    l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.clone()) } else { None }).collect()
}

/// How much farther down the second of two paragraphs is with the properties `f` sets.
fn moved(grid: bool, f: impl Fn(&mut ParaProps)) -> f32 {
    let at = |set: bool| {
        let mut p = Paragraph::new("two", Arc::default());
        if set {
            f(&mut p.props);
        }
        let paras = paras(&doc(vec![Block::para(Paragraph::new("one", Arc::default())), Block::para(p)], grid));
        paras[1].line_top(0)
    };
    at(true) - at(false)
}

#[track_caller]
fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.1, "{a} {b}");
}

#[test]
fn space_in_lines_goes_by_the_grid() {
    let lines = |n: i32| move |p: &mut ParaProps| (p.before_lines, p.space_before) = (Some(n), Some(100));
    near(moved(true, lines(50)), 10.0);
    // Without a grid a line is 12pt, and no lines leave the space before.
    near(moved(false, lines(50)), 6.0);
    near(moved(true, lines(0)), 5.0);
}

#[test]
fn lines_in_tables_snap_only_when_asked() {
    let height = |ask: bool| {
        let mut table = Table::new(1, 1, 4000, Arc::default());
        let mut p = Paragraph::new("one", Arc::default());
        p.props.line = Some(LineSpacing::Multiple(1.0));
        table.rows[0].cells[0].blocks = vec![Block::para(p)];
        let mut d = doc(vec![Block::Table(Arc::new(table)), Block::para(Paragraph::default())], true);
        Arc::make_mut(&mut d.settings).grid_in_tables = ask;
        paras(&d)[0].layout.lines[0].height
    };
    assert!(height(false) < 19.0);
    near(height(true), 20.0);
}

/// The rise of small and large letters, and what the line reaches above and below its baseline.
fn aligned(align: TextAlignment, line: Option<LineSpacing>) -> ([f32; 2], [f32; 2], Vec<[f32; 2]>) {
    let size = |half: u32| Arc::new(CharProps { size: Some(half as _), ..Default::default() });
    let mut p = Paragraph::new("small ", size(20));
    p.insert_str(6, "large", &size(48));
    p.props.text_alignment = Some(align);
    p.props.line = line;
    let place = paras(&doc(vec![Block::para(p)], false)).remove(0);
    let l = &place.layout;
    let own = |k: usize| [l.shaped.clusters[k].ascent, l.shaped.clusters[k].descent];
    ([l.frags[0].rise, l.frags.last().unwrap().rise], [l.lines[0].ascent, l.lines[0].descent], vec![own(0), own(7)])
}

#[test]
fn letters_line_up_by_their_tops_middles_or_bottoms() {
    let (rise, _, _) = aligned(TextAlignment::Baseline, None);
    assert_eq!(rise, [0.0; 2]);
    for (align, base) in [
        (TextAlignment::Top, (|[a, _]| -a) as fn([f32; 2]) -> f32),
        (TextAlignment::Center, |[a, d]| (d - a) / 2.0),
        // The bottom counts half of what's below the baseline.
        (TextAlignment::Bottom, |[_, d]| d / 2.0),
    ] {
        let (rise, line, own) = aligned(align, None);
        near(rise[1], 0.0);
        near(rise[0], base(own[0]) - base(own[1]));
        near(line[0], own[1][0]);
        near(line[1], own[1][1]);
        // In lines of an exact height each stands off the baseline by itself.
        let (rise, _, own) = aligned(align, Some(LineSpacing::Exact(800)));
        near(rise[0], base(own[0]));
        near(rise[1], base(own[1]));
    }
}

//! The text of a merged cell goes on on the next page where its rows do, its last row grows for it,
//! and what sticks out of a cell is cut off. Measured in Word.
use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

fn line(text: &str, height: i32) -> Block {
    let mut p = Paragraph::new(text, Arc::new(CharProps { size: Some(20), ..Default::default() }));
    p.props.space_before = Some(0);
    p.props.space_after = Some(0);
    p.props.line = Some(LineSpacing::Exact(height));
    Block::para(p)
}

/// Three rows of 100 pt whose first cells, with `n` lines of 12 pt, are merged, 150 pt above the
/// bottom of a page with 648 pt of room.
fn layout(rule: HeightRule, n: usize) -> DocLayout {
    let mut t = Table::new(3, 2, 4000, Arc::default());
    t.props.borders = None;
    t.props.cell_margins = Margins { left: Some(0), right: Some(0), top: Some(0), bottom: Some(0) };
    for (ri, r) in t.rows.iter_mut().enumerate() {
        r.props.height = Some((2000, rule));
        r.cells[0].props.v_merge = if ri == 0 { VMerge::Restart } else { VMerge::Continue };
        r.cells[1].blocks = vec![line("x", 240)];
    }
    t.rows[0].cells[0].blocks = (1..=n).map(|i| line(&format!("L{i}"), 240)).collect();
    let d = Document { body: vec![line("", 498 * 20), Block::Table(Arc::new(t)), line("END", 240)], ..Default::default() };
    Engine::new().layout(&d)
}

/// The tops of the page's lines whose text begins with `start`.
fn tops(page: &Page, start: &str) -> Vec<(String, f32)> {
    page.items.iter().filter_map(|i| match i {
        Item::Para(p) if p.layout.shaped.text.starts_with(start) && !p.lines.is_empty() => Some((p.layout.shaped.text.to_string(), p.line_top(p.lines.start as usize))),
        _ => None,
    }).collect()
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.3, "{a} vs {b}");
}

#[test]
fn lines_that_dont_fit_go_on() {
    let l = layout(HeightRule::AtLeast, 20);
    let (one, two) = (tops(&l.pages[0], "L"), tops(&l.pages[1], "L"));
    assert_eq!((one.len(), two.len()), (8, 12));
    assert_eq!(two[0].0, "L9");
    close(two[0].1, 72.0);
    close(two[11].1, 72.0 + 11.0 * 12.0);
    close(tops(&l.pages[1], "END")[0].1, 272.0);
}

#[test]
fn the_last_row_grows_for_them() {
    let l = layout(HeightRule::AtLeast, 30);
    close(tops(&l.pages[1], "END")[0].1, 72.0 + 22.0 * 12.0);
}

#[test]
fn exact_heights_cut_them_off() {
    let l = layout(HeightRule::Exact, 30);
    close(tops(&l.pages[1], "END")[0].1, 272.0);
    let cut = l.pages[1].items.iter().find_map(|i| if let Item::Clip(Some([_, y, _, h])) = i { Some(y + h) } else { None });
    close(cut.expect("a clip"), 272.0);
}

#[test]
fn what_sticks_out_of_a_cell_is_cut_off() {
    let clip = |indent: i32| {
        let mut t = Table::new(1, 1, 4000, Arc::default());
        t.props.borders = None;
        t.props.cell_margins = Margins { left: Some(0), right: Some(0), top: Some(0), bottom: Some(0) };
        let Block::Para(mut p) = line("out", 480) else { unreachable!() };
        Arc::make_mut(&mut p).props.indent_left = Some(indent);
        t.rows[0].cells[0].blocks = vec![Block::Para(p)];
        let d = Document { body: vec![Block::Table(Arc::new(t)), line("", 240)], ..Default::default() };
        let l = Engine::new().layout(&d);
        l.pages[0].items.iter().find_map(|i| if let Item::Clip(Some(area)) = i { Some(*area) } else { None })
    };
    assert_eq!(clip(0), None);
    let [x, y, w, h] = clip(-600).expect("a clip");
    close(x, 72.0);
    close(y, 72.0);
    close(w, 200.0);
    close(h, 24.0);
}

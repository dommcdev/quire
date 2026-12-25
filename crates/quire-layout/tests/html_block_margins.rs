//! Paragraphs have the margins of the HTML blocks (`w:div`) they're in: those at the sides add to
//! their indents, and of those above and below the largest counts, the paragraphs' own space
//! included. Measured in Word, in modes 11, 14 and 15.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn div(id: i64, parent: Option<i64>, margins: [i32; 4]) -> Div {
    Div { id, parent, margins, ..Default::default() }
}

/// A paragraph of a 12pt line in a block, with space before and after (twips).
fn para(div: i64, before: i32, after: i32) -> Paragraph {
    let mut p = Paragraph::new("r", Arc::default());
    p.props.line = Some(LineSpacing::Exact(240));
    (p.props.space_before, p.props.space_after) = (Some(before), Some(after));
    p.props.extra = (div != 0).then(|| format!("<w:divId w:val=\"{div}\"/>").into());
    p
}

fn auto(mut p: Paragraph) -> Paragraph {
    (p.props.before_auto, p.props.after_auto) = (Some(true), Some(true));
    p
}

/// Each paragraph's left edge, and the space above it (points).
fn places(paras: Vec<Paragraph>, auto_off: bool) -> Vec<(f32, f32)> {
    let mut d = Document { body: paras.into_iter().map(Block::para).collect(), ..Default::default() };
    let st = Arc::make_mut(&mut d.settings);
    st.do_not_use_html_auto_spacing = auto_off;
    st.divs = [
        div(1, None, [720, 720, 200, 200]),
        div(2, None, [720, 360, 200, 300]),
        div(3, Some(2), [360, 360, 100, 400]),
        div(4, None, [-300, -300, 0, 0]),
        div(5, None, [0, 0, 400, 400]),
    ]
    .into();
    let l = Engine::new().layout(&d);
    let mut bottom = 72.0;
    l.pages[0]
        .items
        .iter()
        .filter_map(|it| if let Item::Para(p) = it { Some(p) } else { None })
        .map(|p| {
            let line = &p.layout.lines[0];
            let top = p.oy + line.top + line.gap;
            let gap = (top - bottom).round();
            bottom = top + 12.0;
            (line.left, gap)
        })
        .collect()
}

#[test]
fn margins_at_the_sides_add_up_and_the_largest_above_and_below_counts() {
    let gaps = |p: Vec<Paragraph>| places(p, false);
    let plain = |d| para(d, 0, 0);
    assert_eq!(gaps(vec![plain(0), plain(1), plain(1), plain(0)]), [(0.0, 0.0), (36.0, 10.0), (36.0, 0.0), (0.0, 10.0)]);
    assert_eq!(gaps(vec![para(0, 0, 100), para(1, 60, 60), para(0, 100, 0)]), [(0.0, 0.0), (36.0, 10.0), (0.0, 10.0)]);
    assert_eq!(gaps(vec![para(0, 0, 400), para(1, 400, 400), para(0, 400, 0)]), [(0.0, 0.0), (36.0, 20.0), (0.0, 20.0)]);
    // One in another, entered one by one and at once.
    assert_eq!(
        gaps(vec![plain(0), plain(2), plain(3), plain(2), plain(0), plain(3), plain(0)]),
        [(0.0, 0.0), (36.0, 10.0), (54.0, 5.0), (36.0, 20.0), (0.0, 15.0), (54.0, 10.0), (0.0, 20.0)]
    );
    assert_eq!(gaps(vec![plain(4), plain(9)]), [(-15.0, 0.0), (0.0, 0.0)]);
}

#[test]
fn automatic_spacing_beside_margins() {
    // At the start of the document only the margin is left.
    assert_eq!(places(vec![auto(para(1, 100, 100)), para(0, 0, 0)], false), [(36.0, 10.0), (0.0, 14.0)]);
    let paras = || vec![para(0, 0, 0), auto(para(1, 100, 100)), para(0, 0, 0), auto(para(5, 100, 100)), para(0, 0, 0)];
    assert_eq!(places(paras(), false).iter().map(|p| p.1).collect::<Vec<_>>(), [0.0, 14.0, 14.0, 20.0, 20.0]);
    // Where the document turns it off, such paragraphs have the lengths given and no margins.
    assert_eq!(places(paras(), true).iter().map(|p| p.1).collect::<Vec<_>>(), [0.0, 5.0, 5.0, 5.0, 5.0]);
}

#[test]
fn a_block_goes_on_from_cell_to_cell() {
    let mut t = Table::new(1, 2, 5000, Arc::default());
    for c in &mut t.rows[0].cells {
        c.blocks = vec![Block::para(para(1, 0, 0))];
    }
    let mut d = Document { body: vec![Block::Table(Arc::new(t))], ..Default::default() };
    Arc::make_mut(&mut d.settings).divs = [div(1, None, [720, 720, 200, 200])].into();
    let l = Engine::new().layout(&d);
    let tops: Vec<f32> = l.pages[0].items.iter().filter_map(|it| if let Item::Para(p) = it { Some(p.oy + p.layout.lines[0].top) } else { None }).collect();
    assert_eq!((tops[0] - tops[1]).round(), 10.0);
}

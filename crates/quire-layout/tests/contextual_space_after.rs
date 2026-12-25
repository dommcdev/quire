//! The space after that contextual spacing leaves out still takes from the next paragraph's space
//! before; and what lines and table rows keep clear of around tight objects. Measured in Word.
use quire_layout::{DocLayout, Engine, Item};
use quire_model::*;
use std::sync::Arc;

const RECT: [(i32, i32); 5] = [(0, 0), (0, 21600), (21600, 21600), (21600, 0), (0, 0)];

fn layout(mode: u8, body: Vec<Block>) -> DocLayout {
    let mut d = Document { body, ..Default::default() };
    Arc::make_mut(&mut d.settings).compat_mode = mode;
    Engine::new().layout(&d)
}

/// How far below the first the paragraphs with an `r` are.
fn tops(l: &DocLayout) -> Vec<f32> {
    let para = |it: &Item| if let Item::Para(p) = it { p.layout.shaped.text.contains('r').then(|| p.oy + p.layout.lines[0].top + p.layout.lines[0].gap) } else { None };
    let tops: Vec<f32> = l.pages[0].items.iter().filter_map(para).collect();
    tops.iter().map(|t| (t - tops[0]).round()).collect()
}

/// A paragraph of a 12pt line with space before and after (points).
fn para(text: &str, before: i32, after: i32, contextual: bool) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.line = Some(LineSpacing::Exact(240));
    (p.props.space_before, p.props.space_after) = (Some(before * 20), Some(after * 20));
    p.props.contextual_spacing = Some(contextual);
    p
}

/// A 100pt high object with a tight or square wrap `y` points below its paragraph.
fn object(p: &mut Paragraph, wrap: Wrap, y: i64, width: i64) {
    let anchor = Anchor { wrap, y: y * 12_700, dist: [0; 4], layout_in_cell: false, wrap_polygon: (wrap == Wrap::Tight).then(|| RECT.to_vec()), ..Default::default() };
    let image = Image { media: "x.png".into(), cx: width * 12_700, cy: 1_270_000, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None };
    p.insert_object(0, Inline::Image(image), &Arc::default());
}

#[test]
fn space_left_out_takes_from_the_space_before() {
    for mode in [11, 15] {
        for ((first, second), before, after, gap) in [((true, false), 6, 6, 0.0), ((true, false), 12, 6, 6.0), ((true, false), 6, 12, 0.0), ((false, true), 12, 6, 6.0), ((false, false), 6, 12, 12.0), ((true, true), 12, 6, 0.0)] {
            let l = layout(mode, vec![Block::para(para("r1", 0, after, first)), Block::para(para("r2", before, 0, second))]);
            assert_eq!(tops(&l), [0.0, 12.0 + gap], "{mode} {first} {second} {before} {after}");
        }
    }
}

#[test]
fn space_after_may_run_into_a_tight_object() {
    for (wrap, second) in [(Wrap::Tight, 18.0), (Wrap::Square, 132.0)] {
        // The object is 2pt below the second line, which has 6pt of space after.
        let mut first = para("r1", 0, 6, false);
        object(&mut first, wrap, 32, 468);
        let l = layout(11, vec![Block::para(first), Block::para(para("r2", 0, 6, false))]);
        assert_eq!(tops(&l)[1], second, "{wrap:?}");
    }
}

#[test]
fn rows_go_below_tight_objects_of_their_own() {
    // Three rows of 20pt, the second with the object `y` points down.
    let at = |y, width, fits: bool| {
        let mut t = Table::new(3, 1, width, Arc::default());
        t.props.fixed_layout = !fits;
        t.props.width = if fits { TblWidth::default() } else { TblWidth { w: width, kind: WidthType::Dxa } };
        for (i, row) in t.rows.iter_mut().enumerate() {
            row.props.height = Some((400, HeightRule::Exact));
            row.cells[0].props.width = TblWidth { w: width, kind: WidthType::Dxa };
            let mut p = para(&format!("r{i}"), 0, 0, false);
            if i == 1 {
                object(&mut p, Wrap::Tight, y, 90);
            }
            row.cells[0].blocks = vec![Block::para(p)];
        }
        tops(&layout(11, vec![Block::Table(Arc::new(t))]))
    };
    // Only one that starts above its row pushes that on.
    assert_eq!(at(3, 9000, false), [0.0, 20.0, 123.0]);
    assert_eq!(at(-3, 9000, false), [0.0, 117.0, 137.0]);
    // It's the other way round in a table that ends right of its column.
    assert_eq!(at(3, 9600, false), [0.0, 123.0, 143.0]);
    // But not where its width fits the column: only the margin of its cells ends right of that.
    assert_eq!(at(3, 9600, true), [0.0, 20.0, 123.0]);
}

#[test]
fn text_and_tables_go_on_the_sides_that_are_open() {
    // How far right the text after a 100pt wide object at `x` is, beside it.
    let at = |mode, wrap, side, x: i64, table: bool| {
        let mut p = para("r0", 0, 0, false);
        object(&mut p, wrap, 0, 100);
        let Inline::Image(i) = &mut p.objects[0] else { unreachable!() };
        let a = i.anchor.as_mut().unwrap();
        (a.x, a.wrap_side) = (x * 12_700, side);
        let after = if table {
            let mut t = Table::new(1, 1, 2000, Arc::default());
            t.props.fixed_layout = true;
            t.rows[0].cells[0].props.width = TblWidth { w: 2000, kind: WidthType::Dxa };
            t.rows[0].cells[0].blocks = vec![Block::para(para("r1", 0, 0, false))];
            Block::Table(Arc::new(t))
        } else {
            Block::para(para("r1", 0, 0, false))
        };
        let l = layout(mode, vec![Block::para(p), after]);
        let item = l.pages[0].items.iter().filter_map(|it| if let Item::Para(p) = it { Some(p) } else { None }).last().unwrap();
        (item.x + item.layout.lines[0].left - 72.0 > (x + 99) as f32, item.oy + item.layout.lines[0].top + item.layout.lines[0].gap > 150.0)
    };
    let (beside, right, below) = ((false, false), (true, false), (false, true));
    // No room on the left: before Word 2013 it's on the right of square ones.
    assert_eq!(at(11, Wrap::Square, WrapSide::Left, 0, false), right);
    assert_eq!(at(11, Wrap::Tight, WrapSide::Left, 0, false), below);
    assert_eq!(at(15, Wrap::Square, WrapSide::Left, 0, false), below);
    // Tables have a side too.
    for mode in [11, 15] {
        assert_eq!(at(mode, Wrap::Square, WrapSide::Left, 200, true), beside);
        assert_eq!(at(mode, Wrap::Square, WrapSide::Right, 200, true), right);
        assert_eq!(at(mode, Wrap::Square, WrapSide::Left, 60, true), below);
        assert_eq!(at(mode, Wrap::Square, WrapSide::Largest, 150, true), right);
    }
}

#[test]
fn a_setting_keeps_contextual_spacing_out_of_tables() {
    for (mode, allow, second) in [(11, false, 12.0), (11, true, 18.0), (15, true, 12.0)] {
        let mut t = Table::new(1, 1, 5000, Arc::default());
        t.rows[0].cells[0].blocks = vec![Block::para(para("r1", 0, 6, true)), Block::para(para("r2", 6, 0, true))];
        let mut d = Document { body: vec![Block::Table(Arc::new(t))], ..Default::default() };
        let st = Arc::make_mut(&mut d.settings);
        (st.compat_mode, st.space_same_style_in_table, st.do_not_use_html_auto_spacing) = (mode, allow, false);
        assert_eq!(tops(&Engine::new().layout(&d)), [0.0, second], "{mode} {allow}");
    }
}

#[test]
fn tight_objects_below_the_top_of_a_table_do_not_move_it() {
    for (mode, y, moved) in [(11, 16, false), (15, 16, true)] {
        let mut p = para("r0", 0, 0, false);
        object(&mut p, Wrap::Tight, y, 468);
        let mut t = Table::new(1, 1, 5000, Arc::default());
        t.rows[0].cells[0].blocks = vec![Block::para(para("r1", 0, 0, false))];
        let l = layout(mode, vec![Block::para(p), Block::Table(Arc::new(t))]);
        assert_eq!(tops(&l)[1] > 50.0, moved, "{mode} {y}");
    }
}

#[test]
fn auto_spacing_turned_off_leaves_the_lengths_given() {
    for (off, gap) in [(false, 14.0), (true, 11.0)] {
        let (mut a, mut b) = (para("r1", 0, 5, false), para("r2", 6, 0, false));
        (a.props.after_auto, b.props.before_auto) = (Some(true), Some(true));
        let mut d = Document { body: vec![Block::para(a), Block::para(b)], ..Default::default() };
        Arc::make_mut(&mut d.settings).do_not_use_html_auto_spacing = off;
        assert_eq!(tops(&Engine::new().layout(&d)), [0.0, 12.0 + gap], "{off}");
    }
}

#[test]
fn a_table_beside_an_object_stays_there_on_its_next_page() {
    for mode in [11, 15] {
        let mut p = para("r0", 0, 0, false);
        object(&mut p, Wrap::Square, 0, 200);
        let mut t = Table::new(60, 1, 3000, Arc::default());
        for row in &mut t.rows {
            row.cells[0].blocks = vec![Block::para(para("r1", 0, 0, false))];
        }
        let l = layout(mode, vec![Block::para(p), Block::Table(Arc::new(t))]);
        let x = |page: usize| l.pages[page].items.iter().filter_map(|it| if let Item::Para(p) = it { Some(p.x) } else { None }).last();
        assert!(x(0) > Some(250.0) && x(0) == x(1), "{mode}");
    }
}

#[test]
fn tight_objects_in_the_margins_move_nothing() {
    for (mode, x, aside) in [(11, -60, false), (11, -50, true), (15, -60, true)] {
        let mut p = para("r0", 0, 0, false);
        object(&mut p, Wrap::Tight, 0, 50);
        let Inline::Image(i) = &mut p.objects[0] else { unreachable!() };
        let a = i.anchor.as_mut().unwrap();
        (a.x, a.dist) = (x * 12_700, [0, 0, 254_000, 254_000]);
        let l = layout(mode, vec![Block::para(p)]);
        let item = l.pages[0].items.iter().find_map(|it| if let Item::Para(p) = it { Some(p) } else { None }).unwrap();
        assert_eq!(item.x + item.layout.lines[0].left > 73.0, aside, "{mode} {x}");
    }
}

#[test]
fn little_room_left_of_a_tight_object_sends_rows_below_it() {
    for (wrap, x, below) in [(Wrap::Tight, 7, false), (Wrap::Tight, 11, true), (Wrap::Square, 11, false), (Wrap::Square, 20, true)] {
        let mut p = para("r0", 0, 0, false);
        object(&mut p, wrap, 0, 60);
        let Inline::Image(i) = &mut p.objects[0] else { unreachable!() };
        i.anchor.as_mut().unwrap().x = x * 12_700;
        let mut t = Table::new(1, 1, 3000, Arc::default());
        t.rows[0].cells[0].blocks = vec![Block::para(para("r1", 0, 0, false))];
        let l = layout(11, vec![Block::para(p), Block::Table(Arc::new(t))]);
        assert_eq!(*tops(&l).last().unwrap() > 50.0, below, "{wrap:?} {x}");
    }
}

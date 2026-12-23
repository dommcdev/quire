//! Turned text in text boxes and table cells: Mongolian's lines stack rightwards, lines start at
//! the insets of the sides they run from, those past the far one are cut off, and a box fitting
//! its text is as wide as its lines need (measured in Word).

use std::sync::Arc;

use quire_layout::{Engine, Item, ShapeText};
use quire_model::*;

/// Left, top and width of the box the text is in, and the text.
type Laid = ([f32; 3], ShapeText);

fn paras(n: usize) -> Vec<Block> {
    let props = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() });
    let mut p = Paragraph::new("Text", props);
    p.props.space_after = Some(0);
    p.props.line = Some(LineSpacing::Multiple(1.0));
    (0..n).map(|_| Block::para(p.clone())).collect()
}

/// A box 200 by 150pt at 100, 100 with insets of 20, 30, 5 and 10pt.
fn text_box(rot: f32, rightwards: bool, v_align: VAlign, lines: usize, fit: bool) -> Laid {
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: None,
        line: None,
        line_w: 0.0,
        image: None,
        text: paras(lines),
        insets: [20.0, 30.0, 5.0, 10.0],
        v_align,
        fit_text: false,
        no_wrap: false,
        text_rot: rot,
        warp: None,
        effects: ShapeEffects { lines_rightwards: rightwards, auto_fit_height: fit, ..Default::default() },
    };
    let anchor = Anchor { rel_x: AnchorRel::Page, rel_y: AnchorRel::Page, x: units::pt_to_emu(100.0), y: units::pt_to_emu(100.0), ..Default::default() };
    let d = Drawing { cx: units::pt_to_emu(200.0), cy: units::pt_to_emu(150.0), anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(d.into()), &Default::default());
    shape(vec![Block::para(p)])
}

fn shape(body: Vec<Block>) -> Laid {
    let laid = Engine::new().layout(&Document { body, ..Default::default() });
    laid.pages[0].items.iter().find_map(|it| match it {
        Item::Shape { x, y, w, text, .. } => Some(([*x, *y, *w], text[0].clone())),
        _ => None,
    }).unwrap()
}

/// Where the baselines of lines turned clockwise are across the page, and where they start down it.
fn baselines(t: &ShapeText) -> Vec<(f32, f32)> {
    let lines = t.items.iter().filter_map(|it| if let Item::Para(p) = it { Some(p) } else { None }).flat_map(|p| {
        p.lines.clone().map(|i| (p.x + p.layout.lines[i as usize].left, p.line_top(i as usize) + p.layout.lines[i as usize].baseline))
    });
    lines.map(|(x, y)| if t.rot == 90.0 { (t.cx + t.cy - y, t.cy + x - t.cx) } else { (t.cx + y - t.cy, t.cy + t.cx - x) }).collect()
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.3, "{a} {b}");
}

// An Arial line of 12pt is 13.8pt high, 14.17 turned; its baseline is 2.73 from its bottom.
const LINE: f32 = 14.17;
const BELOW: f32 = 2.73;

#[test]
fn mongolian_lines_stack_rightwards() {
    let at = baselines(&text_box(90.0, true, VAlign::Top, 3, false).1);
    close(at[0].0, 120.0 + BELOW);
    close(at[1].0, at[0].0 + LINE);
    close(at[2].0, at[1].0 + LINE);
    close(at[0].1, 130.0);
    let at = baselines(&text_box(90.0, true, VAlign::Bottom, 3, false).1);
    close(at[2].0, 295.0 - LINE + BELOW);
}

#[test]
fn turned_lines_start_at_their_own_insets() {
    let at = baselines(&text_box(90.0, false, VAlign::Top, 2, false).1);
    close(at[0].0, 295.0 - LINE + BELOW);
    close(at[1].0, at[0].0 - LINE);
    close(at[0].1, 130.0);
    let at = baselines(&text_box(270.0, false, VAlign::Top, 2, false).1);
    close(at[0].0, 120.0 + LINE - BELOW);
    close(at[0].1, 240.0);
}

#[test]
fn past_the_far_inset_they_are_cut_off() {
    let sides = |rot, rightwards| text_box(rot, rightwards, VAlign::Center, 20, false).1.sides.unwrap();
    close(sides(90.0, false)[0], 120.0);
    close(sides(90.0, true)[1], 295.0);
    close(sides(270.0, false)[1], 295.0);
    assert!(text_box(90.0, false, VAlign::Top, 2, false).1.sides.is_none());
}

#[test]
fn a_box_fitting_its_turned_text_is_as_wide_as_it() {
    let ([x, y, w], _) = text_box(90.0, false, VAlign::Top, 3, true);
    close(x, 100.0);
    close(y, 100.0);
    close(w, 3.0 * LINE + 25.0);
}

#[test]
fn a_mongolian_cell() {
    let mut t = Table::new(1, 1, 3000, Default::default());
    t.rows[0].props.height = Some((2400, HeightRule::Exact));
    t.rows[0].cells[0].props.text_dir = TextDirection::TbLr;
    t.rows[0].cells[0].blocks = paras(2);
    let ([x, ..], text) = shape(vec![Block::Table(Arc::new(t)), Block::para(Paragraph::default())]);
    let at = baselines(&text);
    close(at[1].0, at[0].0 + LINE);
    assert!(at[0].0 - x < LINE, "{} {x}", at[0].0);
}

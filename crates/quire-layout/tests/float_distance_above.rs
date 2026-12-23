//! Text above a float's paragraph wraps around the float when the distance it keeps from text
//! reaches up there; the float stays where it was (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const TEXT: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip.";

fn para(text: &str) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.line = Some(LineSpacing::Exact(300)); // 15pt
    p.props.space_after = Some(0);
    p
}

/// Two paragraphs, then a 150pt wide float `y` points below the start of the third, keeping
/// `dist` points from what's above it.
fn doc(table: bool, y: i32, dist: i32, compat: u32) -> Document {
    let mut body = vec![Block::para(para(TEXT)), Block::para(para(TEXT))];
    let mut last = para(TEXT);
    if table {
        let mut t = Table::new(3, 1, 3000, Arc::default());
        t.props.float = Some(TableFloat { x: 0, y: y * 20, x_align: None, y_align: None, h_anchor: AnchorRel::Column, v_anchor: AnchorRel::Paragraph, dist: [0, 0, dist * 20, 0] });
        body.push(Block::Table(Arc::new(t)));
    } else {
        let anchor = Anchor { wrap: Wrap::Square, rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, y: units::pt_to_emu(y as f32), dist: [units::pt_to_emu(dist as f32), 0, 0, 0], layout_in_cell: true, ..Default::default() };
        let shape = Drawing { cx: units::pt_to_emu(150.0), cy: units::pt_to_emu(40.0), anchor: Some(anchor), parts: Vec::new(), chart_data: None, pad: [0.0; 4], source_xml: "".into() };
        last.insert_object(0, Inline::Shape(Arc::new(shape)), &Arc::default());
    }
    body.push(Block::para(last));
    let mut d = Document { body, ..Default::default() };
    Arc::make_mut(&mut d.settings).compat_mode = compat as _;
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_left, s.margin_right, s.margin_top, s.margin_bottom) = (1440, 1440, 1440, 1440);
    d
}

/// Per line of the first two paragraphs, whether it starts beside the float.
fn above(d: &Document) -> Vec<bool> {
    let l = Engine::new().layout(d);
    let paras = l.pages[0].items.iter().filter_map(|it| match it {
        Item::Para(pp) if pp.story == Story::Body && pp.path.len() == 1 && pp.path[0] < 2 => Some(pp),
        _ => None,
    });
    paras.flat_map(|pp| pp.layout.lines[pp.lines.start as usize..pp.lines.end as usize].iter().map(|l| pp.x + l.left > 200.0)).collect()
}

#[test]
fn the_distance_above_a_float_reaches_the_text_before_it() {
    for table in [true, false] {
        for compat in [14, 15] {
            let plain = above(&doc(table, 0, 0, compat));
            assert!(plain.iter().all(|b| !b), "{table} {compat}");
            // 10pt up is in the last line, 20pt in the one before it, from where text goes on
            // beside the float.
            for (y, dist, untouched) in [(0, 10, 1), (0, 20, 2), (10, 20, 1), (20, 20, 0)] {
                let lines = above(&doc(table, y, dist, compat));
                let first = lines.iter().position(|b| *b).unwrap_or(plain.len());
                assert_eq!(first, plain.len() - untouched, "{table} {compat} {y} {dist}");
            }
        }
    }
}

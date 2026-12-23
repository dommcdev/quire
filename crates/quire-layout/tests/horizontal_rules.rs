//! Horizontal rules (VML's `o:hr`), measured in Word with 12 pt Arial on a Letter page.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn arial() -> Arc<CharProps> {
    Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() })
}

/// Where a 3 pt rule in the middle of "One" and "Two" goes, and the baselines of the two.
fn rule(share: f32, align: Align, shaded: bool, set: fn(&mut ParaProps)) -> ([f32; 4], Vec<f32>, usize) {
    let part = ShapePart {
        effects: ShapeEffects { rule: Some(HorizontalRule { share: Some(share), align, shaded }), ..Default::default() },
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: Some(0xA0A0_A0FF),
        line: None,
        line_w: 0.0,
        image: None,
        text: Vec::new(),
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
    };
    let d = Drawing { cx: 0, cy: 3 * 12_700, anchor: None, parts: vec![part], chart_data: None, pad: [0.0, 2.5, 0.0, 2.5], source_xml: "".into() };
    let mut p = Paragraph::new("OneTwo", arial());
    p.insert_object(3, Inline::Shape(Arc::new(d)), &arial());
    p.props.line = Some(LineSpacing::Multiple(1.0));
    p.props.space_after = Some(0);
    set(&mut p.props);
    let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
    let mut out = ([0.0; 4], Vec::new(), 0);
    for i in &l.pages[0].items {
        match i {
            Item::Para(pp) => out.1 = pp.layout.lines.iter().map(|l| pp.oy + l.top + l.baseline).collect(),
            Item::Shape { x, y, w, h, drawing, .. } => (out.0, out.2) = ([*x, *y, *w, *h], drawing.parts.len()),
            _ => {}
        }
    }
    out
}

#[track_caller]
fn near(a: &[f32], b: &[f32]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.3), "{a:?} instead of {b:?}");
}

#[test]
fn a_rule_has_its_own_line_and_a_share_of_the_width() {
    let (r, lines, parts) = rule(1.0, Align::Left, false, |_| ());
    near(&r, &[72.0, 94.1, 468.0, 3.0]);
    assert_eq!((lines.len(), parts), (3, 1));
    near(&[lines[0], lines[2]], &[83.3, 110.9]);
    near(&rule(0.5, Align::Left, false, |_| ()).0, &[72.0, 94.1, 234.0, 3.0]);
    near(&rule(0.25, Align::Center, false, |_| ()).0, &[247.45, 94.1, 117.0, 3.0]);
    // The paragraph's own alignment doesn't count, and its indents narrow the rule.
    near(&rule(0.5, Align::Left, false, |p| p.align = Some(Align::Right)).0, &[72.0, 94.1, 234.0, 3.0]);
    near(&rule(1.0, Align::Left, false, |p| p.indent_left = Some(720)).0, &[108.0, 94.1, 432.0, 3.0]);
    // A shaded one has four edges.
    assert_eq!(rule(1.0, Align::Left, true, |_| ()).2, 5);
}

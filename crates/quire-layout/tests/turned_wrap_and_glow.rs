//! Text goes around a shape's wrap polygon turned and mirrored with the shape, and a glow or a
//! blurred shadow fades around what the shape paints (measured in Word).

use std::sync::Arc;

use quire_layout::halo::{Halo, halos};
use quire_layout::*;
use quire_model::*;

fn square(points: f32) -> ShapePart {
    ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: Some(0xFFC0_00FF),
        line: None,
        line_w: points,
        image: None,
        text: Vec::new(),
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    }
}

/// The widest step between two letters on the line at `y` points down the page, around a 144pt
/// square at (216, 144) whose wrap polygon is its left half.
fn gap(rot: f32, flip_h: bool, y: f32) -> (f32, f32) {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let mut p = Paragraph::new(&"i ".repeat(4000), Arc::default());
    p.props = ParaProps { line: Some(LineSpacing::Exact(200)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    let shape = Drawing {
        cx: units::pt_to_emu(144.0),
        cy: units::pt_to_emu(144.0),
        anchor: Some(Anchor {
            wrap: Wrap::Through,
            wrap_polygon: Some(vec![(0, 0), (0, 21600), (10800, 21600), (10800, 0), (0, 0)]),
            x: units::pt_to_emu(144.0),
            y: units::pt_to_emu(72.0),
            dist: [0; 4],
            ..Default::default()
        }),
        parts: vec![ShapePart { rot, flip_h, ..square(0.0) }],
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    };
    p.insert_object(0, Inline::Shape(Arc::new(shape)), &Arc::default());
    doc.body = vec![Block::para(p)];
    let s = Arc::make_mut(&mut doc.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    let layout = Engine::new().layout(&doc);
    let mut xs = Vec::new();
    for item in &layout.pages[0].items {
        let Item::Para(pp) = item else { continue };
        for (li, line) in pp.layout.lines.iter().enumerate() {
            if pp.line_top(li) <= y && y < pp.line_top(li) + line.height {
                let letters = line.clusters.clone().filter(|&c| pp.layout.shaped.clusters[c as usize].kind == Kind::Text);
                xs.extend(letters.map(|c| pp.x + pp.layout.xs[c as usize]));
            }
        }
    }
    xs.sort_by(f32::total_cmp);
    xs.windows(2).map(|w| (w[0], w[1])).max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0))).expect("letters")
}

#[test]
fn a_wrap_polygon_turns_with_its_shape() {
    // Turned a quarter it's the top half; mirrored, the right one. (A letter's width of leeway.)
    for (rot, flip, y, word) in [
        (0.0, false, 180.0, (216.0, 288.0)),
        (90.0, false, 180.0, (216.0, 360.0)),
        (180.0, false, 180.0, (288.0, 360.0)),
        (0.0, true, 180.0, (288.0, 360.0)),
    ] {
        let (a, b) = gap(rot, flip, y);
        assert!(word.0 - a > -0.5 && word.0 - a < 9.0 && b - word.1 > -0.5 && b - word.1 < 9.0, "{rot} {flip}: {a}..{b} instead of {word:?}");
    }
    // Below the top half there's no gap.
    let (a, b) = gap(90.0, false, 240.0);
    assert!(b - a < 9.0, "{a}..{b}");
}

/// The mask's opacity `out` points left of the square's left edge, halfway down it.
fn opacity(h: &Halo, out: f32) -> f32 {
    let m = h.mask().unwrap();
    let cell = m.rect[2] / m.cols as f32;
    let at = |x: f32, from: f32| ((x - from) / cell) as usize;
    m.alpha[at(72.0, m.rect[1]) * m.cols + at(-out, m.rect[0])] as f32 / 255.0
}

#[test]
fn soft_copies_fade_as_in_word() {
    let mut part = square(0.0);
    part.effects.glow = Some((20.0, 0x0000_FFFF));
    let glow = &halos(&part, 144.0, 144.0)[0];
    for (out, word) in [(2.0, 0.99), (6.0, 0.89), (10.0, 0.51), (15.0, 0.07), (21.0, 0.0)] {
        let got = opacity(glow, out);
        assert!((got - word).abs() < 0.08, "glow {out}: {got} instead of {word}");
    }
    // A see-through fill's shadow is as see-through, its glow isn't; the shadow is behind.
    part.fill = Some(0xFFC0_0066);
    part.effects.shadow = Some(ShapeShadow { blur: 20.0, ..ShapeShadow::new(0.0, 0.0, 0x0000_FFFF) });
    let both = halos(&part, 144.0, 144.0);
    assert_eq!([both[0].color, both[1].color], [0x0000_FF66, 0x0000_FFFF]);
    // Half gone at the edge itself, with a deviation of a third of the blur.
    for (out, word) in [(0.0, 0.5), (6.67, 0.16), (13.3, 0.02), (21.0, 0.0)] {
        let got = opacity(&both[0], out);
        assert!((got - word).abs() < 0.08, "shadow {out}: {got} instead of {word}");
    }
    // Nothing painted, nothing glows.
    part.fill = None;
    assert!(halos(&part, 144.0, 144.0).is_empty());
}

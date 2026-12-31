//! WordArt text bent between the lines of its preset (`a:prstTxWarp`): the outlines of the letters,
//! laid out in the shape as usual, are moved so that the text's ink fills the room between the
//! lines from end to end (measured in Word).

use quire_model::*;

use crate::flow::layout_unpaged;
use crate::shape::{DrawStyle, along, glyph_path};
use crate::{Engine, Item, ShapeText};

/// A letter's outlines, and the style it's drawn in.
struct Letter {
    outlines: Vec<Vec<[f32; 2]>>,
    style: DrawStyle,
}

/// A part's text bent to `warp`, in the box `inner` (left, top, width, height) of its `w`×`h` one:
/// a part of outlines for each style, and where each letter is in the part's box, as an empty text.
pub(crate) fn warped(eng: &mut Engine, doc: &Document, part: &ShapePart, warp: &str, (w, h): (f32, f32), inner: [f32; 4]) -> Option<(Vec<ShapePart>, Vec<ShapeText>)> {
    let [left, top, iw, ih] = inner;
    let lines = crate::geom::warp_lines(warp, &part.effects.warp_adj, iw, ih)?;
    if lines.len() < 2 || lines.iter().any(|l| l.len() < 2) {
        return None;
    }
    let mut items = Vec::new();
    layout_unpaged(eng, doc, &part.text, Story::Comment(u32::MAX), &Path::new(), iw, &mut Counter::default(), None, None, &mut items);
    // Each line's letters, and the middles of its characters.
    let mut rows: Vec<(Vec<Letter>, Vec<f32>)> = Vec::new();
    for pp in items.iter().filter_map(|it| if let Item::Para(pp) = it { Some(pp) } else { None }) {
        let l = &pp.layout;
        for (i, line) in l.lines.iter().enumerate() {
            let mut letters = Vec::new();
            for f in l.frags.iter().filter(|f| f.line as usize == i) {
                let Some(style) = l.shaped.styles.get(f.style as usize).filter(|s| !s.hidden) else { continue };
                let (x, y) = (pp.x + f.x, pp.oy + line.top + line.baseline - style.shift);
                for run in eng.shaper.glyph_runs(&f.text(&l.shaped), style) {
                    for mut outlines in run.outlines()? {
                        outlines.iter_mut().flatten().for_each(|p| *p = [x + p[0] * style.scale_x, y + p[1]]);
                        letters.push(Letter { outlines, style: style.clone() });
                    }
                }
            }
            let middle = |k: usize| pp.x + l.xs[k] + l.shaped.clusters[k].adv / 2.0;
            rows.push((letters, line.clusters.clone().map(|k| middle(k as usize)).collect()));
        }
    }
    let bounds = |rows: &[(Vec<Letter>, Vec<f32>)]| {
        let points = rows.iter().flat_map(|r| &r.0).flat_map(|l| &l.outlines).flatten();
        points.fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
    };
    let [l, _, r, _] = bounds(&rows);
    if r <= l {
        return None;
    }
    let mut parts: Vec<(DrawStyle, Vec<_>)> = Vec::new();
    let mut places = Vec::new();
    // Each pair of lines takes its share of the text's.
    let each = rows.len().div_ceil(lines.len() / 2);
    for (rows, pair) in rows.chunks(each).zip(lines.chunks(2)) {
        let [_, t, _, b] = bounds(rows);
        let tall = b - t;
        if tall <= 0.0 {
            continue;
        }
        let (above, below) = (along(&pair[0]), along(&pair[1]));
        let ends = |x: f32| (above((x - l) / (r - l)), below((x - l) / (r - l)));
        let place = |[x, y]: [f32; 2]| {
            let (a, b) = ends(x);
            let v = (y - t) / tall;
            [left + a[0] + (b[0] - a[0]) * v, top + a[1] + (b[1] - a[1]) * v]
        };
        for (letters, middles) in rows {
            for letter in letters {
                // Long straight edges bend with the lines.
                let Some(d) = glyph_path(&letter.outlines, Some(letter.style.size / 16.0), place) else { continue };
                if parts.last().is_none_or(|p| p.0 != letter.style) {
                    parts.push((letter.style.clone(), Vec::new()));
                }
                parts.last_mut()?.1.push((w, h, d, true, true));
            }
            for &x in middles {
                let (a, b) = ends(x);
                let [cx, cy] = place([x, t + tall / 2.0]);
                places.push(ShapeText { items: Vec::new(), cx, cy, rot: part.rot, scale: [iw / (r - l), (b[0] - a[0]).hypot(b[1] - a[1]) / tall], clip: false, bottom: None, backdrop: None, sides: None });
            }
        }
    }
    let paint = |c: Rgb, alpha: f32| c.0 << 8 | (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    let parts = parts.into_iter().map(|(style, paths)| {
        let fx = &style.fx;
        let hollow = fx.hollow.then_some((0.25, paint(style.color, 1.0)));
        let line = fx.stroke.as_ref().map(|s| (s.width, paint(s.color.unwrap_or(style.color), s.alpha))).or(hollow);
        ShapePart {
            geom: Geom::Paths(paths),
            flip_h: false,
            flip_v: false,
            fill: match &fx.fill {
                Some(f) => (f.alpha > 0.0).then(|| paint(f.color, f.alpha)),
                // Hollow letters are white, but empty with an outline of their own.
                None if fx.hollow => fx.stroke.is_none().then(|| paint(Rgb::WHITE, 1.0)),
                None => Some(paint(style.color, 1.0)),
            },
            line: line.map(|l| l.1),
            line_w: line.map_or(0.0, |l| l.0),
            image: None,
            text: Vec::new(),
            effects: ShapeEffects {
                shadow: fx.soft.shadow.or(fx.shadow.map(|s| ShapeShadow::new(s.dx, s.dy, paint(s.color, s.alpha)))),
                glow: fx.soft.glow.map(|g| (g.radius, g.color)),
                ..Default::default()
            },
            ..part.clone()
        }
    });
    Some((parts.collect(), places))
}

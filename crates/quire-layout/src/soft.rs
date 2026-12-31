//! Glows, blurred or reshaped shadows and reflections of letters (`w14:glow`, `w14:shadow`,
//! `w14:reflection`): the room they take of a line, and what's drawn behind the letters.
//! Measured in Word.

use quire_model::{ShapeShadow, TextGlow, TextReflection};
use skrifa::{
    GlyphId, MetadataProvider,
    instance::{LocationRef, Size},
    outline::{DrawSettings, OutlinePen},
};

use crate::geom::Contour;
use crate::halo::{Fade, Halo};
use crate::shape::{ShadowCopy, TextEffects};
use crate::{Frag, Kind, ParaLayout};

/// Effects of letters too soft for a sharp copy of them, in points at the letters' size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SoftEffects {
    pub glow: Option<TextGlow>,
    pub shadow: Option<ShapeShadow>,
    pub reflection: Option<TextReflection>,
    /// The ascent and descent of the letters' line, which the effects reshape.
    pub line: [f32; 2],
}

/// Whether a shadow is a copy of what casts it.
fn plain(s: &ShapeShadow) -> bool {
    s.blur == 0.0 && s.sx == 1.0 && s.sy == 1.0 && s.skew == [0.0; 2]
}

impl SoftEffects {
    /// The effects of letters of `size` points. Glows and shadows are as big as they say at 72 pt,
    /// and shrink less than smaller letters do.
    pub(crate) fn new(glow: Option<TextGlow>, shadow: Option<ShapeShadow>, reflection: Option<TextReflection>, size: f32) -> SoftEffects {
        let k = (size / 72.0).powf(0.7);
        SoftEffects {
            glow: glow.filter(|g| g.radius > 0.0).map(|g| TextGlow { radius: g.radius * k, ..g }),
            shadow: shadow.map(|s| ShapeShadow { dx: s.dx * k, dy: s.dy * k, blur: s.blur * k, ..s }),
            reflection: reflection.map(|r| TextReflection { blur: r.blur * size / 72.0, dist: r.dist * size / 8.0, ..r }),
            line: [0.0; 2],
        }
    }

    pub(crate) fn any(&self) -> bool {
        self.glow.is_some() || self.shadow.is_some() || self.reflection.is_some()
    }

    /// The sharp copy that a plain shadow is.
    pub(crate) fn sharp(&self) -> Option<ShadowCopy> {
        let s = self.shadow.filter(plain)?;
        Some(ShadowCopy { dx: s.dx, dy: s.dy, color: quire_model::Rgb(s.color >> 8), alpha: (s.color & 0xFF) as f32 / 255.0, legacy: false })
    }

    /// How far below the baseline letters are reflected.
    fn mirror(&self, r: &TextReflection) -> f32 {
        r.dist * self.line[1] / self.line[0].max(0.1)
    }

    /// How far the effects reach above and below the line.
    pub(crate) fn room(&self) -> [f32; 2] {
        let [asc, desc] = self.line;
        let (mut up, mut down) = (asc, desc);
        if let Some(g) = &self.glow {
            up = up.max(asc + g.radius * 0.75);
            down = down.max(desc + g.radius * 0.75);
        }
        if let Some(s) = &self.shadow {
            let (_, y, _, h) = s.rect(0.0, -asc, 0.0, asc + desc);
            up = up.max(s.blur - y.min(y + h));
            down = down.max(s.blur + y.max(y + h));
        }
        if let Some(r) = &self.reflection {
            // It ends where it's gone, but is whole when something of it is left there.
            let end = if r.end[0] * 255.0 < 1.0 { r.end[1] } else { 1.0 };
            down = down.max(2.0 * self.mirror(r) - r.sy * asc * end + r.blur);
        }
        [up - asc, down - desc]
    }
}

/// The outline of a glyph, from its origin on the baseline (y down).
pub(crate) fn outline(font: &parley::FontData, glyph: u32, size: f32) -> Vec<Vec<[f32; 2]>> {
    #[derive(Default)]
    struct Pen(Vec<Vec<[f32; 2]>>);
    impl Pen {
        /// Points along the curve from the last one on.
        fn curve(&mut self, at: impl Fn(f32, [f32; 2]) -> [f32; 2]) {
            const STEPS: usize = 5;
            let Some(path) = self.0.last_mut() else { return };
            let Some(&from) = path.last() else { return };
            path.extend((1..=STEPS).map(|i| at(i as f32 / STEPS as f32, from)));
        }
    }
    impl OutlinePen for Pen {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.push(vec![[x, -y]]);
        }
        fn line_to(&mut self, x: f32, y: f32) {
            if let Some(p) = self.0.last_mut() {
                p.push([x, -y]);
            }
        }
        fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
            self.curve(|t, from| {
                let u = 1.0 - t;
                [u * u * from[0] + 2.0 * u * t * cx + t * t * x, u * u * from[1] - 2.0 * u * t * cy - t * t * y]
            });
        }
        fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
            self.curve(|t, from| {
                let u = 1.0 - t;
                let [k0, k1, k2, k3] = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                [k0 * from[0] + k1 * ax + k2 * bx + k3 * x, k0 * from[1] - k1 * ay - k2 * by - k3 * y]
            });
        }
        fn close(&mut self) {}
    }
    let mut pen = Pen::default();
    if let Ok(f) = skrifa::FontRef::from_index(font.data.as_ref(), font.index)
        && let Some(g) = f.outline_glyphs().get(GlyphId::new(glyph))
    {
        let _ = g.draw(DrawSettings::unhinted(Size::new(size), LocationRef::default()), &mut pen);
    }
    pen.0
}

/// The box gradients of a fragment's letters go across, from the paragraph's left edge and the
/// line's baseline: that of the text around it which differs in nothing but being bold or italic,
/// by the height of its font (measured in Word).
pub fn gradient_box(pl: &ParaLayout, f: &Frag) -> Option<[f32; 4]> {
    let styles = &pl.shaped.styles;
    let st = &styles[f.style as usize];
    if st.fx.gradients().iter().all(Option::is_none) {
        return None;
    }
    let same = |style: u16| {
        let o = &styles[style as usize];
        style == f.style || o.family == st.family && o.size == st.size && o.shift == st.shift && o.color == st.color && o.fx.fill == st.fx.fill && o.fx.stroke == st.fx.stroke
    };
    let alike = |g: &&Frag| g.line == f.line && same(g.style);
    let (mut left, mut right) = (f.x, f.x + f.w);
    // A fragment narrower than the adjacency tolerance can match itself.
    // Require every step to extend an edge of the box.
    while let Some(g) = pl.frags.iter().filter(alike).find(|g| {
        g.w > 0.01 && ((g.x < left && (g.x + g.w - left).abs() < 0.05)
            || (g.x + g.w > right && (g.x - right).abs() < 0.05))
    }) {
        (left, right) = (left.min(g.x), right.max(g.x + g.w));
    }
    // The paragraph's mark after them counts.
    let last = f.line as usize + 1 == pl.lines.len() && !pl.frags.iter().any(|g| g.line == f.line && g.x > right - 0.05 && g.w > 0.01);
    if last && same(pl.shaped.mark_style) {
        right += pl.shaped.mark_width;
    }
    let [asc, desc] = st.fx.soft.line;
    Some([left, -st.shift - asc, right, desc - st.shift])
}

/// What's drawn behind a fragment's letters, the furthest back first, from the paragraph's left
/// edge and the line's baseline.
pub fn soft_copies(pl: &ParaLayout, f: &Frag) -> Vec<Halo> {
    let st = &pl.shaped.styles[f.style as usize];
    let TextEffects { soft, fill, .. } = &st.fx;
    if !soft.any() || st.hidden {
        return Vec::new();
    }
    let Some(line) = pl.lines.get(f.line as usize) else { return Vec::new() };
    // Each letter's outline as `at` places its points.
    let letters = |at: &dyn Fn([f32; 2]) -> [f32; 2]| -> Vec<Vec<Contour>> {
        let of = line.clusters.clone().map(|k| k as usize).filter(|&k| {
            let c = &pl.shaped.clusters[k];
            c.kind == Kind::Text && c.start >= f.bytes.start && c.end <= f.bytes.end
        });
        of.filter_map(|k| Some((pl.xs[k], pl.shaped.outlines.get(&pl.shaped.clusters[k].start)?)))
            .map(|(x, paths)| {
                let contour = |p: &Vec<[f32; 2]>| Contour { points: p.iter().map(|p| at([p[0] + x, p[1]])).collect(), curves: Vec::new(), closed: true, fill: true, stroke: false, fill_mod: Default::default() };
                paths.iter().map(contour).collect()
            })
            .collect()
    };
    let mut out = Vec::new();
    let [asc, desc] = soft.line;
    if let Some(r) = &soft.reflection {
        // Letters are reflected about their baseline, moved down, and cut off as far below it as
        // they'd be reflected.
        let m = soft.mirror(r);
        let (top, bottom) = (2.0 * m + r.sy * m, 2.0 * m - r.sy * asc);
        let y = |place: f32| top + (bottom - top) * place;
        let fade = Fade { top, from: [y(r.start[1]), r.start[0]], to: [y(r.end[1]), r.end[0]] };
        out.push(Halo::of_letters(letters(&|[x, y]| [x, 2.0 * m + r.sy * y]), 0.0, r.blur / 3.0, (fill.as_ref().map_or(st.color, |f| f.color).0 << 8) | 0xFF, Some(fade)));
    }
    if let Some(s) = soft.shadow.filter(|s| !plain(s)) {
        let at = |[x, y]: [f32; 2]| {
            let [x, y] = s.transform_point(x - f.x, y + asc, f.w, asc + desc);
            [x + f.x, y - asc]
        };
        out.push(Halo::of_letters(letters(&at), 0.0, s.blur / 3.0, s.color, None));
    }
    if let Some(g) = &soft.glow {
        out.push(Halo::of_letters(letters(&|p| p), g.radius / 2.0, g.radius / 6.0, g.color, None));
    }
    out
}

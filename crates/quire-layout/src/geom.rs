//! Shape outlines: preset geometries and custom paths as polygons in a part's box, with its
//! rotation and flips applied, for the screen and PDF to fill and stroke alike.

use std::sync::Arc;

use quire_model::*;

use crate::presets::{self, AVS, CMDS, GDS, NUM_BUILTINS, PATHS, PRESETS, VAR_BASE};

/// Preset definitions and the lists they point into.
pub struct Tables {
    pub presets: &'static [presets::PresetDef],
    pub avs: &'static [(&'static str, i32)],
    pub gds: &'static [(u8, i32, i32, i32)],
    pub paths: &'static [presets::PathDef],
    pub cmds: &'static [(u8, i32, i32, i32, i32)],
}

static SHAPES: Tables = Tables { presets: &PRESETS, avs: &AVS, gds: &GDS, paths: &PATHS, cmds: &CMDS };

/// The lines a DrawingML text warp (`a:prstTxWarp`) bends text between, or has it run along, in a
/// `w`×`h` box: a top and a bottom one for each share of the text. `None` if there's no such warp.
pub(crate) fn warp_lines(name: &str, adj: &[(Arc<str>, i64)], w: f32, h: f32) -> Option<Vec<Vec<[f32; 2]>>> {
    let tables = &crate::warp_presets::TABLES;
    let at = tables.presets.binary_search_by_key(&name, |p| p.name).ok()?;
    Some(eval_def(tables, &tables.presets[at], adj, w, h).into_iter().flatten().map(|c| c.points).collect())
}

/// DrawingML `<a:path fill="...">` colour shading modifier (ECMA-376 §20.1.10.37).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FillMod {
    #[default]
    Norm,
    Lighten,
    LightenLess,
    Darken,
    DarkenLess,
}

impl FillMod {
    /// Applies the path's shading modifier to an `0xRRGGBBAA` colour.
    pub fn apply(self, rgba: u32) -> u32 {
        let r = ((rgba >> 24) & 0xFF) as f32;
        let g = ((rgba >> 16) & 0xFF) as f32;
        let b = ((rgba >> 8) & 0xFF) as f32;
        let a = rgba & 0xFF;
        let ch = |c: f32| -> u32 {
            let v = match self {
                FillMod::Norm => c,
                FillMod::Lighten => c + (255.0 - c) * 0.4,
                FillMod::LightenLess => c + (255.0 - c) * 0.2,
                FillMod::Darken => c * 0.6,
                FillMod::DarkenLess => c * 0.8,
            };
            v.round().clamp(0.0, 255.0) as u32
        };
        (ch(r) << 24) | (ch(g) << 16) | (ch(b) << 8) | a
    }
}

/// A contour: points, and whether it closes, fills (with optional 3D shading modifier), and strokes.
pub struct Contour {
    pub points: Vec<[f32; 2]>,
    /// The curves its points follow, in order. Whatever moves the points moves or drops them.
    pub curves: Vec<Curve>,
    pub closed: bool,
    pub fill: bool,
    pub stroke: bool,
    pub fill_mod: FillMod,
}

impl Contour {
    /// Its points and those that control its curves.
    pub fn places_mut(&mut self) -> impl Iterator<Item = &mut [f32; 2]> {
        self.points.iter_mut().chain(self.curves.iter_mut().flat_map(|c| &mut c.control))
    }
}

/// A Bézier curve between two of a contour's points, which those between them follow.
#[derive(Clone, Copy, Debug)]
pub struct Curve {
    pub from: usize,
    pub to: usize,
    pub control: [[f32; 2]; 2],
}

/// Adds a curve from the last of `points` as `n` straight pieces.
fn curve_to(points: &mut Vec<[f32; 2]>, curves: &mut Vec<Curve>, [a, b, c]: [[f32; 2]; 3], n: usize) {
    let Some(&s) = points.last() else { return };
    if [a, b, c].iter().flatten().any(|v| !v.is_finite()) {
        return;
    }
    let from = points.len() - 1;
    points.extend((1..=n).map(|k| {
        let t = k as f32 / n as f32;
        let u = 1.0 - t;
        [0, 1].map(|i| u * u * u * s[i] + 3.0 * u * u * t * a[i] + 3.0 * u * t * t * b[i] + t * t * t * c[i])
    }));
    curves.push(Curve { from, to: points.len() - 1, control: [a, b] });
}

/// The control points of a quadratic curve as a cubic one.
fn cubic(s: [f32; 2], a: [f32; 2], c: [f32; 2]) -> [[f32; 2]; 3] {
    let to = |p: [f32; 2]| [0, 1].map(|i| p[i] + (a[i] - p[i]) * 2.0 / 3.0);
    [to(s), to(c), c]
}

/// Names of all 187 supported ECMA-376 DrawingML preset shapes.
pub fn preset_names() -> impl Iterator<Item = &'static str> {
    PRESETS.iter().map(|p| p.name)
}

fn resolve_guide(arg: i32, vars: &[f64; 280]) -> f64 {
    if arg >= VAR_BASE {
        vars[(arg - VAR_BASE) as usize]
    } else {
        arg as f64
    }
}

fn preset_vars(tables: &Tables, def: &presets::PresetDef, adj: &[(Arc<str>, i64)], w: f32, h: f32) -> [f64; 280] {
    const EMU_PER_PT: f64 = 12_700.0;
    const FD_TO_RAD: f64 = std::f64::consts::PI / 10_800_000.0;
    const RAD_TO_FD: f64 = 10_800_000.0 / std::f64::consts::PI;
    let wf = w as f64 * EMU_PER_PT;
    let hf = h as f64 * EMU_PER_PT;
    let ss = wf.min(hf);
    let ls = wf.max(hf);
    let mut vars = [0.0f64; 280];
    vars[0] = 0.0;
    vars[1] = 0.0;
    vars[2] = wf;
    vars[3] = hf;
    vars[4] = wf;
    vars[5] = hf;
    vars[6] = wf / 2.0;
    vars[7] = hf / 2.0;
    vars[8] = ss;
    vars[9] = ls;
    vars[10] = wf / 2.0;
    vars[11] = wf / 3.0;
    vars[12] = wf / 4.0;
    vars[13] = wf / 6.0;
    vars[14] = wf / 8.0;
    vars[15] = wf / 32.0;
    vars[16] = hf / 2.0;
    vars[17] = hf / 3.0;
    vars[18] = hf / 4.0;
    vars[19] = hf / 6.0;
    vars[20] = ss / 6.0;
    vars[21] = ss / 8.0;
    vars[22] = ss / 16.0;
    vars[23] = ss / 32.0;
    vars[24] = 10_800_000.0;
    vars[25] = 5_400_000.0;
    vars[26] = 16_200_000.0;
    let mut slot = NUM_BUILTINS;
    let av_slice = &tables.avs[def.av_start as usize..def.av_start as usize + def.av_len as usize];
    for (i, &(av_name, default_val)) in av_slice.iter().enumerate() {
        let val = adj
            .iter()
            .find(|(k, _)| !k.is_empty() && &**k == av_name)
            .or_else(|| adj.get(i).filter(|(k, _)| k.is_empty()))
            .map(|(_, v)| *v as f64)
            .unwrap_or(default_val as f64);
        vars[slot] = val;
        slot += 1;
    }
    let gd_slice = &tables.gds[def.gd_start as usize..def.gd_start as usize + def.gd_len as usize];
    for &(op, a_raw, b_raw, c_raw) in gd_slice {
        let (a, b, c) = (
            resolve_guide(a_raw, &vars),
            resolve_guide(b_raw, &vars),
            resolve_guide(c_raw, &vars),
        );
        let v = match op {
            0 => a,
            1 => {
                if c == 0.0 {
                    0.0
                } else {
                    (a * b) / c
                }
            }
            2 => (a + b) - c,
            3 => {
                if c == 0.0 {
                    0.0
                } else {
                    (a + b) / c
                }
            }
            4 => {
                if a > 0.0 {
                    b
                } else {
                    c
                }
            }
            5 => a.abs(),
            6 => b.atan2(a) * RAD_TO_FD,
            7 => a * c.atan2(b).cos(),
            8 => a * (b * FD_TO_RAD).cos(),
            9 => a.max(b),
            10 => a.min(b),
            11 => (a * a + b * b + c * c).sqrt(),
            12 => {
                if b < a {
                    a
                } else if b > c {
                    c
                } else {
                    b
                }
            }
            13 => a * c.atan2(b).sin(),
            14 => a * (b * FD_TO_RAD).sin(),
            15 => a.max(0.0).sqrt(),
            16 => a * (b * FD_TO_RAD).tan(),
            _ => 0.0,
        };
        vars[slot] = if v.is_finite() { v } else { 0.0 };
        slot += 1;
    }
    vars
}

/// Where a shape's text goes in it, in fractions of its size, when that isn't all of it.
pub fn text_rect(part: &ShapePart, vml: bool, w: f32, h: f32) -> Option<[f32; 4]> {
    let of = |w, h| part.effects.text_rect.or_else(|| preset_text_rect(&part.geom, w, h));
    if !vml {
        return of(w, h);
    }
    // VML shapes have it in what their insets and outline leave of the box (measured in Word).
    let line = if part.line.is_some() { part.line_w } else { 0.0 };
    let (iw, ih) = (w - part.insets[0] - part.insets[2] - line, h - part.insets[1] - part.insets[3] - line);
    if iw <= 0.0 || ih <= 0.0 {
        return of(w, h);
    }
    let [l, t, r, b] = of(iw, ih)?;
    let (kw, kh) = (iw / w, ih / h);
    Some([l * kw, t * kh, 1.0 - (1.0 - r) * kw, 1.0 - (1.0 - b) * kh])
}

/// Returns the preset definition's DrawingML text rectangle in normalized shape coordinates.
pub fn preset_text_rect(geom: &Geom, w: f32, h: f32) -> Option<[f32; 4]> {
    let Geom::Preset(name, adj) = geom else {
        return None;
    };
    let idx = PRESETS
        .binary_search_by_key(&name.as_ref(), |p| p.name)
        .ok()?;
    let def = &PRESETS[idx];
    if !def.has_text_rect || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let mut vars = preset_vars(&SHAPES, def, adj, w, h);
    // These DrawingML built-ins appear in text rects but not in the path guide tables. Keep them
    // after all per-preset guides so they don't shift the generated path guide indices.
    vars[276] = w as f64 * 12_700.0 / 5.0; // wd5
    vars[277] = w as f64 * 12_700.0 / 12.0; // wd12
    vars[278] = h as f64 * 12_700.0 / 5.0; // hd5
    vars[279] = h as f64 * 12_700.0 / 8.0; // hd8
    let emu_w = w as f64 * 12_700.0;
    let emu_h = h as f64 * 12_700.0;
    Some([
        (resolve_guide(def.text_rect[0], &vars) / emu_w) as f32,
        (resolve_guide(def.text_rect[1], &vars) / emu_h) as f32,
        (resolve_guide(def.text_rect[2], &vars) / emu_w) as f32,
        (resolve_guide(def.text_rect[3], &vars) / emu_h) as f32,
    ])
}

/// Evaluates any of the 187 ECMA-376 DrawingML preset shapes using exact guide formulas and
/// adjustment values from `presetShapeDefinitions.xml`.
fn eval_preset(name: &str, adj: &[(Arc<str>, i64)], w: f32, h: f32) -> Vec<Vec<Contour>> {
    let idx = match PRESETS.binary_search_by_key(&name, |p| p.name) {
        Ok(i) => i,
        Err(_) => {
            // Unknown preset name: fall back to a simple rectangle.
            return vec![vec![Contour {
                points: vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
                curves: Vec::new(),
                closed: true,
                fill: true,
                stroke: true,
                fill_mod: FillMod::Norm,
            }]];
        }
    };
    eval_def(&SHAPES, &PRESETS[idx], adj, w, h)
}

fn eval_def(tables: &Tables, def: &presets::PresetDef, adj: &[(Arc<str>, i64)], w: f32, h: f32) -> Vec<Vec<Contour>> {
    use std::f64::consts::{PI, TAU};
    const EMU_PER_PT: f64 = 12_700.0;
    const FD_TO_RAD: f64 = PI / 10_800_000.0;

    // Evaluate guides in EMU scale (f64) for exact parity with Word's DrawingML math.
    let vars = preset_vars(tables, def, adj, w, h);
    let resolve = |arg: i32, vars: &[f64; 280]| -> f64 {
        if arg >= VAR_BASE {
            vars[(arg - VAR_BASE) as usize]
        } else {
            arg as f64
        }
    };

    let mut paths = Vec::new();
    let path_slice =
        &tables.paths[def.path_start as usize..def.path_start as usize + def.path_len as usize];
    for p in path_slice {
        let (sx, sy) = if p.w > 0 && p.h > 0 {
            (w as f64 / p.w as f64, h as f64 / p.h as f64)
        } else {
            (1.0 / EMU_PER_PT, 1.0 / EMU_PER_PT)
        };
        let (fill, fill_mod) = match p.fill {
            1 => (false, FillMod::Norm),
            2 => (true, FillMod::Lighten),
            3 => (true, FillMod::LightenLess),
            4 => (true, FillMod::Darken),
            5 => (true, FillMod::DarkenLess),
            _ => (true, FillMod::Norm),
        };
        let stroke = p.stroke;
        let mut out = Vec::new();
        let cmd_slice = &tables.cmds[p.cmd_start as usize..p.cmd_start as usize + p.cmd_len as usize];

        let mut cur: Vec<[f32; 2]> = Vec::new();
        let mut curves = Vec::new();
        let mut pos = [0.0f64, 0.0f64];
        let mut ci = 0usize;
        let at = |x: f64, y: f64| [(x * sx) as f32, (y * sy) as f32];

        let push_pt = |cur: &mut Vec<[f32; 2]>, x: f64, y: f64| {
            let px = (x * sx) as f32;
            let py = (y * sy) as f32;
            if px.is_finite() && py.is_finite() {
                cur.push([px, py]);
            }
        };

        while ci < cmd_slice.len() {
            let (op, a, b, c, d) = cmd_slice[ci];
            ci += 1;
            match op {
                0 => {
                    // moveTo
                    if cur.len() > 1 {
                        out.push(Contour {
                            points: std::mem::take(&mut cur),
                            curves: std::mem::take(&mut curves),
                            closed: false,
                            fill,
                            stroke,
                            fill_mod,
                        });
                    }
                    cur.clear();
                    curves.clear();
                    pos = [resolve(a, &vars), resolve(b, &vars)];
                    push_pt(&mut cur, pos[0], pos[1]);
                }
                1 => {
                    // lnTo
                    pos = [resolve(a, &vars), resolve(b, &vars)];
                    push_pt(&mut cur, pos[0], pos[1]);
                }
                2 => {
                    // arcTo(wR, hR, stAng, swAng)
                    let wr = resolve(a, &vars);
                    let hr = resolve(b, &vars);
                    let st = resolve(c, &vars);
                    let sw = resolve(d, &vars);
                    if wr.abs() > 1e-6 && hr.abs() > 1e-6 && sw.abs() > 1e-3 {
                        let st_rad = st * FD_TO_RAD;
                        let en_rad = (st + sw) * FD_TO_RAD;
                        let mut t0 = (wr * st_rad.sin()).atan2(hr * st_rad.cos());
                        t0 += ((st_rad - t0) / TAU).round() * TAU;
                        let mut t1 = (wr * en_rad.sin()).atan2(hr * en_rad.cos());
                        t1 += ((en_rad - t1) / TAU).round() * TAU;
                        if sw > 0.0 && t1 < t0 {
                            t1 += TAU;
                        } else if sw < 0.0 && t1 > t0 {
                            t1 -= TAU;
                        }
                        let cx = pos[0] - wr * t0.cos();
                        let cy = pos[1] - hr * t0.sin();
                        // Fine enough to stay within 0.03pt of a large curve.
                        let r = wr.abs().max(hr.abs()) / 12_700.0;
                        let step = (2.0 * (1.0 - 0.03 / r.max(0.06)).acos()).min(PI / 16.0);
                        // Word draws a curve for each quarter from the start, and one for the rest.
                        let mut from = t0;
                        while (t1 - from).abs() > 1e-6 {
                            let turn = (t1 - from).clamp(-PI / 2.0, PI / 2.0);
                            let to = from + turn;
                            let k = 4.0 / 3.0 * (turn / 4.0).tan();
                            let on = |t: f64, along: f64| at(cx + wr * (t.cos() - along * t.sin()), cy + hr * (t.sin() + along * t.cos()));
                            let steps = (turn.abs() / step).ceil().clamp(1.0, 64.0) as usize;
                            curve_to(&mut cur, &mut curves, [on(from, k), on(to, -k), on(to, 0.0)], steps);
                            pos = [cx + wr * to.cos(), cy + hr * to.sin()];
                            from = to;
                        }
                    }
                }
                3 => {
                    // quadBezTo
                    let (x1, y1, x2, y2) = (
                        resolve(a, &vars),
                        resolve(b, &vars),
                        resolve(c, &vars),
                        resolve(d, &vars),
                    );
                    curve_to(&mut cur, &mut curves, cubic(at(pos[0], pos[1]), at(x1, y1), at(x2, y2)), 8);
                    pos = [x2, y2];
                }
                4 => {
                    // cubicBezTo (pair of op 4 + op 5)
                    let (x1, y1, x2, y2) = (
                        resolve(a, &vars),
                        resolve(b, &vars),
                        resolve(c, &vars),
                        resolve(d, &vars),
                    );
                    if ci < cmd_slice.len() && cmd_slice[ci].0 == 5 {
                        let (_, a2, b2, _, _) = cmd_slice[ci];
                        ci += 1;
                        let (x3, y3) = (resolve(a2, &vars), resolve(b2, &vars));
                        curve_to(&mut cur, &mut curves, [at(x1, y1), at(x2, y2), at(x3, y3)], 12);
                        pos = [x3, y3];
                    }
                }
                6 => {
                    // close
                    if cur.len() > 1 {
                        out.push(Contour {
                            points: std::mem::take(&mut cur),
                            curves: std::mem::take(&mut curves),
                            closed: true,
                            fill,
                            stroke,
                            fill_mod,
                        });
                    } else {
                        cur.clear();
                        curves.clear();
                    }
                }
                _ => {}
            }
        }
        if cur.len() > 1 {
            out.push(Contour {
                points: cur,
                curves,
                closed: false,
                fill,
                stroke,
                fill_mod,
            });
        }
        paths.push(out);
    }
    let _ = presets::VAR_BASE;
    paths
}

#[cfg(test)]
mod text_rect_tests {
    use super::*;

    /// The open head Word drew on a 4.5pt line (research 3.9), from its tip.
    #[test]
    fn an_open_head_is_words() {
        let effects = ShapeEffects { head_end: ArrowEnd::Open, ..Default::default() };
        let (line, heads) = arrowed(&[[0.0, 0.0], [80.0, 0.0]], 4.5, 1.0, &effects, false);
        let near = |p: [f32; 2], q: [f32; 2]| assert!((p[0] - q[0]).abs() < 0.02 && (p[1] - q[1]).abs() < 0.02, "{p:?} {q:?}");
        near(line[0], [4.455, 0.0]);
        let h = &heads[0];
        near(h.points[0], [16.82, 9.82]);
        near(h.points[2], [16.82, -9.82]);
        near(h.points[h.curves[1].to], [19.09, -5.93]);
        near(h.curves[0].control[0], [17.895, -10.44]);
        near(h.points[h.curves[1].to + 1], [5.589, 1.94]);
    }

    /// Word's gridline at 256.08 pt in a chart at 70.85 pt: the line snaps to a printer dot,
    /// its ends along the plot don't (issue #19).
    #[test]
    fn gridlines_snap_to_printer_dots() {
        let line = Contour { points: vec![[26.219, 185.2], [421.0, 185.2]], curves: Vec::new(), closed: false, fill: false, stroke: true, fill_mod: FillMod::Norm };
        let mut paths = vec![vec![line]];
        snap_dots(&mut paths, Dots::Line, [70.85, 70.85], 1.0);
        let p = &paths[0][0].points;
        assert!((70.85 + p[0][1] - 256.08).abs() < 0.001, "{p:?}");
        assert_eq!(p[0][0], 26.219);
        assert_eq!(p[1][0], 421.0);
    }

    /// The pens Word wrote for these outlines (research 3.8).
    #[test]
    fn pens_are_words() {
        let pen = |cap, old| LinePen { cap, join: PenEnd::Round, old };
        let of = |p, closed, d: &[f32]| { let (cap, _, dashes) = outline_pen(p, closed, d, 0.75); (cap, dashes) };
        assert_eq!(of(pen(PenEnd::Flat, true), true, &[]), (PenEnd::Round, vec![]));
        assert_eq!(of(pen(PenEnd::Flat, true), false, &[]), (PenEnd::Flat, vec![]));
        assert_eq!(of(pen(PenEnd::Round, false), true, &[4.0, 3.0, 1.0, 3.0]), (PenEnd::Round, vec![2.25, 3.0, 0.0, 3.0]));
        assert_eq!(of(pen(PenEnd::Sharp, false), false, &[4.0, 3.0]), (PenEnd::Sharp, vec![2.25, 3.0]));
        assert_eq!(of(pen(PenEnd::Sharp, false), true, &[4.0, 3.0]), (PenEnd::Flat, vec![3.0, 2.25]));
    }

    #[test]
    fn preset_text_rects_evaluate_the_definition_guides() {
        let rect = |name: &str| {
            preset_text_rect(&Geom::Preset(name.into(), Vec::new()), 82.0, 62.0).unwrap()
        };
        let close = |a: f32, b: f32| assert!((a - b).abs() < 0.0001, "{a} != {b}");

        let cube = rect("cube");
        close(cube[1], 0.25);
        close(cube[3], 1.0);
        let can = rect("can");
        close(can[1], 0.25);
        close(can[3], 0.875);
        let bevel = rect("bevel");
        close(bevel[1], 0.125);
        close(bevel[3], 0.875);
        let callout = rect("wedgeRoundRectCallout");
        close(callout[1], 3.025 / 62.0);
        close(callout[3], 1.0 - 3.025 / 62.0);
    }
}

/// Flattens SVG path data (absolute M, L, C, Q, Z) into contours, scaled by `sx`, `sy`.
fn flatten(d: &str, sx: f32, sy: f32) -> Vec<(Vec<[f32; 2]>, Vec<Curve>, bool)> {
    let mut out = Vec::new();
    let mut curves: Vec<Curve> = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let mut pos = [0.0f32, 0.0];
    let mut toks = d
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .peekable();
    let mut cmd = 'M';
    let mut nums: Vec<f32> = Vec::new();
    let flush_cmd = |cmd: char,
                     nums: &[f32],
                     cur: &mut Vec<[f32; 2]>,
                     curves: &mut Vec<Curve>,
                     out: &mut Vec<(Vec<[f32; 2]>, Vec<Curve>, bool)>,
                     pos: &mut [f32; 2]| {
        let p = |i: usize| [nums[i] * sx, nums[i + 1] * sy];
        match cmd {
            'M' if nums.len() >= 2 => {
                if cur.len() > 1 {
                    out.push((std::mem::take(cur), std::mem::take(curves), false));
                }
                cur.clear();
                curves.clear();
                *pos = p(0);
                cur.push(*pos);
            }
            'L' if nums.len() >= 2 => {
                *pos = p(0);
                cur.push(*pos);
            }
            'C' if nums.len() >= 6 => {
                let (a, b, c) = (p(0), p(2), p(4));
                curve_to(cur, curves, [a, b, c], 12);
                *pos = c;
            }
            'Q' if nums.len() >= 4 => {
                let (a, c) = (p(0), p(2));
                curve_to(cur, curves, cubic(*pos, a, c), 8);
                *pos = c;
            }
            'Z' => {
                if cur.len() > 1 {
                    out.push((std::mem::take(cur), std::mem::take(curves), true));
                }
            }
            _ => {}
        }
    };
    while let Some(t) = toks.next() {
        let (head, rest) = t.split_at(
            t.find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(t.len()),
        );
        if !head.is_empty() {
            flush_cmd(cmd, &nums, &mut cur, &mut curves, &mut out, &mut pos);
            nums.clear();
            cmd = head.chars().next().unwrap_or('M');
            if cmd == 'Z' {
                flush_cmd('Z', &[], &mut cur, &mut curves, &mut out, &mut pos);
                cmd = ' ';
            }
        }
        if let Ok(v) = rest.parse::<f32>() {
            nums.push(v);
        }
        let _ = toks.peek();
    }
    flush_cmd(cmd, &nums, &mut cur, &mut curves, &mut out, &mut pos);
    if cur.len() > 1 {
        out.push((cur, curves, false));
    }
    out
}

/// The part's contours in a `w`×`h` box at the origin, rotated and flipped about its centre.
pub fn part_contours(part: &ShapePart, w: f32, h: f32) -> Vec<Contour> {
    part_paths(part, w, h).into_iter().flatten().collect()
}

/// Moves a chart part's straight contours onto whole dots of a 600 dpi printer, in page
/// points: Word snaps an interior gridline's place across the plot, not its ends along it, and
/// a bar's edges but the one on the baseline (every interior gridline in the 11 documents of
/// issue #19, and synthetic charts at four page offsets, where moving the chart 0.15 pt moved
/// its gridlines and bar tops 0.12 pt). `origin` is where the part's box sits on the page, and
/// the points are scaled by `k` from points.
pub fn snap_dots(paths: &mut [Vec<Contour>], dots: Dots, origin: [f32; 2], k: f32) {
    let dot = 72.0 / 600.0;
    let snap = |at: f32| ((at / dot).round() * dot - at) * k;
    for c in paths.iter_mut().flatten() {
        if !c.curves.is_empty() || c.points.is_empty() {
            continue;
        }
        match dots {
            Dots::None => {}
            Dots::Line if c.points.len() == 2 => {
                let axis = if (c.points[0][1] - c.points[1][1]).abs() < 0.001 {
                    1
                } else if (c.points[0][0] - c.points[1][0]).abs() < 0.001 {
                    0
                } else {
                    continue;
                };
                let by = snap(origin[axis] + c.points[0][axis] / k);
                for p in &mut c.points {
                    p[axis] += by;
                }
            }
            Dots::Edges(edges) => {
                let lo = [0, 1].map(|axis| c.points.iter().map(|p| p[axis]).fold(f32::MAX, f32::min));
                let hi = [0, 1].map(|axis| c.points.iter().map(|p| p[axis]).fold(f32::MIN, f32::max));
                for (axis, (at_lo, at_hi)) in [(edges[0], edges[2]), (edges[1], edges[3])].into_iter().enumerate() {
                    let (by_lo, by_hi) = (snap(origin[axis] + lo[axis] / k), snap(origin[axis] + hi[axis] / k));
                    for p in &mut c.points {
                        if at_lo && (p[axis] - lo[axis]).abs() < 0.001 {
                            p[axis] += by_lo;
                        } else if at_hi && (p[axis] - hi[axis]).abs() < 0.001 {
                            p[axis] += by_hi;
                        }
                    }
                }
            }
            Dots::Line => {}
        }
    }
}

/// Custom subpaths share an even-odd fill within one source path. Preset contours
/// retain their individual fills and shading.
/// The box a part's picture fills, relative to the part's unturned one of `w` by `h`: that, or the
/// one around the turned part when the picture stays upright. Then the picture's own turn.
pub fn picture_frame(part: &ShapePart, w: f32, h: f32) -> ([f32; 4], (f32, bool, bool)) {
    if !part.effects.picture.upright {
        return ([0.0, 0.0, w, h], (part.rot, part.flip_h, part.flip_v));
    }
    let (sin, cos) = part.rot.to_radians().sin_cos();
    let (bw, bh) = ((w * cos).abs() + (h * sin).abs(), (w * sin).abs() + (h * cos).abs());
    ([(w - bw) / 2.0, (h - bh) / 2.0, bw, bh], (0.0, false, false))
}

/// A VML oval or rounded rectangle with corners of `rx` by `ry`. Word goes around them the other way
/// than DrawingML's, from the left end of the top (measured in Word).
fn old_round(w: f32, h: f32, [rx, ry]: [f32; 2]) -> Contour {
    const K: f32 = 0.447_715_24; // 1 - 4/3 (√2 - 1)
    let mut points = vec![[rx, 0.0]];
    let mut curves = Vec::new();
    let straight = 2.0 * rx < w || 2.0 * ry < h;
    let mut go = |line: [f32; 2], curve: [[f32; 2]; 3]| {
        if straight && points[points.len() - 1] != line {
            points.push(line);
        }
        curve_to(&mut points, &mut curves, curve, 12);
    };
    go([rx, 0.0], [[rx * K, 0.0], [0.0, ry * K], [0.0, ry]]);
    go([0.0, h - ry], [[0.0, h - ry * K], [rx * K, h], [rx, h]]);
    go([w - rx, h], [[w - rx * K, h], [w, h - ry * K], [w, h - ry]]);
    go([w, ry], [[w, ry * K], [w - rx * K, 0.0], [w - rx, 0.0]]);
    Contour { points, curves, closed: true, fill: true, stroke: true, fill_mod: FillMod::Norm }
}

/// The outlines of the unturned `geom` of `w` by `h`, by source path.
fn geom_paths(geom: &Geom, w: f32, h: f32) -> Vec<Vec<Contour>> {
    match geom {
        Geom::Preset(name, adj) => eval_preset(name, adj, w, h),
        Geom::Paths(paths) => paths
            .iter()
            .map(|(pw, ph, d, fill, stroke)| {
                let (sx, sy) = (
                    if *pw > 0.0 { w / pw } else { 1.0 },
                    if *ph > 0.0 { h / ph } else { 1.0 },
                );
                flatten(d, sx, sy)
                    .into_iter()
                    .map(move |(points, curves, closed)| Contour {
                        points,
                        curves,
                        closed,
                        fill: *fill,
                        stroke: *stroke,
                        fill_mod: FillMod::Norm,
                    })
                    .collect()
            })
            .collect(),
    }
}

pub fn part_paths(part: &ShapePart, w: f32, h: f32) -> Vec<Vec<Contour>> {
    let mut paths = match &part.geom {
        Geom::Preset(name, _) if part.effects.pen.old && &**name == "rect" => {
            // Word goes down an old rectangle's left side first, also if it's turned (10 in
            // fdo70838 and fdo75722-vml).
            let mut paths = geom_paths(&part.geom, w, h);
            for contour in paths.iter_mut().flatten() {
                contour.points[1..].reverse();
            }
            paths
        }
        Geom::Preset(name, adj) if part.effects.pen.old && matches!(&**name, "ellipse" | "roundRect") => {
            let corner = adj.iter().find(|(n, _)| &**n == "adj").map_or(16_667, |a| a.1) as f32 / 100_000.0;
            let r = if &**name == "ellipse" { [w / 2.0, h / 2.0] } else { [w.min(h) * corner.clamp(0.0, 0.5); 2] };
            vec![vec![old_round(w, h, r)]]
        }
        geom => geom_paths(geom, w, h),
    };
    let (cx, cy) = (w / 2.0, h / 2.0);
    let (sin, cos) = part.rot.to_radians().sin_cos();
    for c in paths.iter_mut().flatten() {
        for p in c.places_mut() {
            let (mut x, mut y) = (p[0] - cx, p[1] - cy);
            if part.flip_h {
                x = -x;
            }
            if part.flip_v {
                y = -y;
            }
            *p = [cx + x * cos - y * sin, cy + x * sin + y * cos];
        }
    }
    paths
}

/// Take a solid compound fill once, leaving the individual outlines for stroking.
pub fn take_compound_fill(part: &ShapePart, contours: &mut [Contour]) -> Option<u32> {
    let color = part.fill?;
    if contours.len() < 2 || !contours[0].fill || part.effects.gradient.is_some() {
        return None;
    }
    let color = contours[0].fill_mod.apply(color);
    for c in contours {
        c.fill = false;
    }
    Some(color)
}

/// Samples a `LinearGradient` at `t` in `0.0..=1.0`, returning `0xRRGGBBAA`.
pub fn sample_gradient(grad: &LinearGradient, t: f32) -> u32 {
    sample_stops(&grad.stops, t)
}

fn sample_stops(stops: &[(f32, u32)], t: f32) -> u32 {
    if stops.is_empty() {
        return 0;
    }
    let t = t.clamp(0.0, 1.0);
    if t <= stops[0].0 {
        return stops[0].1;
    }
    for w in stops.windows(2) {
        let ((p0, c0), (p1, c1)) = (w[0], w[1]);
        if t <= p1 {
            let u = if (p1 - p0).abs() < 1e-6 {
                0.0
            } else {
                ((t - p0) / (p1 - p0)).clamp(0.0, 1.0)
            };
            let lerp = |shift: u32| -> u32 {
                let a = ((c0 >> shift) & 0xFF) as f32;
                let b = ((c1 >> shift) & 0xFF) as f32;
                ((a + (b - a) * u).round().clamp(0.0, 255.0) as u32) << shift
            };
            return lerp(24) | lerp(16) | lerp(8) | lerp(0);
        }
    }
    stops.last().unwrap().1
}

/// A part's gradient with stops wherever its colours turn, for painting in straight steps.
pub fn painted_gradient(part: &ShapePart) -> Option<LinearGradient> {
    let (g, blend) = (part.effects.gradient.as_ref()?, part.effects.gradient_blend);
    if blend == Default::default() {
        return Some(g.clone());
    }
    let between = |w: &[(f32, u32)]| {
        let ((a, from), (b, to)) = (w[0], w[1]);
        (0..=16).map(move |i| i as f32 / 16.0).map(move |t| (a + (b - a) * t, blend.mix(from, to, t)))
    };
    Some(LinearGradient { angle: g.angle, scaled: g.scaled, rot_with_shape: g.rot_with_shape, stops: g.stops.windows(2).flat_map(between).collect() })
}

/// Where a part's linear gradient starts and ends in its `w`×`h` box (the frame
/// `part_paths` points are in), and its unit direction. The stops run across the whole
/// box: the first at one side's projection, the last at the other's, whatever outline
/// is inside it. `scaled` skews the direction by the box's aspect, and the direction
/// turns with the part unless `rotWithShape` says otherwise (all measured in Word:
/// 31 lab shapes at angles 0–315°, scaled and not, turned 0/30/90°; Word's own
/// shading vector is a mirrored multiple of this one, with the same colours across
/// the box).
pub fn gradient_vector(part: &ShapePart, grad: &LinearGradient, w: f32, h: f32) -> ([f32; 2], [f32; 2], [f32; 2]) {
    let (uy, ux) = grad.angle.to_radians().sin_cos();
    let (mut ux, mut uy) = if grad.scaled { (ux * h, uy * w) } else { (ux, uy) };
    if part.flip_h {
        ux = -ux;
    }
    if part.flip_v {
        uy = -uy;
    }
    let len = ux.hypot(uy).max(1e-6);
    let (ux, uy) = (ux / len, uy / len);
    let (sin, cos) = if grad.rot_with_shape { part.rot.to_radians().sin_cos() } else { (0.0, 1.0) };
    let u = [ux * cos - uy * sin, ux * sin + uy * cos];
    // The box's projection span along the direction: its sides are turned by the
    // part's rotation whether the gradient turns with it or not.
    let (bs, bc) = part.rot.to_radians().sin_cos();
    let span = (w * (u[0] * bc + u[1] * bs)).abs() + (h * (u[1] * bc - u[0] * bs)).abs();
    let c = [w / 2.0, h / 2.0];
    ([c[0] - u[0] * span / 2.0, c[1] - u[1] * span / 2.0], [c[0] + u[0] * span / 2.0, c[1] + u[1] * span / 2.0], u)
}

/// Clips polygon `poly` to half-plane `x*nx + y*ny >= d` (Sutherland-Hodgman).
fn clip_half_plane(poly: &[[f32; 2]], nx: f32, ny: f32, d: f32) -> Vec<[f32; 2]> {
    if poly.len() < 3 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(poly.len() + 2);
    let mut a = *poly.last().unwrap();
    let mut da = a[0] * nx + a[1] * ny - d;
    for &b in poly {
        let db = b[0] * nx + b[1] * ny - d;
        if da >= 0.0 {
            if db >= 0.0 {
                out.push(b);
            } else {
                let t = da / (da - db);
                out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        } else if db >= 0.0 {
            let t = da / (da - db);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            out.push(b);
        }
        a = b;
        da = db;
    }
    out
}

/// Slices a closed contour into `steps` gradient bands across the part's `w`×`h` box,
/// for the screen (the PDF writes a real gradient instead).
pub fn gradient_strips(
    part: &ShapePart,
    pts: &[[f32; 2]],
    grad: &LinearGradient,
    w: f32,
    h: f32,
    steps: usize,
) -> Vec<(Vec<[f32; 2]>, u32)> {
    if pts.len() < 3 || grad.stops.is_empty() {
        return Vec::new();
    }
    let (start, end, [ux, uy]) = gradient_vector(part, grad, w, h);
    let (lo, hi) = (start[0] * ux + start[1] * uy, end[0] * ux + end[1] * uy);
    let span = hi - lo;
    if span < 1e-4 {
        return vec![(pts.to_vec(), sample_gradient(grad, 0.5))];
    }
    let n = steps.clamp(4, 48);
    let solid = grad.stops.iter().all(|s| s.1 & 0xFF == 0xFF);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t0 = i as f32 / n as f32;
        let t1 = (i + 1) as f32 / n as f32;
        let d0 = lo + span * t0 - 0.15;
        // (What the next covers can go well under it, so nothing shows through between them.)
        let d1 = lo + span * t1 + if solid { 1.0 } else { 0.15 };
        let mut strip = clip_half_plane(pts, ux, uy, d0);
        if strip.len() < 3 {
            continue;
        }
        strip = clip_half_plane(&strip, -ux, -uy, -d1);
        if strip.len() >= 3 {
            out.push((strip, sample_gradient(grad, (t0 + t1) * 0.5)));
        }
    }
    out
}

/// The bands of a gradient that goes outwards in a part's `w`×`h` box: rings, each filled even-odd.
fn outward_bands(part: &ShapePart, filled: &[&Contour], path: GradientPath, grad: &LinearGradient, w: f32, h: f32) -> Vec<(Vec<Vec<[f32; 2]>>, u32)> {
    const BANDS: usize = 64;
    let (sin, cos) = part.rot.to_radians().sin_cos();
    // A point of the unturned box, turned with the part.
    let turned = |[x, y]: [f32; 2]| {
        let (x, y) = (x - w / 2.0, y - h / 2.0);
        let (x, y) = (if part.flip_h { -x } else { x }, if part.flip_v { -y } else { y });
        [w / 2.0 + x * cos - y * sin, h / 2.0 + x * sin + y * cos]
    };
    // What's inside a share of the way out.
    let inside = |t: f32| -> Vec<Vec<[f32; 2]>> {
        let around: Vec<[f32; 2]> = match path {
            GradientPath::Circle => (0..72).map(|i| (i as f32 * 5.0).to_radians().sin_cos()).map(|(s, c)| [w / 2.0 + c * t * w.hypot(h) / 2.0, h / 2.0 + s * t * w.hypot(h) / 2.0]).collect(),
            GradientPath::Box([fx, fy]) => [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]].map(|[x, y]| [fx * w + (x - fx * w) * t, fy * h + (y - fy * h) * t]).into(),
            GradientPath::Shape([fx, fy]) => {
                let [cx, cy] = turned([fx * w, fy * h]);
                return filled.iter().map(|c| c.points.iter().map(|[x, y]| [cx + (x - cx) * t, cy + (y - cy) * t]).collect()).collect();
            }
        };
        let around: Vec<[f32; 2]> = around.into_iter().map(turned).collect();
        let area: f32 = (0..around.len()).map(|i| (around[i], around[(i + 1) % around.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
        let cut = |c: &&Contour| {
            (0..around.len()).fold(c.points.clone(), |pts, i| {
                let (a, b) = (around[i], around[(i + 1) % around.len()]);
                let (nx, ny) = ((a[1] - b[1]) * area.signum(), (b[0] - a[0]) * area.signum());
                clip_half_plane(&pts, nx, ny, a[0] * nx + a[1] * ny)
            })
        };
        filled.iter().map(cut).filter(|c| c.len() >= 3).collect()
    };
    // (Each goes a little under the next one in, or all the way if that covers it.)
    let solid = grad.stops.iter().all(|s| s.1 & 0xFF == 0xFF);
    let under = 0.3 / w.min(h).max(1.0);
    (0..BANDS)
        .rev()
        .map(|i| {
            let mut ring = if i == BANDS - 1 { filled.iter().map(|c| c.points.clone()).collect() } else { inside((i + 1) as f32 / BANDS as f32) };
            if i > 0 && !solid {
                ring.extend(inside((i as f32 / BANDS as f32 - under).max(0.001)));
            }
            (ring, sample_gradient(grad, (i as f32 + 0.5) / BANDS as f32))
        })
        .collect()
}

/// The bands of a gradient fill of one path, each of its outlines cut to the band and filled
/// together (even-odd) in the band's colour. The gradient runs across the part's `w`×`h` box.
pub fn compound_strips(part: &ShapePart, contours: &[Contour], grad: &LinearGradient, w: f32, h: f32) -> Vec<(Vec<Vec<[f32; 2]>>, u32)> {
    let filled: Vec<&Contour> = contours.iter().filter(|c| c.fill && c.points.len() >= 3).collect();
    if let Some(path) = part.effects.gradient_path {
        return outward_bands(part, &filled, path, grad, w, h);
    }
    let (start, end, [ux, uy]) = gradient_vector(part, grad, w, h);
    let along = |p: &[f32; 2]| p[0] * ux + p[1] * uy;
    let ends = |c: &[&Contour]| c.iter().flat_map(|c| &c.points).map(along).fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), d| (lo.min(d), hi.max(d)));
    let (from, to) = ends(&filled);
    let (lo, hi) = (along(&start), along(&end));
    let span = (hi - lo).max(1e-4);
    const BANDS: i32 = 64;
    let band = |d: f32| (((d - lo) / span * BANDS as f32).floor() as i32).clamp(0, BANDS - 1);
    if filled.is_empty() {
        return Vec::new();
    }
    (band(from)..=band(to))
        .map(|i| {
            // (The first and last go on past the ends; each goes a little under the next.)
            let d0 = if i == 0 { f32::MIN / 4.0 } else { lo + span * i as f32 / BANDS as f32 };
            let d1 = if i == BANDS - 1 { f32::MAX / 4.0 } else { lo + span * (i + 1) as f32 / BANDS as f32 + 0.3 };
            let cut = filled.iter().map(|c| clip_half_plane(&clip_half_plane(&c.points, ux, uy, d0), -ux, -uy, -d1)).filter(|c| c.len() >= 3).collect();
            (cut, sample_gradient(grad, (i as f32 + 0.5) / BANDS as f32))
        })
        .collect()
}

/// A line `d` to the left of one through `pts` (y down; to the right if it's negative), with rounded
/// or else cut corners where it goes around them.
pub fn offset_line(pts: &[[f32; 2]], closed: bool, d: f32, round: bool) -> Vec<[f32; 2]> {
    let mut p: Vec<[f32; 2]> = Vec::with_capacity(pts.len());
    for q in pts {
        if p.last().is_none_or(|l| (l[0] - q[0]).hypot(l[1] - q[1]) > 1e-3) {
            p.push(*q);
        }
    }
    if closed && p.len() > 2 && (p[0][0] - p[p.len() - 1][0]).hypot(p[0][1] - p[p.len() - 1][1]) <= 1e-3 {
        p.pop();
    }
    let n = p.len();
    if n < 2 {
        return p;
    }
    // Each edge's length and normal.
    let edges: Vec<(f32, [f32; 2])> = (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dy).max(1e-6);
            (len, [dy / len, -dx / len])
        })
        .collect();
    let mut out = Vec::with_capacity(n + 8);
    for (i, &[x, y]) in p.iter().enumerate() {
        let at = |[nx, ny]: [f32; 2], d: f32| [x + nx * d, y + ny * d];
        let (l0, a) = edges[(i + n - 1) % n];
        let (l1, b) = edges[i];
        if !closed && i == 0 {
            out.push(at(b, d));
            continue;
        }
        if !closed && i == n - 1 {
            out.push(at(a, d));
            continue;
        }
        let (dot, cross) = (a[0] * b[0] + a[1] * b[1], a[0] * b[1] - a[1] * b[0]);
        let turn = cross.atan2(dot);
        let around = turn * d > 0.0;
        // Where the two sides' lines meet, if that's along both.
        if dot > 0.9 || !around && dot > -0.95 && (d * (turn / 2.0).tan()).abs() < l0.min(l1) {
            out.push(at([a[0] + b[0], a[1] + b[1]], d / (1.0 + dot)));
            continue;
        }
        let steps = if around && round { (turn.abs() / 0.3).ceil() as usize } else { 1 };
        out.extend((0..=steps).map(|k| {
            let (s, c) = (turn * k as f32 / steps as f32).sin_cos();
            at([a[0] * c - a[1] * s, a[0] * s + a[1] * c], d)
        }));
    }
    out
}

/// Subdivides a polyline according to `dash` into stroked sub-polylines.
pub fn dash_polyline(
    pts: &[[f32; 2]],
    closed: bool,
    dash: LineDash,
    line_w: f32,
) -> Vec<Vec<[f32; 2]>> {
    match dash_pattern(dash) {
        [] => vec![pts.to_vec()],
        pattern => dash_by(pts, closed, pattern, line_w.max(0.75)),
    }
}

/// The dashes and gaps of `dash` in turn, in line widths (measured in Word).
pub fn dash_pattern(dash: LineDash) -> &'static [f32] {
    match dash {
        LineDash::Solid => &[],
        LineDash::Dot => &[1.0, 3.0],
        LineDash::Dash => &[4.0, 3.0],
        LineDash::DashDot => &[4.0, 3.0, 1.0, 3.0],
        LineDash::LongDash => &[8.0, 3.0],
        LineDash::LongDashDot => &[8.0, 3.0, 1.0, 3.0],
        LineDash::LongDashDotDot => &[8.0, 3.0, 1.0, 3.0, 1.0, 3.0],
        LineDash::SysDot => &[1.0, 1.0],
        LineDash::SysDash => &[3.0, 1.0],
        LineDash::SysDashDot => &[3.0, 1.0, 1.0, 1.0],
        LineDash::SysDashDotDot => &[3.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    }
}

/// The dashes of an outline with `effects`; `None` where it's solid.
pub fn outline_dashes(pts: &[[f32; 2]], closed: bool, effects: &ShapeEffects, line_w: f32) -> Option<Vec<Vec<[f32; 2]>>> {
    let around = box_corners(pts, closed);
    let pts = around.as_ref().map_or(pts, |a| &a[..]);
    match &effects.dashes {
        Some(own) => Some(dash_by(pts, closed, own, line_w)),
        None => (effects.line_dash != LineDash::Solid).then(|| dash_polyline(pts, closed, effects.line_dash, line_w)),
    }
}

/// The presets of DrawingML whose corners Word never rounds, though the file asks for it (measured
/// in Word with every preset).
const MITRED: [&str; 31] = [
    "bentUpArrow", "chevron", "cube", "downArrow", "ellipseRibbon", "ellipseRibbon2", "leftArrowCallout", "leftRightArrowCallout",
    "leftUpArrow", "mathEqual", "mathMinus", "mathMultiply", "mathNotEqual", "mathPlus", "moon", "notchedRightArrow", "plus",
    "quadArrowCallout", "rightArrow", "star10", "star12", "star16", "star24", "star32", "star4", "star5", "star8",
    "stripedRightArrow", "upArrow", "upDownArrow", "upDownArrowCallout",
];

/// The pen of a part's outline.
pub fn part_pen(part: &ShapePart) -> LinePen {
    let pen = part.effects.pen;
    let mitred = !pen.old && pen.join == PenEnd::Round && matches!(&part.geom, Geom::Preset(n, _) if MITRED.contains(&&**n));
    LinePen { join: if mitred { PenEnd::Sharp } else { pen.join }, ..pen }
}

/// How an outline's pen is drawn: its ends, corners and dashes in points (all measured in Word).
pub fn outline_pen(pen: LinePen, closed: bool, dashes: &[f32], line_w: f32) -> (PenEnd, PenEnd, Vec<f32>) {
    let cap = match pen.cap {
        _ if dashes.is_empty() && closed && pen.old => PenEnd::Round,
        PenEnd::Sharp if closed && !dashes.is_empty() => PenEnd::Flat,
        cap => cap,
    };
    // The ends that stick out are part of the dash.
    let out = if cap == PenEnd::Flat { 0.0 } else { 1.0 };
    let dashes = dashes.iter().enumerate().map(|(i, d)| if i % 2 == 0 { (d - out).max(0.0) } else { d + out } * line_w).collect();
    (cap, pen.join, dashes)
}

/// The corners of an upright box as Word draws it, dashes and all: from the bottom left along the
/// bottom (measured in Word).
pub fn box_corners(pts: &[[f32; 2]], closed: bool) -> Option<[[f32; 2]; 4]> {
    let square = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.01 || (a[1] - b[1]).abs() < 0.01;
    if closed
        && let [a, b, c, d] = *pts
        && square(a, b) && square(b, c) && square(c, d) && square(d, a)
    {
        let (l, r) = (a[0].min(c[0]), a[0].max(c[0]));
        let (t, b) = (a[1].min(c[1]), a[1].max(c[1]));
        return Some([[l, b], [r, b], [r, t], [l, t]]);
    }
    None
}

/// The outline of a picture in `(x, y, w, h)`, turned with it, and whether its lines are closed.
pub fn picture_outline(adjust: &ImageAdjust, x: f32, y: f32, w: f32, h: f32) -> Option<(PictureOutline, Vec<Vec<[f32; 2]>>, bool)> {
    let o = adjust.outline?;
    let out = o.width / 2.0;
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (sin, cos) = adjust.rot.to_radians().sin_cos();
    let turn = |p: [f32; 2]| {
        let (dx, dy) = (p[0] - cx, p[1] - cy);
        [cx + dx * cos - dy * sin, cy + dx * sin + dy * cos]
    };
    // (A shape is mirrored with its picture.)
    let place = |p: [f32; 2]| [x + if adjust.flip_h { w - p[0] } else { p[0] }, y + if adjust.flip_v { h - p[1] } else { p[1] }];
    if let Some(shape) = &adjust.shape {
        let around = grown(shape_contours(shape, w, h), out);
        let line = |c: &Contour| dash_polyline(&c.points.iter().map(|p| turn(place(*p))).collect::<Vec<_>>(), c.closed, o.dash, o.width);
        let closed = o.dash == LineDash::Solid && around.iter().all(|c| c.closed);
        return Some((o, around.iter().filter(|c| c.stroke && c.points.len() > 1).flat_map(line).collect(), closed));
    }
    let (l, t, r, b) = (x - out, y - out, x + w + out, y + h + out);
    let around = [[l, b], [r, b], [r, t], [l, t]].map(turn);
    let lines = dash_polyline(&around, true, o.dash, o.width);
    Some((o, lines, o.dash == LineDash::Solid))
}

/// The outlines of the unturned shape `geom` of `w` by `h`.
fn shape_contours(geom: &Geom, w: f32, h: f32) -> Vec<Contour> {
    geom_paths(geom, w, h).into_iter().flatten().collect()
}

/// `contours` moved `by` away from what they fill, their corners kept sharp; those of a shape with
/// lines inside it stay (measured in Word).
fn grown(mut contours: Vec<Contour>, by: f32) -> Vec<Contour> {
    if contours.iter().any(|c| !c.closed || !c.fill) {
        return contours;
    }
    let area = |c: &Contour| (0..c.points.len()).map(|i| {
        let ([ax, ay], [bx, by]) = (c.points[i], c.points[(i + 1) % c.points.len()]);
        ax * by - bx * ay
    }).sum::<f32>();
    // Holes go around the other way, so they shrink.
    let widest = contours.iter().map(area).max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.0);
    let by = by.copysign(widest);
    for c in &mut contours {
        c.curves.clear();
        c.points.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-3);
        if c.points.len() > 1 && (c.points[0][0] - c.points[c.points.len() - 1][0]).hypot(c.points[0][1] - c.points[c.points.len() - 1][1]) < 1e-3 {
            c.points.pop();
        }
        let n = c.points.len();
        let normal = |i: usize| {
            let ([ax, ay], [bx, by]) = (c.points[i % n], c.points[(i + 1) % n]);
            let len = (bx - ax).hypot(by - ay).max(1e-6);
            [(by - ay) / len, (ax - bx) / len]
        };
        let moved = (0..n).map(|i| {
            let ([ax, ay], [bx, bby], p) = (normal(i + n - 1), normal(i), c.points[i]);
            let k = by / (1.0 + ax * bx + ay * bby).max(0.02);
            [p[0] + (ax + bx) * k, p[1] + (ay + bby) * k]
        }).collect();
        c.points = moved;
    }
    contours
}

/// The outlines a picture in `(x, y, w, h)` is cut to, before it's turned and mirrored.
pub fn picture_clip(adjust: &ImageAdjust, x: f32, y: f32, w: f32, h: f32) -> Option<Vec<Vec<[f32; 2]>>> {
    let contours = shape_contours(adjust.shape.as_ref()?, w, h);
    Some(contours.into_iter().filter(|c| c.fill && c.points.len() > 2).map(|c| c.points.iter().map(|p| [x + p[0], y + p[1]]).collect()).collect())
}

/// The filled contours a picture of `w` by `h` is cut to, with their Bézier curves, before turning.
pub fn picture_clip_contours(adjust: &ImageAdjust, w: f32, h: f32) -> Option<Vec<Contour>> {
    let contours = shape_contours(adjust.shape.as_ref()?, w, h);
    Some(contours.into_iter().filter(|c| c.fill && c.points.len() > 2).collect())
}

/// The shadow of a picture of `w` by `h` that's cut to a shape: what a part casts that is the
/// picture with its line, and is as see-through.
pub fn picture_shadow(adjust: &ImageAdjust, w: f32, h: f32) -> Option<ShapePart> {
    let (shape, shadow) = (adjust.shape.as_ref()?, adjust.shadow?);
    let contours = grown(shape_contours(shape, w, h), adjust.outline.map_or(0.0, |o| o.width));
    let mut d = String::new();
    for c in contours.iter().filter(|c| c.fill && c.points.len() > 2) {
        for (i, p) in c.points.iter().enumerate() {
            d += &format!("{}{} {} ", if i == 0 { 'M' } else { 'L' }, p[0], p[1]);
        }
        d.push_str("Z ");
    }
    let alpha = (shadow.color & 0xFF) as f32 * (1.0 - adjust.transparency.clamp(0.0, 1.0));
    let shadow = ShapeShadow { color: (shadow.color & !0xFF) | alpha.round() as u32, ..shadow };
    Some(ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: adjust.rot,
        flip_h: adjust.flip_h,
        flip_v: adjust.flip_v,
        geom: Geom::Paths(vec![(w, h, d.into(), true, false)]),
        fill: Some(0xFF),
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
        effects: ShapeEffects { shadow: Some(shadow), ..Default::default() },
    })
}

/// The `w` by `h` RGBA pixels of a picture cut to its shape, or of the layer of its effects that
/// `adjust` is.
pub fn picture_pixels(adjust: &ImageAdjust, w: u32, h: u32, mut px: Vec<u8>) -> (u32, u32, Vec<u8>) {
    if let Some(fill) = &adjust.background {
        let [dx, dy, start] = fill.direction;
        for (i, pixel) in px.chunks_exact_mut(4).enumerate() {
            if pixel[3] == 255 { continue; }
            let x = (i as u32 % w) as f32 + 0.5;
            let y = (i as u32 / w) as f32 + 0.5;
            let back = sample_stops(fill.stops(), start + dx * x / w as f32 + dy * y / h as f32).to_be_bytes();
            let front = pixel[3] as f32;
            let under = (255.0 - front) * back[3] as f32 / 255.0;
            if under > 0.0 {
                for c in 0..3 {
                    pixel[c] = ((front * pixel[c] as f32 + under * back[c] as f32) / (front + under)).round() as u8;
                }
                pixel[3] = (front + under).round() as u8;
            }
        }
    }
    let (w, h, px) = cut_picture(adjust, w, h, px);
    crate::picture::layer_pixels(adjust, w, h, px)
}

/// Cuts the `w` by `h` RGBA pixels of a picture to its shape, enlarging a small one for a smooth edge.
pub fn cut_picture(adjust: &ImageAdjust, w: u32, h: u32, px: Vec<u8>) -> (u32, u32, Vec<u8>) {
    let (Some((ratio, crop)), true) = (adjust.cut, w > 0 && h > 0) else { return (w, h, px) };
    let n = (800 / w.max(h)).clamp(1, 64);
    let (cols, rows) = (w * n, h * n);
    // The shape in the pixels of the whole picture.
    let (bw, bh) = (ratio * 100.0, 100.0);
    let (fx, fy, fw, fh) = Image::uncropped(crop, 0.0, 0.0, bw, bh);
    let (kx, ky) = (cols as f32 / fw, rows as f32 / fh);
    let clip = picture_clip(adjust, -fx, -fy, bw, bh).unwrap_or_default();
    const SUB: usize = 4;
    let mut out = Vec::with_capacity((cols * rows * 4) as usize);
    let mut cover = vec![0.0f32; cols as usize];
    let mut hits: Vec<(f32, i32)> = Vec::new();
    for row in 0..rows as usize {
        cover.fill(0.0);
        for s in 0..SUB {
            let y = (row as f32 + (s as f32 + 0.5) / SUB as f32) / ky;
            hits.clear();
            for c in &clip {
                for (i, &[ax, ay]) in c.iter().enumerate() {
                    let [bx, by] = c[(i + 1) % c.len()];
                    if (ay > y) != (by > y) {
                        hits.push(((ax + (y - ay) / (by - ay) * (bx - ax)) * kx, if by > ay { 1 } else { -1 }));
                    }
                }
            }
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut wound = 0;
            for pair in hits.windows(2) {
                wound += pair[0].1;
                let (x0, x1) = (pair[0].0.max(0.0), pair[1].0.min(cols as f32));
                if wound != 0 && x1 > x0 {
                    for (x, v) in cover.iter_mut().enumerate().take(x1.ceil() as usize).skip(x0 as usize) {
                        *v += (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0) / SUB as f32;
                    }
                }
            }
        }
        for (x, v) in cover.iter().enumerate() {
            let at = ((row as u32 / n * w + x as u32 / n) * 4) as usize;
            out.extend_from_slice(&px[at..at + 3]);
            out.push((px[at + 3] as f32 * v.min(1.0)).round() as u8);
        }
    }
    (cols, rows, out)
}

/// Cuts a polyline into the dashes of `pattern`: dashes and gaps in turn, in units of `w`.
fn dash_by(pts: &[[f32; 2]], closed: bool, pattern: &[f32], w: f32) -> Vec<Vec<[f32; 2]>> {
    if pts.len() < 2 || pattern.iter().sum::<f32>() * w < 0.01 {
        return vec![pts.to_vec()];
    }
    let n_segs = if closed { pts.len() } else { pts.len() - 1 };
    let mut out = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let mut pi = 0usize;
    let mut rem = pattern[0] * w;
    let mut drawing = true;
    for s in 0..n_segs {
        let a = pts[s];
        let b = pts[(s + 1) % pts.len()];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let seg_len = dx.hypot(dy);
        if seg_len < 1e-4 {
            continue;
        }
        let mut pos = 0.0f32;
        while pos < seg_len - 1e-4 && out.len() < 4000 {
            let take = rem.min(seg_len - pos);
            let t0 = pos / seg_len;
            let t1 = (pos + take) / seg_len;
            let p0 = [a[0] + dx * t0, a[1] + dy * t0];
            let p1 = [a[0] + dx * t1, a[1] + dy * t1];
            if drawing {
                if cur.is_empty() {
                    cur.push(p0);
                }
                cur.push(p1);
            }
            pos += take;
            rem -= take;
            if rem <= 1e-4 {
                if drawing && cur.len() >= 2 {
                    out.push(std::mem::take(&mut cur));
                }
                pi = (pi + 1) % pattern.len();
                rem = pattern[pi] * w;
                drawing = pi % 2 == 0;
            }
        }
    }
    if drawing && cur.len() >= 2 {
        out.push(cur);
    }
    out
}

/// The heads of an open line with arrows of medium size, see [`arrowed`].
pub fn arrow_heads(pts: &[[f32; 2]], line_w: f32, head: ArrowEnd, tail: ArrowEnd) -> Vec<Contour> {
    arrowed(pts, line_w, 1.0, &ShapeEffects { head_end: head, tail_end: tail, ..Default::default() }, false).1
}

/// What's left of an open line under its arrow heads, `head` at its start and `tail` at its end, and
/// their shapes. Heads are 2, 3 or 5 times as long and wide as the line, which counts as at least
/// 2pt wide (`pt` is the length of a point; all measured in Word).
pub fn arrowed(pts: &[[f32; 2]], line_w: f32, pt: f32, effects: &ShapeEffects, mirrored: bool) -> (Vec<[f32; 2]>, Vec<Contour>) {
    let mut line = pts.to_vec();
    let mut heads = Vec::new();
    for (kind, size) in [(effects.tail_end, effects.tail_size), (effects.head_end, effects.head_size)] {
        line.reverse();
        if let Some((cut, points, curves)) = arrow_head(&line, line_w, line_w.max(2.0 * pt), kind, size, mirrored) {
            heads.push(Contour { points, curves, closed: true, fill: true, stroke: false, fill_mod: FillMod::Norm });
            // (A longer head than the line leaves nothing of it.)
            let mut left = cut;
            while let [a, b, ..] = line[..] {
                let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                if len > left {
                    line[0] = [a[0] + (b[0] - a[0]) * left / len, a[1] + (b[1] - a[1]) * left / len];
                    break;
                }
                left -= len;
                line.remove(0);
            }
        }
    }
    heads.reverse();
    (line, heads)
}

/// The head at the start of a line as Word draws it (measured in Word), and how much of the line it takes the place of.
fn arrow_head(line: &[[f32; 2]], line_w: f32, unit: f32, kind: ArrowEnd, size: ArrowSize, mirrored: bool) -> Option<(f32, Vec<[f32; 2]>, Vec<Curve>)> {
    let tip = *line.first()?;
    let from = line.iter().find(|p| (p[0] - tip[0]).hypot(p[1] - tip[1]) > 1e-4)?;
    let d = (from[0] - tip[0]).hypot(from[1] - tip[1]);
    let (ux, uy) = ((from[0] - tip[0]) / d, (from[1] - tip[1]) / d);
    // Word reflects the outline with a DrawingML line flipped one way, so it starts on the other side. It
    // doesn't with lines of DOC files (five in one real document).
    let at = |x: f32, y: f32| {
        let y = if mirrored { -y } else { y };
        [tip[0] + ux * x - uy * y, tip[1] + uy * x + ux * y]
    };
    let of = |size: u8, [small, medium, large]: [f32; 3]| unit * [small, medium, large][size.min(2) as usize];
    let (len, half) = (of(size.len, [2.0, 3.0, 5.0]), of(size.width, [1.0, 1.5, 2.5]));
    let mut points = Vec::new();
    let mut curves = Vec::new();
    // Quarters around `(x, y)`, from `[cx, cy]` away from it on to `[dx, dy]` and so on.
    let mut round = |points: &mut Vec<_>, x: f32, y: f32, mut from: [f32; 2], mut to: [f32; 2], quarters: usize| {
        let k = 4.0 / 3.0 * (std::f32::consts::FRAC_PI_8).tan();
        for _ in 0..quarters {
            let on = |f: f32, t: f32| at(x + from[0] * f + to[0] * t, y + from[1] * f + to[1] * t);
            curve_to(points, &mut curves, [on(1.0, k), on(k, 1.0), on(0.0, 1.0)], 6);
            (from, to) = (to, from.map(|v| -v));
        }
    };
    let cut = match kind {
        ArrowEnd::None => return None,
        ArrowEnd::Triangle => {
            points.extend([at(len, half), tip, at(len, -half)]);
            len - unit / 2.0
        }
        ArrowEnd::Stealth => {
            let notch = len - unit * [1.0, 1.0, 2.0][size.len.min(2) as usize];
            points.extend([at(notch, 0.0), at(len, half), tip, at(len, -half)]);
            notch
        }
        // Two strokes as wide as the line, with round ends, whose outer edges meet at the tip. Their
        // inner edges go on past each other to where the strokes start.
        ArrowEnd::Open => {
            let (len, half) = (of(size.len, [2.0, 3.0, 4.5]), of(size.width, [1.25, 1.75, 2.5]));
            let (sin, cos) = half.atan2(len).sin_cos();
            let r = line_w / 2.0;
            let apex = r / sin;
            points.extend([at(apex + len - r * sin, half + r * cos), tip, at(apex + len - r * sin, -half - r * cos)]);
            round(&mut points, apex + len, -half, [-r * sin, -r * cos], [r * cos, -r * sin], 2);
            points.extend([at(apex + r * sin, r * cos), at(apex + r * sin, -r * cos), at(apex + len + r * sin, half - r * cos)]);
            round(&mut points, apex + len, half, [r * sin, -r * cos], [r * cos, r * sin], 2);
            apex
        }
        // Around the end of the line.
        ArrowEnd::Diamond => {
            points.extend([at(0.0, half), at(-len / 2.0, 0.0), at(0.0, -half), at(len / 2.0, 0.0)]);
            0.0
        }
        ArrowEnd::Oval => {
            points.push(at(0.0, half));
            round(&mut points, 0.0, 0.0, [0.0, half], [-len / 2.0, 0.0], 4);
            0.0
        }
    };
    Some((cut, points, curves))
}

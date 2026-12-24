//! Surface charts (`c:surfaceChart`, `c:surface3DChart`): a sheet over the categories and series,
//! coloured by its height and seen by an eye (all measured in Word).

use super::*;

/// How bright what no light falls on is, and how much brighter what faces the light.
const LIGHT: [f32; 2] = [0.398, 0.74];
/// How white its highlight is, and how small.
const SHINE: [f32; 2] = [0.223, 28.5];
/// How far the box keeps from the edges of its room, of that room's width and height.
const INSET: [f32; 2] = [0.014, 0.0131];

/// What a surface's heights are shown as.
pub(super) struct Bands<'a> {
    min: f64,
    max: f64,
    ticks: Vec<f64>,
    /// Their colours, and their own `c:spPr`.
    fills: Vec<(u32, Option<&'a El>)>,
    /// Their gradients, which go from the first series to the last.
    shades: Vec<Vec<(f32, u32)>>,
    /// Their names, from `from` to `to`.
    names: Vec<String>,
    /// Only the lines around the bands are drawn.
    wire: bool,
}

/// How a surface is seen: its turns to the side and forwards, and the box's height and depth against
/// its width, where `room` is `[w, h]`.
fn view(chart: &El, flat: bool, ncat: usize, nser: usize, room: [f32; 2]) -> ([f32; 2], f32, [f32; 3]) {
    let num = |k: &str| val(chart.child("c:view3D")?, k)?.trim_end_matches('%').parse::<f32>().ok();
    let turns = [num("c:rotY").unwrap_or(0.0), num("c:rotX").unwrap_or(if flat { 90.0 } else { 0.0 })];
    let slots = ncat as f32;
    let high = num("c:hPercent").map_or(room[1] / room[0], |v| v / 100.0) * ((ncat + nser).saturating_sub(1) / 2).max(1) as f32 / slots;
    let deep = nser as f32 / slots * num("c:depthPercent").unwrap_or(100.0) / 100.0;
    (turns, num("c:perspective").unwrap_or(if flat { 0.0 } else { 30.0 }), [1.0, high, deep])
}

fn eye(chart: &El, flat: bool, [ncat, nser]: [usize; 2], [x, y, w, h]: [f32; 4]) -> Eye {
    let (turns, wide, size) = view(chart, flat, ncat, nser, [w, h]);
    let [dx, dy] = [w * INSET[0], h * INSET[1]];
    // (The eye's distance goes by the room here, not by the chart.)
    Eye::looking(turns, wide, size, [x + dx, y + dy, w - 2.0 * dx, h - 2.0 * dy], h)
}

impl<'a> Bands<'a> {
    /// `room` is about what's left for the box.
    pub(super) fn of(chart: &El, group: &'a El, ax: Option<&El>, series: &[Series], accents: &[u32; 6], (face, code): (Face, Option<&str>), room: [f32; 4], color: ColorFn) -> Bands<'a> {
        let flat = group.name == "c:surfaceChart";
        let vals = || series.iter().flat_map(|s| s.vals.iter().flatten().copied());
        let (lo, hi) = vals().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let (lo, hi) = match () {
            _ if lo < hi => (lo, hi),
            _ if lo == hi && lo != 0.0 => (lo.min(0.0), hi.max(0.0)),
            _ => (0.0, 1.0),
        };
        // The further it leans forwards, the fewer values fit on its axis, but there may always be four.
        let eye = eye(chart, flat, grid_of(series), room);
        let [a, b] = [0.0, 1.0].map(|y| eye.values(y));
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        let leaning = eye.turns[1].0;
        let above = eye.turns[0].0 == 0.0 && leaning > 0.9999;
        let long = if above { room[3] * 0.6 } else { long };
        let fit = (long / (line_h(face) * 1.18) - if above { 0.0 } else { leaning * leaning }).floor().clamp(4.0, 10.0) as usize;
        let (min, max, step) = axis_scale(lo, hi, ax, fit, 0.0);
        let ticks: Vec<f64> = (0..50).map(|i| min + i as f64 * step).take_while(|v| *v <= max + step * 1e-6).collect();
        let n = ticks.len().saturating_sub(1).max(1);
        // From five bands on their own colours are darker.
        let dark = if n > 4 { 0.877 } else { 1.0 };
        let own = |i: usize| group.child("c:bandFmts")?.children_named("c:bandFmt").find(|b| val(b, "c:idx").and_then(|v| v.parse().ok()) == Some(i))?.child("c:spPr");
        // (One more for what's level with the top.)
        let shades = (0..=n)
            .map(|i| own(i).and_then(|p| p.child("a:gradFill")).and_then(|g| super::super::read::dml_gradient(g, color).0).map_or(Vec::new(), |g| g.stops))
            .collect();
        let fills = (0..=n)
            .map(|i| {
                let sp = own(i).filter(|p| p.child("a:solidFill").is_some() || p.child("a:gradFill").is_some());
                let solid = sp.and_then(|p| p.child("a:solidFill")).and_then(color);
                let shaded = || super::super::read::dml_gradient(sp?.child("a:gradFill")?, color).0?.stops.last().map(|s| s.1);
                (solid.or_else(shaded).unwrap_or_else(|| lit(auto_color(accents, i, n), dark)), sp)
            })
            .collect();
        let names = ticks.windows(2).map(|t| format!("{}-{}", fmt_num_fmt(t[0], step, code), fmt_num_fmt(t[1], step, code))).collect();
        Bands { min, max, ticks, fills, shades, names, wire: val(group, "c:wireframe").map_or(group.child("c:wireframe").is_some(), |v| v == "1" || v == "true") }
    }

    /// The legend's entries, from the lowest.
    pub(super) fn entries(&self) -> Vec<(String, u32, LegendKey<'a>)> {
        let entry = |(i, name): (usize, &String)| {
            let (c, sp) = self.fills[i];
            (name.clone(), c, LegendKey::Swatch { hollow: self.wire, outline: self.wire.then_some((c, 0.75, LineDash::Solid)), sp: sp.filter(|_| !self.wire) })
        };
        self.names.iter().enumerate().map(entry).collect()
    }

    fn up(&self, v: f64) -> f32 {
        ((v - self.min) / (self.max - self.min).max(1e-12)) as f32
    }
}

/// How many categories and series there are.
fn grid_of(series: &[Series]) -> [usize; 2] {
    [series.iter().map(|s| s.vals.len().max(s.cats.len())).max().unwrap_or(0).max(1), series.len().max(1)]
}

/// An axis: its element, its line, and its labels' face and colour.
pub(super) struct Axis<'a> {
    pub ax: Option<&'a El>,
    pub line: Option<(u32, f32)>,
    pub face: Face<'a>,
    pub ink: u32,
}

impl Axis<'_> {
    fn labelled(&self) -> bool {
        self.ax.is_none_or(|a| val(a, "c:delete").is_none_or(|v| v != "1") && val(a, "c:tickLblPos").is_none_or(|v| v != "none"))
    }

    /// Draws its line through `on`, with ticks going `out`.
    fn draw(&self, cv: &mut Canvas, on: &[[f32; 2]], out: [f32; 2], auto: &str) {
        let (Some((c, lw)), [a, .., b]) = (self.line, on) else { return };
        cv.line(a[0], a[1], b[0], b[1], c, lw);
        let len = self.face.size * 0.318;
        let (inside, outside) = match self.ax.and_then(|a| val(a, "c:majorTickMark")).as_deref().unwrap_or(auto) {
            "out" => (0.0, len),
            "in" => (len, 0.0),
            "cross" => (len, len),
            _ => return,
        };
        for [x, y] in on {
            cv.line(x - inside * out[0], y - inside * out[1], x + outside * out[0], y + outside * out[1], c, lw);
        }
    }

    /// The width its names wrap at below it, `on` which they are.
    fn slot(&self, on: &[[f32; 2]]) -> f32 {
        match on {
            [a, .., b] => (b[0] - a[0]).abs() / on.len() as f32,
            _ => f32::MAX,
        }
    }

    /// Names the places `on` it, which are `out` from the box, below it or beside it.
    fn name(&self, cv: &mut Canvas, names: &[String], on: &[[f32; 2]], out: [f32; 2]) {
        let (size, tall, slot) = (self.face.size, line_h(self.face), self.slot(on));
        let ([first, .., last], n) = (on, on.len()) else { return };
        // Names beside it are left out if there isn't a line for each.
        let word = names.iter().flat_map(|n| n.split_whitespace()).map(|w| text_w(w, self.face)).fold(0.0, f32::max);
        let auto = if out[0] == 0.0 { (word / slot).ceil() as usize } else { 1 + ((last[1] - first[1]).abs() < tall * 1.01 * n as f32) as usize };
        let own = self.ax.and_then(|a| val(a, "c:tickLblSkip")).and_then(|v| v.parse::<usize>().ok());
        // The one that's furthest out is nearer to its tick.
        let furthest = if (last[0] - first[0]) * out[0] > 0.0 { n - 1 } else { 0 };
        for (i, (name, [x, y])) in names.iter().zip(on).enumerate().step_by(own.unwrap_or(auto).max(1)) {
            let gap = size * if i == furthest { 0.52 } else { 0.925 };
            let wide = text_w(name, self.face);
            let ([x, y], wide, lines) = match out[0] {
                0.0 => {
                    let lines = wrapped(name, self.face, slot);
                    let wide = if lines.len() > 1 { slot } else { wide };
                    ([x - wide / 2.0, y + size * 0.64 + 0.6], wide, lines.len() as f32)
                }
                o if o < 0.0 => ([x - gap - wide, y - tall / 2.0], wide, 1.0),
                _ => ([x + gap, y - tall / 2.0], wide, 1.0),
            };
            let more = if lines > 1.0 { 0.0 } else { 1.0 };
            cv.text(name, x - more, y, wide + 2.0 * more, tall * lines, self.face, self.ink, false, Align::Center);
        }
    }
}

pub(super) struct Surface<'a, 'b> {
    pub chart: &'a El,
    pub group: &'a El,
    pub series: &'b [Series<'a>],
    pub bands: &'b Bands<'a>,
    /// Those of the categories, the values and the series.
    pub axes: [Axis<'a>; 3],
    pub code: Option<&'b str>,
    pub grid: Option<(u32, f32)>,
    /// What isn't said about ticks and the floor's line.
    pub ticks: &'b str,
    pub floor: Option<(u32, f32)>,
    /// The plot's place if the file gives one.
    pub manual: bool,
}

impl Surface<'_, '_> {
    /// Draws it in the chart's `room`, without its title and legend.
    pub(super) fn draw(&self, cv: &mut Canvas, room: [f32; 4], color: ColorFn) {
        let flat = self.group.name == "c:surfaceChart";
        let ([ncat, nser], bands, [cat, value, ser]) = (grid_of(self.series), self.bands, &self.axes);
        let step = bands.ticks.get(1).map_or(1.0, |v| v - bands.ticks[0]);
        let named: Vec<String> = bands.ticks.iter().map(|v| fmt_num_fmt(*v, step, self.code)).collect();
        let cats = self.series.iter().map(|s| &s.cats).max_by_key(|c| c.len());
        let cats: Vec<String> = (0..ncat).map(|i| cats.and_then(|c| c.get(i)).cloned().unwrap_or_else(|| (i + 1).to_string())).collect();
        let sers: Vec<String> = self.series.iter().map(|s| s.name.clone()).collect();
        let widest = |names: &[String], a: &Axis| names.iter().map(|n| text_w(n, a.face)).fold(0.0, f32::max);
        // The names of categories and series are at zero; those of a box seen from below aren't shown.
        let zero = bands.up(0.0f64.clamp(bands.min, bands.max));
        let places = |eye: &Eye| {
            let [side, back] = eye.walls();
            let along = |n: usize, i: usize| if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
            let on_cat: Vec<[f32; 2]> = (0..ncat).map(|i| eye.at([along(ncat, i), zero, 1.0 - back])).collect();
            let on_ser: Vec<[f32; 2]> = (0..nser).map(|i| eye.at([1.0 - side, zero, along(nser, i)])).collect();
            // Names go beside an axis that's steep, on its side of the box, or else below it.
            let middle = eye.at([0.5; 3])[0];
            let out = |on: &[[f32; 2]]| match on {
                [a, .., b] if (b[1] - a[1]).abs() > 0.6 * (b[0] - a[0]).abs() => [if a[0] + b[0] < 2.0 * middle { -1.0 } else { 1.0 }, 0.0],
                _ => [0.0, 1.0],
            };
            let (cat_out, ser_out) = (out(&on_cat), out(&on_ser));
            (on_cat, cat_out, on_ser, ser_out, if eye.values(0.5)[0] < middle { -1.0 } else { 1.0 })
        };
        let place = if self.manual {
            room
        } else {
            // (Names wrap by the box's size, which goes by how many lines they take.)
            let within = |seen: [f32; 4]| {
                let [x, y, w, h] = room;
                let (on_cat, cat_out, on_ser, ser_out, value_out) = places(&eye(self.chart, flat, [ncat, nser], seen));
                let takes = |side: f32| {
                    let values = if value.labelled() && side < 0.0 && value_out < 0.0 { widest(&named, value) + value.face.size * 0.925 - REACH } else { 0.0 };
                    let names = match cat_out[0] {
                        _ if !cat.labelled() => 0.0,
                        0.0 => widest(&cats, cat).min(cat.slot(&on_cat)) / 2.0,
                        out if out == side => widest(&cats, cat) + cat.face.size * 0.925 - 3.5,
                        _ => 0.0,
                    };
                    let rows = if ser.labelled() && ser_out[0] == side { widest(&sers, ser) + ser.face.size * 0.52 - 3.5 } else { 0.0 };
                    f32::max(values, names).max(rows)
                };
                let below = |a: &Axis, out: [f32; 2], names: &[String], on: &[[f32; 2]]| {
                    if !a.labelled() || out[0] != 0.0 || zero > 0.0 {
                        return 0.0;
                    }
                    let lines = names.iter().map(|n| wrapped(n, a.face, a.slot(on)).len()).max().unwrap_or(1);
                    a.face.size * 0.64 + lines as f32 * line_h(a.face) - REACH
                };
                let (left, right, foot) = (takes(-1.0), takes(1.0), below(cat, cat_out, &cats, &on_cat).max(below(ser, ser_out, &sers, &on_ser)));
                [x + left, y, (w - left - right).max(10.0), (h - foot).max(10.0)]
            };
            within(within(room))
        };
        let eye = eye(self.chart, flat, [ncat, nser], place);
        let [side, back] = eye.walls();
        let above = eye.turns[1].0 >= 0.0;
        for (name, on, auto) in [
            ("c:backWall", [[0.0, 0.0, back], [1.0, 0.0, back], [1.0, 1.0, back], [0.0, 1.0, back]], None),
            ("c:sideWall", [[side, 0.0, 0.0], [side, 0.0, 1.0], [side, 1.0, 1.0], [side, 1.0, 0.0]], None),
            ("c:floor", [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]], self.floor),
        ] {
            let wall = self.chart.child(name);
            let fill = sp_pr_style(wall.and_then(|w| w.child("c:spPr")), color).0;
            let line = line_of(wall, color, auto);
            if (fill.is_some() || line.is_some()) && (above || name != "c:floor") {
                cv.path(outline_of(&on.map(|p| eye.at(p))), fill, line.map(|l| l.0), line.map_or(0.0, |l| l.1));
            }
        }
        if let Some((c, lw)) = self.grid {
            for v in &bands.ticks {
                let y = bands.up(*v);
                let [a, b, d] = [[side, y, 1.0 - back], [side, y, back], [1.0 - side, y, back]].map(|p| eye.at(p));
                cv.path(format!("M{} {} L{} {} L{} {}", a[0], a[1], b[0], b[1], d[0], d[1]), None, Some(c), lw);
            }
        }
        self.sheet(cv, &eye, [ncat, nser]);
        let (on_cat, cat_out, on_ser, ser_out, value_out) = places(&eye);
        let on_value: Vec<[f32; 2]> = bands.ticks.iter().map(|v| eye.values(bands.up(*v))).collect();
        value.draw(cv, &on_value, [value_out, 0.0], self.ticks);
        if value.labelled() {
            for (name, [x, y]) in named.iter().zip(&on_value) {
                let (wide, tall, gap) = (text_w(name, value.face), line_h(value.face), value.face.size * 0.925);
                let x = if value_out < 0.0 { x - gap - wide } else { x + gap };
                cv.text(name, x - 1.0, y - tall / 2.0, wide + 2.0, tall, value.face, value.ink, false, Align::Center);
            }
        }
        if above {
            for (a, names, on, out) in [(cat, &cats, &on_cat, cat_out), (ser, &sers, &on_ser, ser_out)] {
                a.draw(cv, on, out, self.ticks);
                if a.labelled() {
                    a.name(cv, names, on, out);
                }
            }
        }
    }

    /// The sheet itself, from its furthest cell to the nearest.
    fn sheet(&self, cv: &mut Canvas, eye: &Eye, [ncat, nser]: [usize; 2]) {
        if ncat < 2 || nser < 2 {
            return;
        }
        let itself = eye.itself();
        let v = |[i, j]: [usize; 2]| self.series[j].vals.get(i).copied().flatten().unwrap_or(0.0);
        let at = |c: [usize; 2]| [c[0] as f32 / (ncat - 1) as f32, self.bands.up(v(c)), c[1] as f32 / (nser - 1) as f32];
        let order = |n: usize, from: f32| {
            let mut all: Vec<usize> = (0..n - 1).collect();
            let far = |i: usize| ((i as f32 + 0.5) / (n - 1) as f32 - from).abs();
            all.sort_by(|a, b| far(*b).total_cmp(&far(*a)));
            all
        };
        for &j in &order(nser, itself[2]) {
            for &i in &order(ncat, itself[0]) {
                let [a, b, c, d] = [[i, j], [i + 1, j], [i, j + 1], [i + 1, j + 1]];
                // It's folded where that's highest.
                let (ends, mut off) = if v(a) + v(d) >= v(b) + v(c) { ([a, d], [b, c]) } else { ([b, c], [a, d]) };
                // The corner on the eye's side of the fold is the nearer one.
                let side = |p: [f32; 3]| {
                    let [e, f] = ends.map(at);
                    (f[0] - e[0]) * (p[2] - e[2]) - (f[2] - e[2]) * (p[0] - e[0])
                };
                if side(at(off[0])) * side(itself) > 0.0 {
                    off.reverse();
                }
                for corner in off {
                    self.piece(cv, eye, [ends[0], corner, ends[1]].map(at));
                }
            }
        }
    }

    /// A triangle of it, whose last side is the fold.
    fn piece(&self, cv: &mut Canvas, eye: &Eye, on: [[f32; 3]; 3]) {
        let bands = self.bands;
        let [p, q, r] = on.map(|p| eye.at(p));
        if ((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])).abs() < 0.01 {
            return;
        }
        let [a, b, c] = on.map(|p| eye.turned(p));
        let [u, w] = [b, c].map(|p| [0, 1, 2].map(|k| p[k] - a[k]));
        let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
        let long = n.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
        // The light comes from the right, above and before it.
        let away = n[0] * (a[0] + eye.by[0]) + n[1] * (a[1] + eye.by[1]) + n[2] * (a[2] + eye.far);
        let n = n.map(|v| if away > 0.0 { -v } else { v } / long);
        let facing = (n[0] - n[1] - n[2]) / 3f32.sqrt();
        let light = LIGHT[0] + LIGHT[1] * facing.max(0.0);
        let half = (n[0] - n[1] - n[2] * (1.0 + 3f32.sqrt())) / (2.0 + (1.0 + 3f32.sqrt()).powi(2)).sqrt();
        let shine = if facing > 0.0 { SHINE[0] * 255.0 * half.max(0.0).powf(SHINE[1]) } else { 0.0 };
        let shaded = |c: u32| [24, 16, 8].iter().fold(c & 0xFF, |out, &k| out | ((((c >> k) & 0xFF) as f32 * light + shine).min(255.0) as u32) << k);
        let levels: Vec<f32> = bands.ticks.iter().map(|v| bands.up(*v)).collect();
        for (i, (fill, _)) in bands.fills.iter().enumerate() {
            let Some(&from) = levels.get(i) else { break };
            let to = levels.get(i + 1).copied().unwrap_or(from + 1e-4);
            let last = i + 1 == levels.len();
            if last && on.iter().any(|p| p[1] < from) {
                continue;
            }
            let from = if last { from - 1.0 } else { from };
            let within = cut(&cut(&on, from, 1.0), to, -1.0);
            if within.len() < 3 {
                continue;
            }
            if !bands.wire {
                // (Its edge goes a bit into the next, so nothing shows through between them.)
                let deep = within.iter().map(|p| p[2]).sum::<f32>() / within.len() as f32;
                let c = shaded(between(&bands.shades[i], deep).unwrap_or(*fill));
                cv.path(outline_of(&within.iter().map(|p| eye.at(*p)).collect::<Vec<_>>()), Some(c), Some(c), 0.5);
                continue;
            }
            for (k, p) in within.iter().enumerate() {
                let q = within[(k + 1) % within.len()];
                let level = |y: f32| (p[1] - y).abs() < 1e-5 && (q[1] - y).abs() < 1e-5;
                let fold = [on[0], on[2]].map(|e| [e[0], e[2]]);
                let folded = [p, &q].iter().all(|p| ((fold[1][0] - fold[0][0]) * (p[2] - fold[0][1]) - (fold[1][1] - fold[0][1]) * (p[0] - fold[0][0])).abs() < 1e-6);
                if !folded && !level(from) || level(to) {
                    let [a, b] = [eye.at(*p), eye.at(q)];
                    cv.line(a[0], a[1], b[0], b[1], *fill, 0.75);
                }
            }
        }
    }
}

/// What of `points` is above (or with a `sign` of -1 below) the height `y`.
fn cut(points: &[[f32; 3]], y: f32, sign: f32) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    for (i, p) in points.iter().enumerate() {
        let q = points[(i + 1) % points.len()];
        let [a, b] = [p[1], q[1]].map(|v| (v - y) * sign);
        if a >= 0.0 {
            out.push(*p);
        }
        if a > 0.0 && b < 0.0 || a < 0.0 && b > 0.0 {
            let t = a / (a - b);
            let mut on = [0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * t);
            on[1] = y;
            out.push(on);
        }
    }
    out
}

/// The colour at `at` of a gradient's `stops`.
fn between(stops: &[(f32, u32)], at: f32) -> Option<u32> {
    let after = stops.iter().position(|s| s.0 >= at).unwrap_or(stops.len().checked_sub(1)?);
    let ((a, c), (b, d)) = (stops[after.saturating_sub(1)], stops[after]);
    let t = if b > a { ((at - a) / (b - a)).clamp(0.0, 1.0) } else { 1.0 };
    Some([24, 16, 8, 0].iter().fold(0, |out, &k| {
        let [c, d] = [c, d].map(|c| ((c >> k) & 0xFF) as f32);
        out | ((c + (d - c) * t).round() as u32) << k
    }))
}

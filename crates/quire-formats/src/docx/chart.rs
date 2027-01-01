//! Charts (`c:chartSpace` parts): drawn from their cached data as shapes and text — column, bar,
//! line, area, pie, doughnut and scatter charts with titles, legends, axes and data labels. The
//! chart part itself is saved untouched.

use std::sync::Arc;

use super::chart_fonts::Face;
use quire_model::*;

use crate::xml::El;

#[path = "chart_surface.rs"]
mod surface;

/// Resolves the colour inside a fill element (`a:solidFill` etc.) to RGBA.
pub(super) type ColorFn<'a> = &'a dyn Fn(&El) -> Option<u32>;

#[derive(Clone, Debug)]
struct ErrBars {
    bar_type: String, // "both" | "plus" | "minus"
    val_type: String, // "fixedVal" | "percentage" | "stdDev" | "stdErr" | "cust"
    val: f64,
    plus: Vec<f64>,
    minus: Vec<f64>,
    cap: bool,
    color: Option<u32>,
}

#[derive(Clone, Debug)]
struct Trendline {
    kind: String, // "linear" | "exp" | "log" | "power"
    color: Option<u32>,
}

type Outline = (u32, f32, LineDash);

#[derive(Default)]
struct Series<'a> {
    /// Its own `c:spPr`.
    sp: Option<&'a El>,
    name: String,
    /// The name is its own, not one made up for it.
    named: bool,
    cats: Vec<String>,
    vals: Vec<Option<f64>>,
    xs: Vec<f64>,
    color: Option<u32>,
    line: Option<u32>,
    /// The outline of its bars, area or slices: colour, width in points and dashes.
    outline: Option<Outline>,
    /// Its bars or area have no fill (`a:noFill`).
    hollow: bool,
    /// Bars below zero are white in an outline of this width (`c:invertIfNegative`).
    invert: Option<f32>,
    points: Vec<(usize, u32)>,
    /// Points with a `c:spPr` of their own.
    point_sp: Vec<(usize, &'a El)>,
    /// Points with outlines of their own.
    point_outlines: Vec<(usize, Option<Outline>)>,
    labels: Vec<(usize, String)>,
    /// How far its slices are pulled out, in radiuses, and those of its points with their own.
    explosion: f32,
    explosions: Vec<(usize, f32)>,
    num_fmt: Option<String>,
    markers: bool,
    /// The marker's symbol (`circle`, `square`, `x`, ...) and size in points, and its fill.
    marker: String,
    marker_size: f32,
    marker_color: Option<u32>,
    smooth: bool,
    /// Bubble charts: each point's size.
    sizes: Vec<f64>,
    err_bars: Option<ErrBars>,
    trendlines: Vec<Trendline>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Col,
    Bar,
    Line,
    Area,
    Pie,
    Doughnut,
    Scatter,
    Radar,
    Surface,
}

const GRID: u32 = 0xD9D9D9FF;
const AXIS: u32 = 0xBFBFBFFF;
const INK: u32 = 0x595959FF;

fn val(e: &El, name: &str) -> Option<String> {
    e.child(name).and_then(|c| c.attr("val")).map(str::to_owned)
}

/// The cached points of a `c:strRef`/`c:numRef`/literal under `e`, by index.
fn cache(e: Option<&El>) -> Vec<(usize, String)> {
    let Some(e) = e else { return Vec::new() };
    let mut pts = Vec::new();
    let mut all = Vec::new();
    // Categories of several levels are named by the first.
    e.find("c:lvl").unwrap_or(e).find_all("c:pt", &mut all);
    for p in all {
        let idx = p.int("idx").unwrap_or(0).max(0) as usize;
        let v = p.child("c:v").map(|v| v.text()).unwrap_or_default();
        pts.push((idx, v));
    }
    pts
}

/// The groups of categories with several levels, from the level next to the names outwards.
fn cat_groups(group: &El) -> Vec<Vec<(usize, String)>> {
    let Some(c) = group.children_named("c:ser").find_map(|s| s.child("c:cat")?.find("c:multiLvlStrCache")) else { return Vec::new() };
    let point = |p: &El| Some((usize::try_from(p.int("idx")?).ok()?, p.child("c:v")?.text()));
    c.children_named("c:lvl").skip(1).map(|l| l.children_named("c:pt").filter_map(point).collect()).collect()
}

fn dense<T: Clone + Default>(pts: Vec<(usize, T)>) -> Vec<T> {
    let n = pts.iter().map(|(i, _)| i + 1).max().unwrap_or(0).min(10_000);
    let mut v = vec![T::default(); n];
    for (i, x) in pts {
        if i < n {
            v[i] = x;
        }
    }
    v
}

fn rich_text(e: &El) -> String {
    let mut ts = Vec::new();
    e.find_all("a:t", &mut ts);
    ts.iter().map(|t| t.text()).collect()
}

/// A custom data label's text: its paragraphs are lines, and its fields are the point's
/// value and percentage of the series total; a field Word doesn't know shows as `[]`
/// (measured in Word, `chartlabel1`–`chartlabel5.docx`).
fn label_text(e: &El, value: f64, total: f64, num_fmt: Option<&str>) -> String {
    fn walk(e: &El, value: f64, total: f64, num_fmt: Option<&str>, out: &mut String) {
        for c in e.elements() {
            match c.name.as_str() {
                "a:fld" => out.push_str(&match c.attr("type") {
                    Some("VALUE") => fmt_num_fmt(value, 0.01, num_fmt),
                    Some("PERCENTAGE") if total > 0.0 => format!("{:.0}%", value / total * 100.0),
                    _ => "[]".into(),
                }),
                "a:t" => out.push_str(&c.text()),
                "a:br" => out.push('\n'),
                _ => walk(c, value, total, num_fmt, out),
            }
        }
    }
    let Some(rich) = e.child("c:rich") else { return rich_text(e) };
    rich.children_named("a:p")
        .map(|p| {
            let mut line = String::new();
            walk(p, value, total, num_fmt, &mut line);
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether a title or legend takes no room; `auto` if it doesn't say.
fn overlays(title: &El, auto: bool) -> bool {
    val(title, "c:overlay").map_or(auto, |v| v != "0")
}

/// The face of a title that doesn't have one, and whether it's bold: rich text whose paragraph has
/// no text properties of its own is out of touch with the chart's (measured in Word).
fn title_face<'a>(title: &El, auto: Face<'a>) -> (Face<'a>, bool) {
    match title.child("c:tx") {
        Some(t) if t.find("a:defRPr").is_none() => (Face::new("Arial", 18.0), false),
        // (Unless it says so.)
        t => (auto, t.or(title.child("c:txPr")).is_none_or(|t| ["a:rPr", "a:defRPr"].iter().all(|n| t.find(n).is_none_or(|p| p.attr("b").is_none())))),
    }
}

/// The face, colour, bold and italic of the first text run in rich text or text properties under `e`,
/// on top of `auto`. `fonts` are the theme's for body text and headings.
fn text_style<'a>(e: Option<&'a El>, color: ColorFn, auto: Face<'a>, fonts: [&'a str; 2]) -> (Face<'a>, Option<u32>, bool, bool) {
    let Some(e) = e else { return (auto, None, false, false) };
    let mut rprs = Vec::new();
    e.find_all("a:rPr", &mut rprs);
    e.find_all("a:defRPr", &mut rprs);
    let sz = rprs.iter().find_map(|r| r.int("sz")).map_or(auto.size, |v| v as f32 / 100.0);
    let face = match rprs.iter().find_map(|r| r.child("a:latin")).and_then(|l| l.attr("typeface")) {
        Some("+mn-lt") => Face::new(fonts[0], sz),
        Some("+mj-lt") => Face::new(fonts[1], sz),
        Some(name) if !name.is_empty() => Face::new(name, sz),
        _ => auto.sized(sz),
    };
    let face = face.spaced(rprs.iter().find_map(|r| r.int("spc")).map_or(auto.spacing, |v| v as f32 / 100.0));
    let bold = rprs.iter().find_map(|r| r.attr("b")).is_some_and(|v| v == "1");
    let italic = rprs.iter().find_map(|r| r.attr("i")).is_some_and(|v| v == "1");
    let c = rprs.iter().find_map(|r| r.child("a:solidFill")).and_then(color);
    (face, c, bold, italic)
}

fn parse_prst_dash(v: Option<&str>) -> LineDash {
    match v {
        Some("dot") => LineDash::Dot,
        Some("dash") => LineDash::Dash,
        Some("dashDot") => LineDash::DashDot,
        Some("lgDash") => LineDash::LongDash,
        Some("lgDashDot") => LineDash::LongDashDot,
        Some("lgDashDotDot") => LineDash::LongDashDotDot,
        Some("sysDot") => LineDash::SysDot,
        Some("sysDash") => LineDash::SysDash,
        Some("sysDashDot") => LineDash::SysDashDot,
        Some("sysDashDotDot") => LineDash::SysDashDotDot,
        _ => LineDash::Solid,
    }
}

/// Fill and outline (`color`, `width_pt`, `dash`) from a chart `c:spPr` element.
fn sp_pr_style(sp: Option<&El>, color: ColorFn) -> (Option<u32>, Option<(u32, f32, LineDash)>) {
    let Some(p) = sp else { return (None, None) };
    let fill = p.child("a:solidFill").and_then(color);
    let line = p.child("a:ln").and_then(|ln| {
        if ln.child("a:noFill").is_some() {
            return None;
        }
        let c = ln
            .child("a:solidFill")
            .and_then(color)
            .or_else(|| ln.child("a:gradFill").and_then(|g| g.find("a:gs")).and_then(color))?;
        let lw = ln.int("w").map_or(0.75, |w| (w as f32 / 12_700.0).max(0.25));
        let dash = parse_prst_dash(ln.child("a:prstDash").and_then(|d| d.attr("val")));
        Some((c, lw, dash))
    });
    (fill, line)
}

/// The line `e` has in its `c:spPr`, or `auto` if that doesn't say.
fn line_of(e: Option<&El>, color: ColorFn, auto: Option<(u32, f32)>) -> Option<(u32, f32)> {
    let Some(ln) = e.and_then(|e| e.child("c:spPr")).and_then(|p| p.child("a:ln")) else { return auto };
    if ln.child("a:noFill").is_some() {
        return None;
    }
    match sp_pr_style(e.and_then(|e| e.child("c:spPr")), color).1 {
        Some((c, w, _)) => Some((c, w)),
        None => auto.map(|(c, w)| (c, ln.int("w").map_or(w, |w| w as f32 / 12_700.0))),
    }
}

fn part(rect: [f32; 4], geom: Geom, fill: Option<u32>, line: Option<u32>, line_w: f32) -> ShapePart {
    ShapePart { rect, rot: 0.0, flip_h: false, flip_v: false, geom, fill, line, line_w, image: None, text: Vec::new(), insets: [0.0; 4], v_align: VAlign::Center, fit_text: false, no_wrap: false, text_rot: 0.0, warp: None, effects: ShapeEffects::default() }
}

/// Builds the chart's parts in a `w`×`h` point box.
struct Canvas {
    w: f32,
    h: f32,
    parts: Vec<ShapePart>,
}

impl Canvas {
    fn frac(&self, x: f32, y: f32, w: f32, h: f32) -> [f32; 4] {
        [x / self.w, y / self.h, w / self.w, h / self.h]
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, fill: Option<u32>, line: Option<u32>) {
        let r = self.frac(x, y, w.max(0.01), h.max(0.01));
        self.parts.push(part(r, Geom::Preset("rect".into(), Vec::new()), fill, line, 0.75));
    }

    fn styled_rect(&mut self, x: f32, y: f32, w: f32, h: f32, fill: Option<u32>, line: Option<(u32, f32, LineDash)>) {
        let r = self.frac(x, y, w.max(0.01), h.max(0.01));
        let (lc, lw, dash) = line.map_or((None, 0.0, LineDash::Solid), |(c, lw, d)| (Some(c), lw, d));
        let mut sp = part(r, Geom::Preset("rect".into(), Vec::new()), fill, lc, lw);
        sp.effects.line_dash = dash;
        self.parts.push(sp);
    }

    /// A bar or its legend key. Dashes go around it from its top left corner, unlike those of shapes
    /// (measured in Word).
    fn outlined_rect(&mut self, x: f32, y: f32, w: f32, h: f32, fill: Option<u32>, line: Option<Outline>) {
        match line {
            Some((c, lw, dash)) if dash != LineDash::Solid => {
                let (r, b) = (x + w, y + h);
                self.path(format!("M{x} {y} L{r} {y} L{r} {b} L{x} {b} L{x} {y} Z"), fill, Some(c), lw);
                self.last().line_dash = dash;
            }
            _ => self.styled_rect(x, y, w, h, fill, line),
        }
    }

    /// The gradient `sp` has, if any, for the part drawn last.
    fn gradient(&mut self, sp: Option<&El>, color: ColorFn) {
        let Some(g) = sp.and_then(|p| p.child("a:gradFill")) else { return };
        let (gradient, path) = super::read::dml_gradient(g, color);
        let fx = self.last();
        (fx.gradient, fx.gradient_path) = (gradient, path);
    }

    fn last(&mut self) -> &mut ShapeEffects {
        &mut self.parts.last_mut().expect("a part was drawn").effects
    }

    /// A path in chart points (SVG data), filled and/or stroked.
    fn path(&mut self, d: String, fill: Option<u32>, line: Option<u32>, lw: f32) {
        let (w, h) = (self.w, self.h);
        self.parts.push(part([0.0, 0.0, 1.0, 1.0], Geom::Paths(vec![(w, h, d.into(), fill.is_some(), line.is_some())]), fill, line, lw));
    }

    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: u32, lw: f32) {
        self.path(format!("M{x0} {y0} L{x1} {y1}"), None, Some(c), lw);
    }

    fn dashed_path(&mut self, d: String, c: u32, lw: f32) {
        let (w, h) = (self.w, self.h);
        let mut sp = part([0.0, 0.0, 1.0, 1.0], Geom::Paths(vec![(w, h, d.into(), false, true)]), None, Some(c), lw);
        sp.effects.line_dash = LineDash::Dash;
        self.parts.push(sp);
    }

    fn text(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32, face: Face, color: u32, bold: bool, align: Align) {
        self.styled_text(s, [x, y, w, h], face, color, (bold, false), align);
    }

    fn styled_text(&mut self, s: &str, [x, y, w, h]: [f32; 4], face: Face, color: u32, (bold, italic): (bool, bool), align: Align) {
        if s.is_empty() {
            return;
        }
        let props = CharProps {
            size: Some((face.size * 2.0).round().clamp(2.0, 400.0) as u16),
            color: Some(Color::Rgb(Rgb(color >> 8))),
            bold: Some(bold),
            italic: Some(italic),
            fonts: Fonts::all(face.name),
            spacing: (face.spacing != 0.0).then(|| (face.spacing * 20.0).round() as i32),
            ..Default::default()
        };
        let mut p = Paragraph::new(s, Arc::new(props.clone()));
        p.mark = Arc::new(props);
        p.props.align = Some(align);
        p.props.space_after = Some(0);
        p.props.space_before = Some(0);
        p.props.line = Some(LineSpacing::Multiple(1.0));
        let mut sp = part(self.frac(x, y, w.max(1.0), h.max(1.0)), Geom::Preset("rect".into(), Vec::new()), None, None, 0.0);
        sp.text = vec![Block::para(p)];
        self.parts.push(sp);
    }
}

/// The outline through `points`, as SVG path data.
fn outline_of(points: &[[f32; 2]]) -> String {
    let mut d: String = points.iter().enumerate().map(|(i, [x, y])| format!("{}{x} {y} ", if i == 0 { 'M' } else { 'L' })).collect();
    d.push('Z');
    d
}

/// How high a 3-D chart with rows of bars is, against one with a single row (measured in Word).
fn flatness(rows: usize, ncat: usize) -> f32 {
    ((ncat + rows) / 2).max(1) as f32 / ncat as f32
}

/// How a 3-D chart with axes at right angles (`c:rAngAx`) leans back: things behind are moved by the
/// sines of its turns times their depth (measured in Word, like all below).
struct Tilt {
    sin: [f32; 2],
    /// The depth, in slots of a category, and how many rows of bars there are, if they're in rows.
    depth: f32,
    rows: usize,
    /// How high the front is against its width, if the file says.
    high: Option<f32>,
}

impl Tilt {
    fn of(chart: &El, group: &El, bars: bool, nser: usize, stacked: bool, rows: bool, old: bool) -> Option<Tilt> {
        let view = chart.child("c:view3D").filter(|_| bars && group.name.contains("3D"))?;
        if eyed(view) {
            return None;
        }
        let num = |e: &El, k: &str, none: f32| val(e, k).and_then(|v| v.trim_end_matches('%').parse::<f32>().ok()).unwrap_or(none);
        let share = num(view, "c:depthPercent", 100.0) / 100.0;
        // A bar is as deep as it's wide, with a gap around it; a row of them as a category.
        let depth = if rows { nser as f32 } else { (1.0 + num(group, "c:gapDepth", 150.0) / 100.0) / (if stacked { 1.0 } else { nser as f32 } + num(group, "c:gapWidth", 150.0) / 100.0) };
        let turns = [num(view, "c:rotY", if old { 20.0 } else { 0.0 }), num(view, "c:rotX", if old { 15.0 } else { 0.0 })];
        Some(Tilt { sin: turns.map(|t| t.to_radians().sin()), depth: depth * share, rows: if rows { nser } else { 0 }, high: val(view, "c:hPercent").and_then(|v| v.trim_end_matches('%').parse::<f32>().ok()).map(|v| v / 100.0) })
    }

    /// Where the front goes in the place of a flat plot, `along` which `ncat` categories go, and how
    /// far right and up of it the back is. Both together fit in the place, in its proportions.
    fn fit(&self, [x, y, w, h]: [f32; 4], along: f32, ncat: usize, horizontal: bool) -> ([f32; 4], [f32; 2]) {
        let slots = ncat as f32;
        // Rows of bars are flatter, or higher if there are more of them than categories.
        let low = self.high.map_or(1.0, |v| v * w / h) * if self.rows > 0 { flatness(self.rows, ncat) } else { 1.0 };
        let along = if horizontal { along * low } else { along };
        let deep = along / slots * self.depth;
        let by = [deep * self.sin[0], deep * self.sin[1]];
        let k = ((w - 6.0) / (w + by[0].abs())).min((h - 4.6) / (h * low + by[1].abs())).max(0.05);
        let (fw, fh, by) = (w * k, h * low * k, by.map(|b| b * k));
        let left = x + (w - fw - by[0].abs()) / 2.0 - by[0].min(0.0) - 0.6;
        let top = y + (h - fh - by[1].abs()) / 2.0 + by[1].max(0.0) + 0.3;
        ([left, top, fw, fh], by)
    }
}

/// Whether a 3-D chart is seen by an eye, instead of with its axes at right angles, as it is if it
/// doesn't say (measured in Word).
fn eyed(view: &El) -> bool {
    val(view, "c:rAngAx").is_some_and(|v| v == "0" || v == "false")
}

/// An eye looking at a box of columns, whose places are given from 0 to 1 to the right, up and back
/// (all measured in Word).
struct Eye {
    /// The sines and cosines of its turns to the side and forwards.
    turns: [(f32, f32); 2],
    size: [f32; 3],
    /// How far away the eye is, the middle it looks at, and how far the box is from there.
    far: f32,
    middle: [f32; 2],
    by: [f32; 2],
}

impl Eye {
    /// A box of `size` in the `room` of a chart `h` high.
    fn of(view: &El, size: [f32; 3], room: [f32; 4], chart_h: f32) -> Eye {
        let num = |k: &str, none: f32| val(view, k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(none);
        Eye::looking([num("c:rotY", 0.0), num("c:rotX", 0.0)], num("c:perspective", 30.0), size, room, chart_h - 21.4)
    }

    /// An eye that sees a height of `tall` within the angle of its perspective, `wide`.
    fn looking(turns: [f32; 2], wide: f32, size: [f32; 3], [x, y, w, h]: [f32; 4], tall: f32) -> Eye {
        let wide = (wide.clamp(1.0, 240.0) / 4.0).to_radians().tan();
        let turns = turns.map(|t| t.to_radians().sin_cos());
        let mut eye = Eye { turns, size, far: tall.max(10.0) / 2.0 / wide, middle: [x + w / 2.0, y + h / 2.0], by: [0.0; 2] };
        let corners: Vec<[f32; 3]> = (0..8).map(|i| eye.turned([0, 1, 2].map(|a| (i >> a & 1) as f32))).collect();
        // How far off the box has to be, `scale` times as big, for its picture to be in the middle of
        // the room, and how long that is; nothing if it's behind the eye.
        let far = eye.far;
        let seen = |axis: usize, scale: f32| {
            let near = |c: &[f32; 3]| far / (far + scale * c[2]);
            if corners.iter().any(|c| far + scale * c[2] < far * 0.02) {
                return None;
            }
            let ends = |by: f32| corners.iter().map(|c| (scale * c[axis] + by) * near(c)).fold((f32::MAX, f32::MIN), |e, v| (e.0.min(v), e.1.max(v)));
            let (mut low, mut high) = (-20.0 * far, 20.0 * far);
            for _ in 0..40 {
                let by = (low + high) / 2.0;
                let (a, b) = ends(by);
                if a + b > 0.0 { high = by } else { low = by }
            }
            let (a, b) = ends(low);
            Some((b - a, low))
        };
        // Both ways have their own size and place, and the smaller size counts.
        let fits = [(0, w), (1, h)].map(|(axis, room)| {
            let (mut low, mut high) = (0.5, 20.0 * room.max(1.0));
            for _ in 0..40 {
                let scale = (low + high) / 2.0;
                if seen(axis, scale).is_some_and(|s| s.0 < room) { low = scale } else { high = scale }
            }
            (low, seen(axis, low).map_or(0.0, |s| s.1 / low))
        });
        let scale = fits[0].0.min(fits[1].0);
        eye.size = size.map(|s| s * scale);
        eye.by = fits.map(|f| f.1 * scale);
        eye
    }

    /// A place in the box from its middle, to the right, down and away from the eye.
    fn turned(&self, at: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = [0, 1, 2].map(|a| (at[a] - 0.5) * self.size[a]);
        let [(sy, cy), (sx, cx)] = self.turns;
        let (x, z) = (x * cy + z * sy, z * cy - x * sy);
        [x, -(y * cx + z * sx), z * cx - y * sx]
    }

    /// Where a place in the box is on the chart.
    fn at(&self, at: [f32; 3]) -> [f32; 2] {
        let [x, y, z] = self.turned(at);
        let near = self.far / (self.far + z).max(self.far * 0.02);
        [self.middle[0] + (x + self.by[0]) * near, self.middle[1] + (y + self.by[1]) * near]
    }

    /// Where the eye itself is, in the box's places.
    fn itself(&self) -> [f32; 3] {
        let [x, y, z] = [-self.by[0], self.by[1], -self.far];
        let [(sy, cy), (sx, cx)] = self.turns;
        let (y, z) = (y * cx - z * sx, z * cx + y * sx);
        let at = [x * cy - z * sy, y, z * cy + x * sy];
        [0, 1, 2].map(|a| at[a] / self.size[a] + 0.5)
    }

    /// Where the value axis is, `y` up it: at the outer edge of a wall, where the first category is.
    fn values(&self, y: f32) -> [f32; 2] {
        let back = self.walls()[1];
        self.at([0.0, y, if self.turns[0].0 < 0.0 { back } else { 1.0 - back }])
    }

    /// Whether the categories' axis, along the front, is so steep that their names go beside it, and
    /// if that's on the left.
    fn beside(&self) -> (bool, bool) {
        let [a, b] = [0.0, 1.0].map(|x| self.at([x, 0.0, 1.0 - self.walls()[1]]));
        ((b[1] - a[1]).abs() > (b[0] - a[0]).abs(), a[0] + b[0] < 2.0 * self.at([0.5; 3])[0])
    }

    /// Which end of the box the walls are at: the one on the side and the one at the back.
    fn walls(&self) -> [f32; 2] {
        [if self.turns[0].0 < 0.0 { 1.0 } else { 0.0 }, if self.turns[0].1 < 0.0 { 0.0 } else { 1.0 }]
    }
}

/// The outline around `points`.
fn around(mut points: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    points.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let half = |points: &mut dyn Iterator<Item = [f32; 2]>| {
        let mut on: Vec<[f32; 2]> = Vec::new();
        for p in points {
            while let [.., a, b] = on[..] {
                if (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0.0 {
                    break;
                }
                on.pop();
            }
            on.push(p);
        }
        on.pop();
        on
    };
    let mut on = half(&mut points.iter().copied());
    on.extend(half(&mut points.iter().rev().copied()));
    on
}

/// A bar of a 3-D chart: where its front would be in the plot's, and which row it's in.
struct Solid<'a> {
    at: [f32; 4],
    plane: usize,
    /// Where it ends, away from the axis.
    tip: f32,
    fill: Option<u32>,
    gradient: Option<&'a El>,
    outline: Option<Outline>,
}

/// The light on something round.
fn round(c: u32, angle: f32) -> LinearGradient {
    LinearGradient { angle, stops: ROUND.iter().enumerate().map(|(i, l)| (i as f32 / (ROUND.len() - 1) as f32, lit(c, *l))).collect() }
}

impl Canvas {
    /// Draws a face of a 3-D bar.
    fn face(&mut self, s: &Solid, on: &[[f32; 2]], light: f32, color: ColorFn) {
        self.path(outline_of(on), s.fill.map(|c| lit(c, light)), s.outline.map(|o| o.0), s.outline.map_or(0.0, |o| o.1));
        if let Some(g) = s.gradient {
            let fx = self.last();
            (fx.gradient, fx.gradient_path) = super::read::dml_gradient(g, &|e| color(e).map(|c| lit(c, light)));
        }
    }

    /// Draws 3-D columns seen by an eye, whose fronts are in a flat `plot`.
    fn seen(&mut self, mut solids: Vec<Solid>, eye: &Eye, [px, py, pw, ph]: [f32; 4], planes: usize, gap: f32, shape: &str, color: ColorFn) {
        let ends = |s: &Solid| {
            let ([x, y, w, h], row) = (s.at, 1.0 / planes as f32);
            let z = (s.plane as f32 + gap / 2.0 / (1.0 + gap)) * row;
            [[(x - px) / pw, 1.0 - (y + h - py) / ph, z], [(x + w - px) / pw, 1.0 - (y - py) / ph, z + row / (1.0 + gap)]]
        };
        // From the furthest row to the nearest, and in it from the furthest column.
        let itself = eye.itself();
        let key = |s: &Solid| {
            let [a, b] = ends(s);
            [2, 0, 1].map(|i| -((a[i] + b[i]) / 2.0 - itself[i]).abs())
        };
        solids.sort_by(|a, b| key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal));
        for s in &solids {
            let [a, b] = ends(s);
            let mid = [(a[0] + b[0]) / 2.0, 0.0, (a[2] + b[2]) / 2.0];
            let up = 1.0 - (s.tip - py) / ph;
            let foot = a[1] + b[1] - up;
            let ring = |y: f32| -> Vec<[f32; 2]> {
                let point = |i: i32| {
                    let (sin, cos) = (i as f32 * 7.5).to_radians().sin_cos();
                    eye.at([mid[0] + (b[0] - a[0]) / 2.0 * cos, y, mid[2] + (b[2] - a[2]) / 2.0 * sin])
                };
                (0..48).map(point).collect()
            };
            match shape {
                "cylinder" | "cone" | "coneToMax" => {
                    let end = if shape == "cylinder" { ring(up) } else { vec![eye.at([mid[0], up, mid[2]])] };
                    self.face(s, &around([ring(foot), end].concat()), 1.0, color);
                    self.last().gradient = s.fill.map(|c| round(c, 0.0));
                    if itself[1] > b[1] && (shape == "cylinder" || foot > up) {
                        self.face(s, &ring(b[1]), 0.76, color);
                    } else if itself[1] < a[1] && (shape == "cylinder" || foot < up) {
                        self.face(s, &ring(a[1]), 0.39, color);
                    }
                }
                _ => {
                    let pointed = shape.starts_with("pyramid");
                    let faces = [(0, 0.64), (1, 0.76), (2, 1.0)].into_iter().flat_map(|(axis, light)| [(axis, a, light), (axis, b, light)]);
                    for (i, (axis, end, light)) in faces.enumerate() {
                        let high = i % 2 == 1;
                        if pointed && axis == 1 && (end[1] - foot).abs() > 1e-4 {
                            continue;
                        }
                        let (j, k) = ((axis + 1) % 3, (axis + 2) % 3);
                        let on = [[a[j], a[k]], [b[j], a[k]], [b[j], b[k]], [a[j], b[k]]].map(|[u, v]| {
                            let mut p = end;
                            (p[j], p[k]) = (u, v);
                            if pointed && axis != 1 && (p[1] - up).abs() < 1e-4 {
                                (p[0], p[2]) = (mid[0], mid[2]);
                            }
                            eye.at(p)
                        });
                        let turn: f32 = (0..4).map(|i| (on[i], on[(i + 1) % 4])).map(|(p, q)| p[0] * q[1] - q[0] * p[1]).sum();
                        if (turn > 0.0) == high && turn.abs() > 1e-3 {
                            self.face(s, &on, if axis == 1 && !high { 0.39 } else { light }, color);
                        }
                    }
                }
            }
        }
    }

    /// Draws 3-D bars, `planes` rows of them going back `by`; a row is as deep as a bar and `gap` bars.
    fn solids(&mut self, mut solids: Vec<Solid>, by: [f32; 2], planes: usize, gap: f32, shape: &str, horizontal: bool, color: ColorFn) {
        let row = by.map(|b| b / planes as f32);
        let deep = row.map(|b| b / (1.0 + gap));
        let back = |[x, y]: [f32; 2]| [x + deep[0], y - deep[1]];
        // From the back to the front, then what's covered by its neighbour first.
        let key = |s: &Solid| {
            let (x, y) = (if by[0] < 0.0 { -s.at[0] } else { s.at[0] }, -(s.at[1] + s.at[3]));
            if horizontal { [y, x] } else { [x, y] }
        };
        solids.sort_by(|a, b| b.plane.cmp(&a.plane).then(key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)));
        for s in solids {
            let away = s.plane as f32 + gap / 2.0 / (1.0 + gap);
            let [dx, dy] = [row[0] * away, -row[1] * away];
            let [x, y, w, h] = [s.at[0] + dx, s.at[1] + dy, s.at[2], s.at[3]];
            let (r, b) = (x + w, y + h);
            let mut face = |on: &[[f32; 2]], light: f32| self.face(&s, on, light, color);
            let tip = if horizontal { s.tip + dx } else { s.tip + dy };
            let low = if horizontal { x + w + x - tip } else { y + h + y - tip };
            let right = deep[0] > 0.0;
            // The middle of the end at `at`, and the outline around it: 48 points from its right (or
            // bottom) backwards.
            let middle = |at: f32| if horizontal { [at + deep[0] / 2.0, y + h / 2.0 - deep[1] / 2.0] } else { [x + w / 2.0 + deep[0] / 2.0, at - deep[1] / 2.0] };
            let radius = if horizontal { h } else { w } / 2.0;
            let ring = |at: f32, from: i32, to: i32| -> Vec<[f32; 2]> {
                let [cx, cy] = middle(at);
                let point = |i: i32| {
                    let (sin, cos) = (i as f32 * 7.5).to_radians().sin_cos();
                    let [dx, dy] = [deep[0] / 2.0 * sin, deep[1] / 2.0 * sin];
                    if horizontal { [cx + dx, cy + radius * cos - dy] } else { [cx + radius * cos + dx, cy - dy] }
                };
                (from..=to).map(point).collect()
            };
            // The half of it that shows starts where it's widest.
            let widest = if horizontal { -deep[1] } else { deep[0] } / 2.0;
            let first = (widest.atan2(radius).to_degrees() / 7.5).round() as i32 - 24;
            match shape {
                "cylinder" => {
                    let [start, end] = if horizontal { [x, r] } else { [b, y] };
                    let side: Vec<[f32; 2]> = ring(start, first, first + 24).into_iter().chain(ring(end, first, first + 24).into_iter().rev()).collect();
                    face(&side, 1.0);
                    face(&ring(end, 0, 47), if horizontal { 0.64 } else { 0.76 });
                    let n = self.parts.len();
                    self.parts[n - 2].effects.gradient = s.fill.map(|c| round(c, if horizontal { 90.0 } else { 0.0 }));
                }
                "cone" | "coneToMax" => {
                    let mut side = ring(low, first, first + 24);
                    side.push(middle(tip));
                    face(&side, 1.0);
                    for (i, two) in ring(low, first, first + 24).windows(2).enumerate() {
                        self.path(outline_of(&[two[0], two[1], middle(tip)]), s.fill.map(|c| lit(c, ROUND[i * 15 / 23])), None, 0.0);
                    }
                }
                "pyramid" | "pyramidToMax" => {
                    let near = if horizontal { [[low, y], [low, b]] } else { [[x, low], [r, low]] };
                    let edge = if horizontal || !right { near[0] } else { near[1] };
                    face(&[edge, back(edge), middle(tip)], if horizontal { 0.8 } else { 0.67 });
                    face(&[near[0], near[1], middle(tip)], 1.04);
                }
                _ => {
                    if deep[1] > 0.0 {
                        face(&[[x, y], [r, y], back([r, y]), back([x, y])], 0.76);
                    }
                    if deep[0] != 0.0 {
                        let (side, light) = if right { (r, 0.64) } else { (x, 0.38) };
                        face(&[[side, y], [side, b], back([side, b]), back([side, y])], light);
                    }
                    face(&[[x, y], [r, y], [r, b], [x, b]], if right { 1.0 } else { 1.03 });
                }
            }
        }
    }
}

/// A 3-D pie: a disc of radius 1 seen from above its front, moved and scaled into its place (all
/// measured in Word).
struct Disc {
    sin: f32,
    cos: f32,
    /// Half as thick as it is.
    half: f32,
    /// How far away the eye is, and how far the middle is above where it looks.
    eye: f32,
    above: f32,
    scale: f32,
    by: [f32; 2],
    first: f32,
}

impl Disc {
    fn of(chart: &El, [x, y, w, h]: [f32; 4]) -> Disc {
        let view = chart.child("c:view3D");
        let num = |k: &str, none: f32| view.and_then(|e| val(e, k)).and_then(|v| v.trim_end_matches('%').parse::<f32>().ok()).unwrap_or(none);
        let turn = num("c:rotX", 30.0).clamp(0.0, 90.0);
        let (sin, cos) = turn.to_radians().sin_cos();
        let wide = (num("c:perspective", 30.0).clamp(1.0, 240.0) / 2.0).to_radians().sin();
        let eye = (1.14 + ((turn - 30.0) / 15.0).clamp(0.0, 1.0) * 0.2) / wide;
        let mut disc = Disc { sin, cos, half: 0.12 * num("c:hPercent", 100.0) / 100.0, eye, above: 0.46 * cos * cos * wide * wide * eye, scale: 1.0, by: [0.0; 2], first: num("c:rotY", 0.0) };
        let mut ends = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (a, top) in (0..240).flat_map(|i| [(i as f32 * 1.5, true), (i as f32 * 1.5, false)]) {
            let [x, y] = disc.at(a.to_radians(), 1.0, top);
            ends = [ends[0].min(x), ends[1].min(y), ends[2].max(x), ends[3].max(y)];
        }
        let [l, t, r, b] = ends;
        disc.scale = (w * 0.968 / (r - l)).min(h * 0.968 / (b - t)).max(1.0);
        disc.by = [x + w / 2.0 - 1.0 - (l + r) / 2.0 * disc.scale, y + h / 2.0 - 1.5 - (t + b) / 2.0 * disc.scale - (h * 0.968 - (b - t) * disc.scale).max(0.0) * 0.42 * wide];
        disc
    }

    /// Where the point `r` out at the angle `a` (clockwise from the right) is, on the top or the bottom.
    fn at(&self, a: f32, r: f32, top: bool) -> [f32; 2] {
        let (x, z, y) = (r * a.cos(), r * a.sin(), if top { self.half } else { -self.half });
        let near = 1.0 / (1.0 - (y * self.sin + z * self.cos) / self.eye);
        let up = (y * self.cos - z * self.sin + self.above) * near;
        [self.by[0] + x * near * self.scale, self.by[1] - up * self.scale]
    }

    /// The side of a slice from the angle `a` on over `sweep`, as far as it shows: pieces, with
    /// how light they are.
    fn side(&self, a: f32, sweep: f32) -> Vec<([[f32; 2]; 4], f32)> {
        let n = (sweep / 0.05).ceil().max(1.0);
        let piece = |i: usize| {
            // (Each goes a bit into the next, so nothing shows through between them.)
            let [from, to] = [a + sweep * i as f32 / n, a + sweep * ((i as f32 + 1.2) / n).min(1.0)];
            let on = [self.at(from, 1.0, true), self.at(to, 1.0, true), self.at(to, 1.0, false), self.at(from, 1.0, false)];
            let shows = (on[1][0] - on[0][0]) * (on[2][1] - on[0][1]) - (on[1][1] - on[0][1]) * (on[2][0] - on[0][0]) < 0.0;
            let x = ((from + to) / 2.0).cos();
            shows.then_some((on, if x < 0.0 { 0.555 - 0.345 * x } else { (0.555 - 0.365 * x).max(0.391) }))
        };
        (0..n as usize).filter_map(piece).collect()
    }
}

/// The automatic colour of the `i`th of `n` series or points: past six accents, they come in as many
/// shades as it takes, from dark to light (measured in Word).
fn auto_color(accents: &[u32; 6], i: usize, n: usize) -> u32 {
    let c = accents[i % 6];
    let by = (i / 6 + 1) as f32 / (n.saturating_sub(1) / 6 + 2) as f32 * 1.4 - 0.7;
    if n <= 6 {
        return c;
    }
    let part = |shift: u32| {
        let v = ((c >> shift) & 0xFF) as f32 / 255.0;
        let v = if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        let v = if by < 0.0 { v * (1.0 + by) } else { 1.0 - (1.0 - v) * (1.0 - by) };
        let v = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        ((v * 255.0).round() as u32) << shift
    };
    part(24) | part(16) | part(8) | c & 0xFF
}

/// `c` with the light on it.
fn lit(c: u32, light: f32) -> u32 {
    [24, 16, 8].iter().fold(c & 0xFF, |out, &k| out | ((((c >> k) & 0xFF) as f32 * light).min(255.0) as u32) << k)
}

/// How light a cylinder is from one side to the other, against its colour.
const ROUND: [f32; 16] = [0.48, 0.71, 0.815, 0.89, 0.947, 0.995, 1.026, 1.053, 1.063, 1.058, 1.037, 1.01, 0.979, 0.92, 0.847, 0.741];

/// Room Word leaves inside a chart's edges, in points (all of this geometry is measured in Word).
const MARGIN: f32 = 11.0;
/// How far labels may go into that margin, and a title's box from what's next to it.
const REACH: f32 = 4.5;
/// How far a box seen by an eye keeps from the edges of a flat plot, of the chart's width and height.
const EYED: [f32; 2] = [0.0133, 0.012];

fn text_w(s: &str, face: Face) -> f32 {
    face.width(s)
}

fn line_h(face: Face) -> f32 {
    face.line()
}

/// The widths of the lines `s` takes in `room`.
fn wrapped(s: &str, face: Face, room: f32) -> Vec<f32> {
    let mut lines = vec![0.0f32];
    for word in s.split_whitespace() {
        let (w, last) = (text_w(word, face), lines.last_mut().unwrap());
        let with = *last + text_w(" ", face) + w;
        if *last == 0.0 {
            *last = w;
        } else if with <= room {
            *last = with;
        } else {
            lines.push(w);
        }
    }
    lines
}

/// `s` cut to `room` with dots after it: between words, or in a word that's too long itself.
fn cut(s: &str, face: Face, room: f32) -> String {
    if text_w(s, face) <= room {
        return s.into();
    }
    let ends = |word: bool| s.char_indices().map(|(i, _)| i).filter(move |i| !word || s[*i..].starts_with(' '));
    let fits = |i: &usize| text_w(&s[..*i], face) <= room;
    let end = ends(true).filter(fits).last().filter(|i| *i > 0).or_else(|| ends(false).filter(fits).last());
    format!("{}{DOTS}", &s[..end.unwrap_or(0)])
}

const DOTS: &str = "...";

/// An axis' title.
struct AxisTitle<'a> {
    text: String,
    face: Face<'a>,
    color: u32,
    style: (bool, bool),
    /// Degrees clockwise.
    rot: f32,
    /// Its top left corner, when it was put somewhere by hand.
    at: Option<[f32; 2]>,
    overlay: bool,
    /// Where its lines wrap, how wide they get, and their height together.
    room: f32,
    w: f32,
    h: f32,
}

impl<'a> AxisTitle<'a> {
    /// The title of an axis up a chart's side or along its bottom, in a chart of `w` by `h`.
    fn of(ax: Option<&'a El>, side: bool, [w, h]: [f32; 2], color: ColorFn, (auto, fonts): (Face<'a>, [&'a str; 2]), (auto_ink, auto_overlay): (u32, bool)) -> Option<AxisTitle<'a>> {
        let t = ax?.child("c:title")?;
        let props = t.child("c:tx").or(t.child("c:txPr"));
        let text = t.child("c:tx").map(rich_text).unwrap_or_else(|| "Axis Title".into());
        let (auto, auto_bold) = title_face(t, auto.sized(10.0));
        let (face, ink, bold, italic) = text_style(props, color, auto, fonts);
        let rot = props.and_then(|p| p.find("a:bodyPr")).and_then(|b| b.int("rot")).map(|r| r as f32 / 60_000.0).filter(|r| r.abs() <= 90.0);
        let rot = rot.unwrap_or(if side { -90.0 } else { 0.0 });
        // Its lines get most of the chart's length, or little across it.
        let upright = rot.abs() < 45.0;
        let room = match (side, upright) {
            (true, true) => w * 0.2,
            (true, false) => h * 0.8,
            (false, true) => w * 0.8,
            (false, false) => h * 0.2,
        } - 6.0;
        let lines = wrapped(&text, face, room);
        let overlay = overlays(t, auto_overlay);
        Some(AxisTitle {
            face,
            color: ink.unwrap_or(auto_ink),
            style: (bold || auto_bold, italic),
            rot,
            at: manual_at(t),
            overlay,
            room,
            w: lines.iter().fold(0.0, |a, b| a.max(*b)),
            h: lines.len() as f32 * face.title_line(),
            text,
        })
        .filter(|t| !t.text.is_empty())
    }

    /// The width and height of its box as it's turned.
    fn extent(&self) -> [f32; 2] {
        let (sin, cos) = self.rot.to_radians().sin_cos();
        let (w, h) = (self.w + 6.0, self.h + 3.0);
        [(w * cos).abs() + (h * sin).abs(), (w * sin).abs() + (h * cos).abs()]
    }

    /// Draws it centred on a point, or where it was put by hand.
    fn draw(&self, cv: &mut Canvas, [cx, cy]: [f32; 2]) {
        let [w, h] = self.extent();
        let [cx, cy] = self.at.map_or([cx, cy], |[x, y]| [x * cv.w + w / 2.0, y * cv.h + h / 2.0]);
        cv.styled_text(&self.text, [cx - self.room / 2.0, cy - self.h / 2.0, self.room, self.h], self.face, self.color, self.style, Align::Center);
        if let Some(p) = cv.parts.last_mut() {
            p.rot = self.rot.rem_euclid(360.0);
        }
    }
}

fn fmt_num(v: f64, step: f64) -> String {
    if (v - v.round()).abs() < 1e-9 && step >= 1.0 {
        return format!("{}", v.round() as i64);
    }
    let dec = (-step.log10().floor()).clamp(0.0, 6.0) as usize;
    // Excel's General format shows no trailing zeros (4.5, 4, 3.5).
    let s = format!("{v:.dec$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s }
}

/// Whether a format code shows dates: a day, month or year letter outside quotes and escapes.
fn is_date_code(code: &str) -> bool {
    let mut quoted = false;
    let mut chars = code.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            '\\' => {
                chars.next();
            }
            'd' | 'D' | 'm' | 'M' | 'y' | 'Y' if !quoted => return true,
            _ => {}
        }
    }
    false
}

/// Formats an Excel date serial (1900 system) with a date format code's day, month and year.
fn fmt_date(serial: f64, code: &str) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    // Days since 1970-01-01 (serial 25569), then the civil date (Hinnant's algorithm).
    let z = serial.floor() as i64 - 25569 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    let mut out = String::new();
    let mut chars = code.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        if c == '"' {
            quoted = !quoted;
            continue;
        }
        if quoted {
            out.push(c);
            continue;
        }
        let lower = c.to_ascii_lowercase();
        if c == '\\' {
            out.extend(chars.next());
            continue;
        }
        if !matches!(lower, 'd' | 'm' | 'y') {
            out.push(c);
            continue;
        }
        // A run of the same letter: its length picks the form (m, mm, mmm, mmmm; yy, yyyy).
        let mut run = 1;
        while chars.peek().is_some_and(|n| n.to_ascii_lowercase() == lower) {
            chars.next();
            run += 1;
        }
        match (lower, run) {
            ('d', 1) => out.push_str(&d.to_string()),
            ('d', _) => out.push_str(&format!("{d:02}")),
            ('m', 1) => out.push_str(&m.to_string()),
            ('m', 2) => out.push_str(&format!("{m:02}")),
            ('m', 3) => out.push_str(&MONTHS[m as usize - 1][..3]),
            ('m', _) => out.push_str(MONTHS[m as usize - 1]),
            ('y', 1 | 2) => out.push_str(&format!("{:02}", y.rem_euclid(100))),
            _ => out.push_str(&y.to_string()),
        }
    }
    out
}

/// Formats an axis value using an Excel/OOXML `c:numFmt/@formatCode` (currency, percent,
/// thousands separators, fixed decimals), falling back to `fmt_num` for `General`.
fn fmt_num_fmt(v: f64, step: f64, code: Option<&str>) -> String {
    let Some(raw) = code.filter(|c| !c.is_empty() && !c.eq_ignore_ascii_case("general")) else {
        return fmt_num(v, step);
    };
    if is_date_code(raw) {
        return fmt_date(v, raw);
    }
    // Take the positive (first) section of multi-section format codes.
    let sec = raw.split(';').next().unwrap_or(raw);
    if let Some((_, exponent)) = sec.split_once('E').or_else(|| sec.split_once('e')) {
        let decimals = sec
            .split_once('.')
            .map(|(_, frac)| frac.chars().take_while(|&c| c == '0' || c == '#').count())
            .unwrap_or(0);
        let scientific = format!("{:.*E}", decimals, v);
        if let Some((mantissa, exp)) = scientific.split_once('E') {
            let power: i32 = exp.parse().unwrap_or(0);
            let sign = if exponent.starts_with('-') {
                if power < 0 { "-" } else { "" }
            } else if power < 0 {
                "-"
            } else {
                "+"
            };
            let width = exponent.chars().skip(1).take_while(|&c| c == '0').count().max(1);
            return format!("{mantissa}E{sign}{:0width$}", power.abs(), width = width);
        }
    }
    let is_pct = sec.contains('%');
    let v_scaled = if is_pct { v * 100.0 } else { v };
    let currency = ["$", "€", "£", "¥"].into_iter().find(|sym| sec.contains(sym));
    let group_sep = format_group_separator(sec);
    let grouping = group_sep.is_some();
    let dec = sec
        .split_once('.')
        .map(|(_, frac)| frac.chars().take_while(|&c| c == '0' || c == '#').count())
        .unwrap_or(0);
    let neg = v_scaled < -1e-12;
    let abs = v_scaled.abs();
    let num = if dec > 0 { format!("{abs:.dec$}") } else { format!("{}", abs.round() as i64) };
    let num = if grouping {
        let (int_p, frac_p) = num.split_once('.').map_or((num.as_str(), ""), |(a, b)| (a, b));
        let mut grouped = String::with_capacity(int_p.len() + int_p.len() / 3);
        for (i, ch) in int_p.chars().rev().enumerate() {
            if i > 0 && i % 3 == 0 {
                grouped.push(group_sep.unwrap_or(','));
            }
            grouped.push(ch);
        }
        let int_s: String = grouped.chars().rev().collect();
        if frac_p.is_empty() { int_s } else { format!("{int_s}.{frac_p}") }
    } else {
        num
    };
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    if let Some(sym) = currency {
        out.push_str(sym);
    }
    out.push_str(&num);
    if is_pct {
        out.push('%');
    }
    out
}

/// A comma outside an escape is Excel's grouping placeholder; an escaped separator is literal
/// (for example, Word's `#\٬##0` format uses U+066C in its saved chart XML).
fn format_group_separator(code: &str) -> Option<char> {
    let mut escaped = false;
    let mut quoted = false;
    for ch in code.chars() {
        if escaped {
            escaped = false;
            if matches!(ch, ',' | '٬' | '\u{00A0}' | '\u{202F}' | ' ') {
                return Some(ch);
            }
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            quoted = !quoted;
        } else if !quoted && ch == ',' {
            return Some(',');
        }
    }
    None
}

fn chart_num_format(num_fmt: Option<&El>, source_code: Option<&str>) -> Option<String> {
    let num_fmt = num_fmt?;
    let code = num_fmt.attr("formatCode")?;
    if num_fmt.attr("sourceLinked") == Some("0") {
        Some(code.to_owned())
    } else {
        Some(source_code.unwrap_or(code).to_owned())
    }
}

fn source_num_format(series: &El) -> Option<String> {
    series
        .child("c:val")
        .or_else(|| series.child("c:yVal"))
        .and_then(|v| v.child("c:numRef"))
        .and_then(|r| r.child("c:numCache"))
        .and_then(|c| c.child("c:formatCode"))
        .map(El::text)
        .filter(|s| !s.is_empty())
}

/// Computes `(minus, plus)` half-widths for error bars at index `i` of `s`.
fn error_deltas(s: &Series, eb: &ErrBars, i: usize, v: f64) -> (f64, f64) {
    let (m, p) = match eb.val_type.as_str() {
        "percentage" => {
            let d = v.abs() * eb.val / 100.0;
            (d, d)
        }
        "stdDev" | "stdErr" => {
            let vals: Vec<f64> = s.vals.iter().flatten().copied().collect();
            let n = vals.len().max(1) as f64;
            let mean = vals.iter().sum::<f64>() / n;
            let var = vals.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
            let sd = var.sqrt();
            let d = if eb.val_type == "stdErr" { sd / n.sqrt() } else { sd * eb.val.max(1.0) };
            (d, d)
        }
        "cust" => (
            eb.minus.get(i).copied().unwrap_or(0.0).abs(),
            eb.plus.get(i).copied().unwrap_or(0.0).abs(),
        ),
        _ => (eb.val.abs(), eb.val.abs()),
    };
    match eb.bar_type.as_str() {
        "plus" => (0.0, p),
        "minus" => (m, 0.0),
        _ => (m, p),
    }
}

/// Ordinary least squares fit `(a, b)` for `y = a + b * x`.
fn ols(pts: &[(f64, f64)]) -> Option<(f64, f64)> {
    if pts.len() < 2 {
        return None;
    }
    let n = pts.len() as f64;
    let sx: f64 = pts.iter().map(|p| p.0).sum();
    let sy: f64 = pts.iter().map(|p| p.1).sum();
    let sxx: f64 = pts.iter().map(|p| p.0 * p.0).sum();
    let sxy: f64 = pts.iter().map(|p| p.0 * p.1).sum();
    let denom = n * sxx - sx * sx;
    if denom.abs() < 1e-12 {
        return None;
    }
    let b = (n * sxy - sx * sy) / denom;
    let a = (sy - b * sx) / n;
    Some((a, b))
}

/// Evaluates a trendline model `(linear | exp | log | power)` over `samples` x-values.
fn fit_trendline(kind: &str, data: &[(f64, f64)], xs: &[f64]) -> Vec<(f64, f64)> {
    match kind {
        "exp" => {
            let tr: Vec<(f64, f64)> = data.iter().filter(|p| p.1 > 0.0).map(|p| (p.0, p.1.ln())).collect();
            let Some((a, b)) = ols(&tr) else { return Vec::new() };
            xs.iter().map(|&x| (x, (a + b * x).exp())).collect()
        }
        "log" => {
            let tr: Vec<(f64, f64)> = data.iter().filter(|p| p.0 > 0.0).map(|p| (p.0.ln(), p.1)).collect();
            let Some((a, b)) = ols(&tr) else { return Vec::new() };
            xs.iter().filter(|&&x| x > 0.0).map(|&x| (x, a + b * x.ln())).collect()
        }
        "power" => {
            let tr: Vec<(f64, f64)> = data.iter().filter(|p| p.0 > 0.0 && p.1 > 0.0).map(|p| (p.0.ln(), p.1.ln())).collect();
            let Some((a, b)) = ols(&tr) else { return Vec::new() };
            xs.iter().filter(|&&x| x > 0.0).map(|&x| (x, (a + b * x.ln()).exp())).collect()
        }
        _ => {
            let Some((a, b)) = ols(data) else { return Vec::new() };
            xs.iter().map(|&x| (x, a + b * x)).collect()
        }
    }
}

/// A "nice" axis: (min, max, step), honoring explicit OOXML `c:scaling/c:min`, `c:max`, and `c:majorUnit`.
fn nice_axis(lo: f64, hi: f64) -> (f64, f64, f64) {
    let (lo, hi) = (lo.min(0.0), hi.max(0.0));
    let span = (hi - lo).max(1e-9);
    let raw = span / 5.0;
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let step = mag * if norm <= 1.0 { 1.0 } else if norm <= 2.0 { 2.0 } else if norm <= 2.5 { 2.5 } else if norm <= 5.0 { 5.0 } else { 10.0 };
    ((lo / step).floor() * step, (hi / step).ceil() * step, step)
}

/// Excel's automatic value axis: from zero unless the data sit in the top sixth of their range
/// (then half the data's spread below them), a 5% headroom above, and the finest 1-2-5 major unit
/// that makes at most `fit` intervals (see [`interval_fit`]). A 3-D chart has no headroom (`head`).
fn excel_axis(lo: f64, hi: f64, fit: usize, head: f64) -> (f64, f64, f64) {
    let (mut min, max) = if lo >= 0.0 && hi > 0.0 {
        let min = if hi > lo && (hi - lo) / hi <= 1.0 / 6.0 + 1e-12 { lo - (hi - lo) / 2.0 } else { 0.0 };
        (min, hi + head * (hi - min))
    } else if hi <= 0.0 && lo < 0.0 {
        let max = if hi > lo && (hi - lo) / -lo <= 1.0 / 6.0 + 1e-12 { hi + (hi - lo) / 2.0 } else { 0.0 };
        (lo - head * (max - lo), max)
    } else {
        (lo - head * (hi - lo), hi + head * (hi - lo))
    };
    if lo >= 0.0 && min < 0.0 {
        min = 0.0;
    }
    match major_unit(min, max, fit) {
        Some(step) => ((min / step + 1e-9).floor() * step, (max / step - 1e-9).ceil() * step, step),
        None => nice_axis(lo, hi),
    }
}

/// How many intervals an automatic value axis may have at most in a chart `room` points tall (wide
/// for a horizontal axis) without its titles and legend: one per `each` points after `ends` of them
/// and the chart's margins, up to 10, however much of that the plot takes (measured in Word).
fn interval_fit(room: f32, each: f32, ends: f32) -> usize {
    ((room - 22.0) / each - ends).floor().clamp(1.0, 10.0) as usize
}

/// The finest 1-2-5 major unit that makes at most `fit` intervals from `min` to `max`.
fn major_unit(min: f64, max: f64, fit: usize) -> Option<f64> {
    let span = (max - min).max(1e-12);
    let fit = fit as f64;
    let mut mag = 10f64.powf((span / fit).log10().floor() - 1.0);
    for _ in 0..40 {
        for k in [1.0, 2.0, 5.0] {
            let step = k * mag;
            let n = (max / step - 1e-9).ceil() - (min / step + 1e-9).floor();
            if n <= fit {
                return Some(step);
            }
        }
        mag *= 10.0;
    }
    None
}

fn axis_scale(lo: f64, hi: f64, ax: Option<&El>, fit: usize, head: f64) -> (f64, f64, f64) {
    let (auto_min, auto_max, auto_step) = excel_axis(lo, hi, fit, head);
    let Some(ax) = ax else { return (auto_min, auto_max, auto_step) };
    let exp_min = ax.child("c:scaling").and_then(|s| val(s, "c:min")).and_then(|v| v.parse::<f64>().ok());
    let exp_max = ax.child("c:scaling").and_then(|s| val(s, "c:max")).and_then(|v| v.parse::<f64>().ok());
    let exp_unit = val(ax, "c:majorUnit").and_then(|v| v.parse::<f64>().ok()).filter(|&u| u > 0.0);
    // Below a fixed maximum the minimum is that of data reaching up to it (measured in Word).
    let auto_min = match exp_max {
        Some(max) if lo >= 0.0 && max > lo => {
            let min = if (max - lo) / max <= 1.0 / 6.0 + 1e-12 { (lo - (max - lo) / 2.0).max(0.0) } else { 0.0 };
            major_unit(min, max, fit).map_or(auto_min, |step| (min / step + 1e-9).floor() * step)
        }
        _ => auto_min,
    };
    let vmin = exp_min.unwrap_or(auto_min);
    let vmax = exp_max.unwrap_or(auto_max).max(vmin + 1e-9);
    // A fixed range keeps Excel's automatic major unit for its length.
    let step = exp_unit.unwrap_or_else(|| if exp_min.is_some() || exp_max.is_some() { major_unit(vmin, vmax, fit).unwrap_or(auto_step) } else { auto_step });
    (vmin, vmax, step)
}

/// Returns the bounds and major ticks for a logarithmic value axis. OOXML bounds remain
/// in data units; the automatic bounds and major unit are powers/intervals in log space.
fn log_axis_scale(
    lo: f64,
    hi: f64,
    ax: Option<&El>,
    base: f64,
) -> (f64, f64, Vec<f64>) {
    let log_base = base.ln();
    let lo_data = [lo, hi]
        .into_iter()
        .filter(|v| v.is_finite() && *v > 0.0)
        .fold(f64::INFINITY, f64::min);
    let hi_data = [lo, hi]
        .into_iter()
        .filter(|v| v.is_finite() && *v > 0.0)
        .fold(0.0, f64::max);
    let lo_data = if lo_data.is_finite() { lo_data } else { 1.0 };
    let hi_data = if hi_data > lo_data { hi_data } else { lo_data * base };
    let min = ax
        .and_then(|a| a.child("c:scaling"))
        .and_then(|s| val(s, "c:min"))
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| *v > 0.0)
        .unwrap_or_else(|| base.powf((lo_data.ln() / log_base).floor()));
    let max = ax
        .and_then(|a| a.child("c:scaling"))
        .and_then(|s| val(s, "c:max"))
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| *v > min)
        .unwrap_or_else(|| base.powf((hi_data.ln() / log_base).ceil()));
    let major = ax
        .and_then(|a| val(a, "c:majorUnit"))
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| *v > 0.0)
        .unwrap_or(1.0);
    let start = (min.ln() / log_base - 1e-9).ceil();
    let end = (max.ln() / log_base + 1e-9).floor();
    let mut ticks = Vec::new();
    let mut power = start;
    while power <= end && ticks.len() < 100 {
        ticks.push(base.powf(power));
        power += major;
    }
    (min, max, ticks)
}

/// A legend above or below the plot whose entries don't fit in a row.
struct LegendGrid {
    cols: usize,
    /// The columns' width.
    pitch: f32,
    /// The width names wrap at.
    room: f32,
    row_h: f32,
    /// How far above its last line it starts.
    above: f32,
    /// How many entries it shows.
    shown: usize,
}

/// A legend entry's key: a colour swatch, or a line series' line with its marker.
enum LegendKey<'a> {
    Swatch { hollow: bool, outline: Option<Outline>, sp: Option<&'a El> },
    Line(Option<(String, f32)>),
}

impl LegendKey<'_> {
    /// How far right of it its name starts.
    fn advance(&self, lsize: f32) -> f32 {
        if matches!(self, LegendKey::Swatch { .. }) { lsize * 0.795 } else { 21.3 }
    }
}

/// Draws a legend key whose vertical centre is `cy` at `x` in colour `c`; returns its advance.
fn legend_key(cv: &mut Canvas, x: f32, cy: f32, lsize: f32, c: u32, key: &LegendKey, color: ColorFn) -> f32 {
    match key {
        LegendKey::Swatch { hollow, outline, sp } => {
            // Its outline is as wide as the series', up to a width that goes by the text's size
            // (measured in Word).
            let widest = (lsize - 2.0).floor().max(0.5) / 2.0;
            let outline = outline.map(|(c, lw, dash)| (c, lw.min(widest), dash));
            cv.outlined_rect(x, cy - lsize * 0.275, lsize * 0.55, lsize * 0.55, (!hollow).then_some(c), outline);
            cv.gradient(*sp, color);
            key.advance(lsize)
        }
        LegendKey::Line(marker) => {
            cv.line(x, cy, x + 19.2, cy, c, 2.25);
            if let Some((symbol, size)) = marker {
                draw_marker(cv, x + 9.6, cy, symbol, *size, c);
            }
            key.advance(lsize)
        }
    }
}

/// Draws a marker of `symbol` and `size` centred on (`x`, `y`).
fn draw_marker(cv: &mut Canvas, x: f32, y: f32, symbol: &str, size: f32, fill: u32) {
    let r = size / 2.0;
    match symbol {
        "square" => cv.rect(x - r, y - r, r * 2.0, r * 2.0, Some(fill), None),
        "diamond" => cv.path(format!("M{x} {} L{} {y} L{x} {} L{} {y} Z", y - r, x + r, y + r, x - r), Some(fill), None, 0.0),
        "triangle" => cv.path(format!("M{x} {} L{} {} L{} {} Z", y - r, x + r, y + r, x - r, y + r), Some(fill), None, 0.0),
        "x" => {
            cv.line(x - r, y - r, x + r, y + r, fill, 1.0);
            cv.line(x - r, y + r, x + r, y - r, fill, 1.0);
        }
        "plus" => {
            cv.line(x - r, y, x + r, y, fill, 1.0);
            cv.line(x, y - r, x, y + r, fill, 1.0);
        }
        "dash" => cv.line(x - r, y, x + r, y, fill, r.max(1.0) * 0.8),
        _ => {
            // Circles (and symbols not drawn here): a 24-sided polygon.
            let n = 24;
            let mut d = String::new();
            for k in 0..=n {
                let a = std::f32::consts::TAU * k as f32 / n as f32;
                d.push_str(&format!("{}{} {} ", if k == 0 { "M" } else { "L" }, x + r * a.cos(), y + r * a.sin()));
            }
            d.push('Z');
            cv.path(d, Some(fill), None, 0.0);
        }
    }
}

/// Builds an SVG path through `pts`; when `smooth` is true and there are ≥3 points, emits
/// Catmull-Rom cubic Bezier segments matching Excel/Word smooth line charts.
fn line_path(pts: &[(f32, f32)], smooth: bool) -> String {
    if pts.is_empty() {
        return String::new();
    }
    let mut d = format!("M{} {} ", pts[0].0, pts[0].1);
    if !smooth || pts.len() < 3 {
        for &(x, y) in &pts[1..] {
            d.push_str(&format!("L{x} {y} "));
        }
        return d;
    }
    let n = pts.len();
    for i in 0..n - 1 {
        let p0 = if i == 0 { pts[0] } else { pts[i - 1] };
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = if i + 2 < n { pts[i + 2] } else { pts[n - 1] };
        let c1x = p1.0 + (p2.0 - p0.0) / 6.0;
        let c1y = p1.1 + (p2.1 - p0.1) / 6.0;
        let c2x = p2.0 - (p3.0 - p1.0) / 6.0;
        let c2y = p2.1 - (p3.1 - p1.1) / 6.0;
        d.push_str(&format!("C{c1x} {c1y} {c2x} {c2y} {} {} ", p2.0, p2.1));
    }
    d
}

/// Office 2016+ ChartEx (`cx:chartSpace`) renderer: currently supports `waterfall` charts.
fn chartex_parts(cs: &El, w: f32, h: f32, color: ColorFn, accents: [u32; 6], fonts: [&str; 2]) -> Vec<ShapePart> {
    let mut cv = Canvas { w, h, parts: Vec::new() };
    let Some(chart) = cs.child("cx:chart") else { return cv.parts };
    let Some(plot) = chart.child("cx:plotArea").and_then(|p| p.child("cx:plotAreaRegion")) else { return cv.parts };
    let Some(ser) = plot.child("cx:series") else { return cv.parts };
    if ser.attr("layoutId") != Some("waterfall") {
        return cv.parts;
    }
    let data_id = ser.child("cx:dataId").and_then(|d| d.attr("val")).unwrap_or("0");
    let data = cs
        .child("cx:chartData")
        .and_then(|cd| cd.children_named("cx:data").find(|d| d.attr("id").unwrap_or("0") == data_id).or_else(|| cd.child("cx:data")));
    let Some(data) = data else { return cv.parts };
    let mut cats: Vec<String> = Vec::new();
    let mut vals: Vec<f64> = Vec::new();
    if let Some(sd) = data.child("cx:strDim") {
        let mut pts = Vec::new();
        sd.find_all("cx:pt", &mut pts);
        let mapped: Vec<(usize, String)> = pts.into_iter().map(|p| (p.int("idx").unwrap_or(0).max(0) as usize, p.text())).collect();
        cats = dense(mapped);
    }
    if let Some(nd) = data.child("cx:numDim") {
        let mut pts = Vec::new();
        nd.find_all("cx:pt", &mut pts);
        let mapped: Vec<(usize, f64)> = pts.into_iter().map(|p| (p.int("idx").unwrap_or(0).max(0) as usize, p.text().trim().parse::<f64>().unwrap_or(0.0))).collect();
        vals = dense(mapped);
    }
    if vals.is_empty() {
        return cv.parts;
    }
    let mut subtotals: Vec<usize> = Vec::new();
    if let Some(st) = ser.child("cx:layoutPr").and_then(|l| l.child("cx:subtotals")) {
        for idx in st.children_named("cx:idx") {
            if let Some(i) = idx.int("val") {
                subtotals.push(i.max(0) as usize);
            }
        }
    }
    let mut top = h * 0.05;
    if let Some(t) = chart.child("cx:title") {
        let title_txt = t.child("cx:tx").map(rich_text).unwrap_or_default();
        if !title_txt.is_empty() {
            let (face, c, bold, italic) = text_style(t.child("cx:tx").or(t.child("cx:txPr")), color, Face::new(fonts[0], 14.0), fonts);
            let th = face.size * 1.4;
            cv.styled_text(&title_txt, [w * 0.025, h * 0.03, w * 0.95, th], face, c.unwrap_or(INK), (bold || t.child("cx:tx").is_none(), italic), Align::Center);
            top = h * 0.03 + th + h * 0.02;
        }
    }
    // Compute running-sum intervals `(start, end, is_subtotal)` for each bar.
    let mut bars: Vec<(f64, f64, bool)> = Vec::with_capacity(vals.len());
    let mut running = 0.0f64;
    let (mut lo, mut hi) = (0.0f64, 0.0f64);
    for (i, &v) in vals.iter().enumerate() {
        let is_sub = subtotals.contains(&i);
        let (a, b) = if is_sub {
            let total = if v.abs() > 1e-12 { v } else { running };
            running = total;
            (0.0, total)
        } else {
            let a = running;
            running += v;
            (a, running)
        };
        lo = lo.min(a).min(b);
        hi = hi.max(a).max(b);
        bars.push((a, b, is_sub));
    }
    let (vmin, vmax, step) = nice_axis(lo, if hi <= lo { lo + 1.0 } else { hi });
    let asize = 9.0;
    let aface = Face::new(fonts[0], asize);
    let label_w = [vmin, vmax].iter().map(|v| fmt_num(*v, step).len()).max().unwrap_or(1) as f32 * asize * 0.6 + asize * 1.2;
    let cat_h = asize * 1.8;
    let px = w * 0.05 + label_w;
    let py = top;
    let pw = (w * 0.90 - label_w).max(16.0);
    let ph = (h - top - cat_h - h * 0.05).max(16.0);
    let vpos = |v: f64| py + ph - ((v - vmin) / (vmax - vmin)) as f32 * ph;
    let mut v = vmin;
    let mut guard = 0;
    while v <= vmax + step * 0.5 && guard < 40 {
        let y = vpos(v);
        cv.line(px, y, px + pw, y, GRID, 0.75);
        cv.text(&fmt_num(v, step), px - label_w, y - asize * 0.75, label_w - asize * 0.4, asize * 1.5, aface, INK, false, Align::Right);
        v += step;
        guard += 1;
    }
    let zero = vpos(0.0f64.clamp(vmin, vmax));
    cv.line(px, zero, px + pw, zero, AXIS, 0.75);
    let n = bars.len();
    let slot = pw / n as f32;
    let bw = slot * 0.62;
    let mut prev_end_y: Option<(f32, f32)> = None;
    for (i, &(a, b, is_sub)) in bars.iter().enumerate() {
        let x = px + slot * i as f32 + (slot - bw) / 2.0;
        let (y0, y1) = (vpos(a.clamp(vmin, vmax)), vpos(b.clamp(vmin, vmax)));
        let fill = if is_sub {
            accents[2]
        } else if b >= a {
            accents[0]
        } else {
            accents[1]
        };
        cv.rect(x, y0.min(y1), bw, (y1 - y0).abs().max(1.0), Some(fill), None);
        if let Some((px1, py1)) = prev_end_y {
            cv.dashed_path(format!("M{px1} {py1} L{x} {py1}"), AXIS, 0.75);
        }
        prev_end_y = Some((x + bw, y1));
        let name = cats.get(i).cloned().unwrap_or_else(|| (i + 1).to_string());
        cv.text(&name, px + slot * i as f32, py + ph + asize * 0.3, slot, asize * 1.4, aface, INK, false, Align::Center);
    }
    cv.parts
}

/// Where a manual layout puts something's top left corner, as shares of the chart.
fn manual_at(e: &El) -> Option<[f32; 2]> {
    let m = e.child("c:layout")?.child("c:manualLayout")?;
    let f = |k: &str| val(m, k).and_then(|v| v.parse::<f32>().ok());
    Some([f("c:x")?, f("c:y")?])
}

fn manual(e: Option<&El>) -> Option<[f32; 4]> {
    let m = e?.child("c:layout")?.child("c:manualLayout")?;
    let g = |n: &str| m.child(n).and_then(|c| c.attr("val")).and_then(|v| v.parse::<f32>().ok());
    Some([g("c:x")?, g("c:y")?, g("c:w").unwrap_or(0.0), g("c:h").unwrap_or(0.0)])
}

/// Extracts editable [`ChartData`] from a `c:chartSpace` element.
pub(super) fn extract_chart_data(cs: &El, part_path: Option<String>) -> Option<ChartData> {
    let chart = cs.child("c:chart")?;
    let plot = chart.child("c:plotArea")?;
    let group = plot.elements().find(|e| {
        matches!(
            e.name.as_str(),
            "c:barChart" | "c:bar3DChart" | "c:lineChart" | "c:line3DChart" | "c:areaChart" | "c:pieChart" | "c:pie3DChart" | "c:doughnutChart"
        )
    })?;
    let kind = match group.name.as_str() {
        "c:barChart" | "c:bar3DChart" => {
            if val(group, "c:barDir").as_deref() == Some("bar") { "bar" } else { "col" }
        }
        "c:lineChart" | "c:line3DChart" => "line",
        "c:pieChart" | "c:pie3DChart" | "c:doughnutChart" => "pie",
        _ => "col",
    };
    let title = chart.child("c:title").and_then(|t| t.child("c:tx")).map(rich_text).unwrap_or_default();
    let mut categories: Vec<String> = Vec::new();
    let mut series: Vec<(String, Vec<f64>)> = Vec::new();
    for (si, s) in group.children_named("c:ser").enumerate() {
        let name = s
            .child("c:tx")
            .map(|t| {
                cache(Some(t))
                    .into_iter()
                    .next()
                    .map(|p| p.1)
                    .or_else(|| t.child("c:v").map(|v| v.text()))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| rich_text(t))
            })
            .unwrap_or_else(|| format!("Series{}", si + 1));
        let cats = dense(cache(s.child("c:cat").or_else(|| s.child("c:xVal"))));
        if cats.len() > categories.len() {
            categories = cats;
        }
        let vals: Vec<f64> = dense(
            cache(s.child("c:val").or_else(|| s.child("c:yVal")))
                .into_iter()
                .map(|(i, v)| (i, v.trim().parse::<f64>().unwrap_or(0.0)))
                .collect(),
        );
        series.push((name, vals));
    }
    if series.is_empty() {
        return None;
    }
    Some(ChartData {
        kind: kind.into(),
        title,
        categories,
        series,
        part_path: part_path.map(Into::into),
        dirty: false,
    })
}

/// What a chart gets from its document.
#[derive(Clone, Copy, Default)]
pub(super) struct Look<'a> {
    /// The theme's thinnest line, for what has no line of its own.
    pub line: Option<(u32, f32)>,
    /// The theme's fonts for body text and headings; `None` for a new chart.
    pub fonts: Option<[&'a str; 2]>,
    /// It's a file of Word 2007, whose titles and legends take room unless they say otherwise.
    pub old: bool,
}

/// The chart as drawing parts, in a `w`×`h` point box. `accents` are the theme's accent colours.
pub(super) fn chart_parts(cs: &El, w: f32, h: f32, color: ColorFn, accents: [u32; 6]) -> Vec<ShapePart> {
    themed_chart_parts(cs, w, h, color, accents, Look::default())
}

/// The chart as drawing parts, in a `w`×`h` point box. `accents` are the theme's accent colours.
pub(super) fn themed_chart_parts<'a>(cs: &'a El, w: f32, h: f32, color: ColorFn, accents: [u32; 6], look: Look<'a>) -> Vec<ShapePart> {
    let (theme_line, old) = (look.line, look.old);
    let fonts = look.fonts.unwrap_or(["Calibri"; 2]);
    if cs.name == "cx:chartSpace" || cs.child("cx:chart").is_some() {
        return chartex_parts(cs, w, h, color, accents, fonts);
    }
    let mut cv = Canvas { w, h, parts: Vec::new() };
    let Some(chart) = cs.child("c:chart") else { return cv.parts };
    let Some(plot) = chart.child("c:plotArea") else { return cv.parts };
    // Chart background.
    // Text without a colour is black, in charts read from a document.
    let ink = if look.fonts.is_some() { 0x000000FF } else { INK };
    let (bg_fill, bg_line) = sp_pr_style(cs.child("c:spPr"), color);
    // The background is white unless the chart space gives it a fill of its own (measured in Word).
    let bg_fill = bg_fill.or_else(|| {
        cs.child("c:spPr")
            .is_none_or(|p| ["a:noFill", "a:solidFill", "a:gradFill", "a:pattFill", "a:blipFill"].iter().all(|f| p.child(f).is_none()))
            .then_some(0xFFFFFFFF)
    });
    let bg_line = if bg_line.is_none() { line_of(Some(cs), color, theme_line).map(|(c, w)| (c, w, LineDash::Solid)) } else { bg_line };
    let filled = |sp: Option<&El>| sp.is_some_and(|p| p.child("a:gradFill").is_some() || p.child("a:pattFill").is_some());
    if bg_fill.is_some() || bg_line.is_some() || filled(cs.child("c:spPr")) {
        cv.styled_rect(0.0, 0.0, w, h, bg_fill, bg_line);
        cv.gradient(cs.child("c:spPr"), color);
    }
    let (plot_fill, plot_line) = sp_pr_style(plot.child("c:spPr"), color);
    // The first chart group we draw, and its series.
    let groups: Vec<&El> = plot.elements().filter(|e| matches!(e.name.as_str(), "c:barChart" | "c:bar3DChart" | "c:lineChart" | "c:line3DChart" | "c:areaChart" | "c:area3DChart" | "c:pieChart" | "c:pie3DChart" | "c:ofPieChart" | "c:doughnutChart" | "c:scatterChart" | "c:bubbleChart" | "c:radarChart" | "c:stockChart" | "c:surfaceChart" | "c:surface3DChart")).collect();
    let group = groups.first().copied();
    let Some(group) = group else { return cv.parts };
    let kind = match group.name.as_str() {
        "c:barChart" | "c:bar3DChart" => {
            if val(group, "c:barDir").as_deref() == Some("bar") {
                Kind::Bar
            } else {
                Kind::Col
            }
        }
        "c:lineChart" | "c:line3DChart" | "c:stockChart" => Kind::Line,
        "c:areaChart" | "c:area3DChart" => Kind::Area,
        "c:doughnutChart" => Kind::Doughnut,
        "c:scatterChart" | "c:bubbleChart" => Kind::Scatter,
        "c:radarChart" => Kind::Radar,
        "c:surfaceChart" | "c:surface3DChart" => Kind::Surface,
        _ => Kind::Pie,
    };
    let grouping = val(group, "c:grouping").unwrap_or_else(|| "clustered".into());
    let total: usize = groups.iter().map(|g| g.children_named("c:ser").count()).sum();
    // The bars of a single series vary too, also if that isn't said (measured in Word).
    let vary = val(group, "c:varyColors").map_or(look.fonts.is_some(), |v| v == "1" || v == "true") && (matches!(kind, Kind::Pie | Kind::Doughnut) || look.fonts.is_some() && matches!(kind, Kind::Col | Kind::Bar) && total == 1);
    // A group's series, coloured from accent `first` on.
    let read_series = |group: &'a El, kind: Kind, first: usize| -> Vec<Series<'a>> {
    let mut series: Vec<Series> = Vec::new();
    for (si, s) in group.children_named("c:ser").enumerate() {
        let si = si + first;
        let group_smooth = group.child("c:smooth").is_some_and(|e| e.attr("val") != Some("0"))
            || matches!(val(group, "c:scatterStyle").as_deref(), Some("smooth" | "smoothMarker"));
        // Automatic markers follow Excel's sequence: circle, square, triangle, diamond.
        let auto_symbol = ["circle", "square", "triangle", "diamond"][si % 4];
        // A line that doesn't say is smooth, with a marker of 7pt from another sequence (measured in Word).
        let line = kind == Kind::Line && group.name != "c:stockChart" && !old;
        let (auto_symbol, auto_size) = if line && s.child("c:marker").is_none() { (["diamond", "square", "triangle", "x"][si % 4], 7.0) } else { (auto_symbol, 5.0) };
        let mut ser = Series { sp: s.child("c:spPr"), markers: matches!(kind, Kind::Line | Kind::Scatter | Kind::Radar), smooth: group_smooth || line, marker: auto_symbol.into(), marker_size: auto_size, ..Default::default() };
        let source_num_fmt = source_num_format(s);
        ser.num_fmt = chart_num_format(
            s.child("c:dLbls").and_then(|d| d.child("c:numFmt")),
            source_num_fmt.as_deref(),
        )
        .or_else(|| {
            chart_num_format(
                group.child("c:dLbls").and_then(|d| d.child("c:numFmt")),
                source_num_fmt.as_deref(),
            )
        });
        // A series with no name of its own is "Series1", with no space (measured in Word).
        ser.name = s
            .child("c:tx")
            .map(|t| {
                cache(Some(t))
                    .into_iter()
                    .next()
                    .map(|p| p.1)
                    .or_else(|| t.child("c:v").map(|v| v.text()))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| rich_text(t))
            })
            .unwrap_or_else(|| format!("Series{}", si + 1));
        ser.named = s.child("c:tx").is_some();
        // Numeric categories show in their cached format, so a date column shows its dates.
        let cat_code = s.child("c:cat").and_then(|c| c.child("c:numRef")).and_then(|r| r.child("c:numCache")).and_then(|n| n.child("c:formatCode")).map(|f| f.text());
        ser.cats = dense(
            cache(s.child("c:cat").or_else(|| s.child("c:xVal")))
                .into_iter()
                .map(|(i, v)| match (&cat_code, v.trim().parse::<f64>()) {
                    (Some(code), Ok(serial)) if is_date_code(code) => (i, fmt_date(serial, code)),
                    _ => (i, v),
                })
                .collect(),
        );
        let vals = s.child("c:val").or_else(|| s.child("c:yVal"));
        ser.vals = dense(cache(vals).into_iter().map(|(i, v)| (i, v.trim().parse::<f64>().ok())).collect());
        if kind == Kind::Scatter {
            ser.xs = dense(cache(s.child("c:xVal")).into_iter().map(|(i, v)| (i, v.trim().parse::<f64>().unwrap_or(i as f64))).collect());
            ser.sizes = dense(cache(s.child("c:bubbleSize")).into_iter().map(|(i, v)| (i, v.trim().parse::<f64>().unwrap_or(0.0))).collect());
            if !ser.sizes.is_empty() {
                ser.markers = false;
            }
        }
        let accent = auto_color(&accents, si, total);
        let sp = s.child("c:spPr");
        ser.color = sp.and_then(|p| p.child("a:solidFill")).and_then(color).or(Some(accent));
        ser.line = sp.and_then(|p| p.child("a:ln")).and_then(|l| l.child("a:solidFill")).and_then(color);
        ser.outline = sp_pr_style(sp, color).1;
        ser.hollow = sp.is_some_and(|p| p.child("a:noFill").is_some());
        // (Left out, it's on; measured in Word.)
        if s.child("c:invertIfNegative").is_none_or(|e| !matches!(e.attr("val"), Some("0" | "false"))) {
            ser.invert = Some(sp.and_then(|p| p.child("a:ln")).and_then(|l| l.int("w")).map_or(0.75, |w| w as f32 / 12_700.0));
        }
        if sp.and_then(|p| p.child("a:ln")).is_some_and(|l| l.child("a:noFill").is_some()) && kind == Kind::Line {
            ser.color = None;
        }
        let explosion = |e: &El| Some(val(e, "c:explosion")?.parse::<f32>().ok()?.clamp(0.0, 400.0) / 100.0);
        ser.explosion = explosion(s).unwrap_or(0.0);
        for d in s.children_named("c:dPt") {
            let idx = d.int("c:idx").or_else(|| d.child("c:idx").and_then(|i| i.int("val"))).unwrap_or(0).max(0) as usize;
            ser.explosions.extend(explosion(d).map(|e| (idx, e)));
            if let Some(p) = d.child("c:spPr") {
                ser.point_sp.push((idx, p));
            }
            if let Some(c) = d.child("c:spPr").and_then(|p| p.child("a:solidFill")).and_then(color) {
                ser.points.push((idx, c));
            }
            if let Some(p) = d.child("c:spPr").filter(|p| p.child("a:ln").is_some()) {
                ser.point_outlines.push((idx, sp_pr_style(Some(p), color).1));
            }
        }
        if let Some(dl) = s.child("c:dLbls") {
            for l in dl.children_named("c:dLbl") {
                let idx = l.child("c:idx").and_then(|i| i.int("val")).unwrap_or(0).max(0) as usize;
                if let Some(t) = l.child("c:tx").filter(|t| t.child("c:rich").is_some()) {
                    let value = ser.vals.get(idx).copied().flatten().unwrap_or(0.0);
                    let total: f64 = ser.vals.iter().flatten().filter(|v| **v > 0.0).sum();
                    ser.labels.push((idx, label_text(t, value, total, ser.num_fmt.as_deref())));
                }
            }
        }
        if let Some(m) = s.child("c:marker") {
            match val(m, "c:symbol").as_deref() {
                Some("none") => ser.markers = false,
                Some("auto") | None => {}
                Some(symbol) => ser.marker = symbol.into(),
            }
            ser.marker_size = val(m, "c:size").and_then(|v| v.parse::<f32>().ok()).unwrap_or(5.0).clamp(2.0, 72.0);
            ser.marker_color = m.child("c:spPr").and_then(|p| p.child("a:solidFill")).and_then(color);
        }
        if let Some(sm) = s.child("c:smooth") {
            ser.smooth = sm.attr("val") != Some("0");
        }
        if let Some(eb) = s.child("c:errBars") {
            let bar_type = val(eb, "c:errBarType").unwrap_or_else(|| "both".into());
            let val_type = val(eb, "c:errValType").unwrap_or_else(|| "fixedVal".into());
            let v = val(eb, "c:val").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0);
            let plus = dense(cache(eb.child("c:plus")).into_iter().map(|(i, s)| (i, s.trim().parse::<f64>().unwrap_or(0.0))).collect());
            let minus = dense(cache(eb.child("c:minus")).into_iter().map(|(i, s)| (i, s.trim().parse::<f64>().unwrap_or(0.0))).collect());
            let cap = val(eb, "c:noEndCap").as_deref() != Some("1");
            let col = eb.child("c:spPr").and_then(|p| p.child("a:ln")).and_then(|l| l.child("a:solidFill")).and_then(color);
            ser.err_bars = Some(ErrBars { bar_type, val_type, val: v, plus, minus, cap, color: col });
        }
        for tl in s.children_named("c:trendline") {
            let kind = val(tl, "c:trendlineType").unwrap_or_else(|| "linear".into());
            let col = tl.child("c:spPr").and_then(|p| p.child("a:ln")).and_then(|l| l.child("a:solidFill")).and_then(color);
            ser.trendlines.push(Trendline { kind, color: col });
        }
        series.push(ser);
    }
    series
    };
    let mut series = read_series(group, kind, 0);
    // Combination charts: line groups after a column or area group share its axes.
    // Lines on another value axis than the columns' go on a secondary axis at the right.
    let val_axis = |g: &El| g.children_named("c:axId").last().and_then(|a| a.attr("val")).map(str::to_owned);
    let mut overlay: Vec<Series> = Vec::new();
    let mut secondary: Vec<bool> = Vec::new();
    if matches!(kind, Kind::Col | Kind::Area) {
        for g in groups.iter().skip(1).filter(|g| matches!(g.name.as_str(), "c:lineChart" | "c:line3DChart")) {
            let more = read_series(g, Kind::Line, series.len() + overlay.len());
            let gone = |id: &str| plot.children_named("c:valAx").any(|a| val(a, "c:axId").as_deref() == Some(id) && val(a, "c:delete").is_some_and(|v| v == "1"));
            let second = val_axis(g).is_some_and(|id| val_axis(group).as_ref() != Some(&id) && !gone(&id));
            secondary.extend(std::iter::repeat_n(second, more.len()));
            overlay.extend(more);
        }
    }
    // Scatter plots can be split across several chart groups while sharing the same
    // x/y axes (for example, a measured response and its -3 dB reference line).
    if kind == Kind::Scatter {
        for g in groups.iter().skip(1).filter(|g| g.name == group.name) {
            series.extend(read_series(g, kind, series.len()));
        }
    }
    if series.is_empty() {
        return cv.parts;
    }
    if vary {
        let s = &mut series[0];
        let n = s.vals.len().max(s.cats.len());
        let own = s.sp.and_then(|p| p.child("a:solidFill")).and_then(color);
        for i in 0..n {
            if !s.points.iter().any(|p| p.0 == i) {
                s.points.push((i, own.unwrap_or_else(|| auto_color(&accents, i, n))));
            }
        }
    }
    let first_ser = group.children_named("c:ser").next();
    let group_dlbls = group.child("c:dLbls");
    let ser_dlbls = first_ser.and_then(|s| s.child("c:dLbls"));
    let dlbl_val = |tag: &str| {
        ser_dlbls
            .and_then(|d| val(d, tag))
            .or_else(|| group_dlbls.and_then(|d| val(d, tag)))
    };
    // What the labels of a document don't mention they show, but for those of Word 2007 (measured in
    // Word). (We only leave room for it in files without a theme, which rarely mean it.)
    let labels = ser_dlbls.or(group_dlbls).filter(|_| look.fonts.is_some() && !old);
    let unsaid = labels.is_some_and(|d| val(d, "c:delete").is_none_or(|v| v == "0"));
    let shows = |tag: &str| dlbl_val(tag).map_or(unsaid && (theme_line.is_some() || tag == "c:showBubbleSize"), |v| v == "1" || v == "true");
    let show_val = shows("c:showVal");
    let show_pct = shows("c:showPercent") && matches!(kind, Kind::Pie | Kind::Doughnut);
    let show_cat = shows("c:showCatName");
    let show_ser = shows("c:showSerName");
    let show_leaders = dlbl_val("c:showLeaderLines").is_some_and(|v| v == "1");
    let dlbl_pos = dlbl_val("c:dLblPos").unwrap_or_else(|| "bestFit".into());
    let dlbl_sep = ser_dlbls
        .and_then(|d| d.child("c:separator"))
        .or_else(|| group_dlbls.and_then(|d| d.child("c:separator")))
        .map(El::text)
        .unwrap_or_else(|| ", ".into());
    let leader_style = ser_dlbls
        .and_then(|d| d.child("c:leaderLines"))
        .or_else(|| group_dlbls.and_then(|d| d.child("c:leaderLines")))
        .and_then(|l| sp_pr_style(l.child("c:spPr"), color).1);

    // Title.
    let mut top = MARGIN;
    // What the title and a legend above or below leave of the height, also if they're over the plot.
    let mut room_h = h;
    let mut title_h = 0.0;
    // Text takes the chart's size if it has none of its own.
    let (base_face, base_color, ..) = text_style(cs.child("c:txPr"), color, Face::new(fonts[0], 10.0), fonts);
    let ink = base_color.unwrap_or(ink);
    if let Some(t) = chart.child("c:title") {
        // A fifth larger than the chart's text, if that has a size (measured in Word).
        let sized = cs.child("c:txPr").and_then(|t| t.find("a:defRPr")).is_some_and(|p| p.attr("sz").is_some());
        let title_size = if sized { base_face.size * 1.2 } else { 10.0 };
        // A title without text shows its series' name for a single series, else Word's placeholder.
        let text = t.child("c:tx").map(rich_text).unwrap_or_else(|| if series.len() == 1 && series[0].named { series[0].name.clone() } else { "Chart Title".into() });
        let (auto, auto_bold) = title_face(t, base_face.sized(title_size));
        let (face, c, bold, italic) = text_style(t.child("c:tx").or(t.child("c:txPr")), color, auto, fonts);
        let room = w * 0.8 - 6.0;
        let lines = wrapped(&text, face, room);
        let th = lines.len() as f32 * face.title_line();
        // A manual layout places its box's top left corner, but inside the chart; otherwise it's
        // centred at the top. Its lines are centred and it leaves the plot the same room either way
        // (measured in Word).
        let (x, y) = match manual_at(t) {
            Some([x, y]) => {
                let text = lines.iter().fold(0.0f32, |a, b| a.max(*b));
                let left = (x * w).min(w - text - 6.0).max(0.0);
                (left + 3.0 + (text - room) / 2.0, y * h + 1.5)
            }
            None => (w * 0.1 + 3.0, 7.4),
        };
        // Only an unformatted default title is bold; one with text properties follows them.
        let bold = bold || (t.child("c:tx").is_none() && t.child("c:txPr").is_none());
        cv.styled_text(&text, [x, y, room, th], face, c.unwrap_or(ink), (bold || auto_bold, italic), Align::Center);
        title_h = th + 9.0;
        if !overlays(t, !old) {
            top += th + 9.0;
        }
    }

    // Legend.
    let legend = chart.child("c:legend");
    let pos = legend.and_then(|l| val(l, "c:legendPos")).unwrap_or_else(|| "r".into());
    let deleted: Vec<usize> = legend.map(|l| l.children_named("c:legendEntry").filter(|e| e.child("c:delete").and_then(|d| d.attr("val")).is_some_and(|v| v == "1")).filter_map(|e| e.child("c:idx").and_then(|i| i.int("val"))).map(|v| v as usize).collect()).unwrap_or_default();
    // A surface's legend has its heights, so they're needed first.
    let surface_axis = |tag: &str| plot.child(tag);
    let value_code = |group: &El| {
        let source = group.children_named("c:ser").find_map(source_num_format);
        chart_num_format(surface_axis("c:valAx").and_then(|a| a.child("c:numFmt")), source.as_deref())
    };
    let surface = (kind == Kind::Surface).then(|| {
        let code = value_code(group);
        let ax = surface_axis("c:valAx");
        let face = text_style(ax.and_then(|a| a.child("c:txPr")), color, base_face, fonts).0;
        let [beside, below] = match pos.as_str() {
            _ if legend.is_none() => [0.0, 0.0],
            "b" | "t" => [0.0, line_h(base_face) + 11.85],
            _ => [36.0, 0.0],
        };
        let room = [MARGIN, top, w - 2.0 * MARGIN - face.size * 2.1 - beside, h - top - MARGIN - face.size * 1.4 - below];
        surface::Bands::of(chart, group, ax, &series, &accents, (face, code.as_deref()), room, color)
    });
    let mut entries: Vec<(String, u32, LegendKey)> = if let Some(bands) = &surface {
        bands.entries().into_iter().enumerate().filter(|(i, _)| !deleted.contains(i)).map(|(_, e)| e).collect()
    } else if vary || series.len() == 1 && matches!(kind, Kind::Pie | Kind::Doughnut) {
        let s = &series[0];
        // Points without categories are numbered.
        let names: Vec<String> = if s.cats.is_empty() && look.fonts.is_some() { (1..=s.vals.len()).map(|n| n.to_string()).collect() } else { s.cats.clone() };
        names.iter().enumerate().filter(|(i, c)| !deleted.contains(i) && !c.is_empty()).map(|(i, c)| {
            let outline = s.point_outlines.iter().find(|p| p.0 == i).map_or(s.outline, |p| p.1);
            (c.clone(), s.points.iter().find(|p| p.0 == i).map(|p| p.1).unwrap_or(accents[i % 6]), LegendKey::Swatch { hollow: s.hollow, outline, sp: s.point_sp.iter().find(|p| p.0 == i).map(|p| p.1) })
        }).collect()
    } else {
        // Line and scatter series (without bubble sizes) show their line and marker in the key.
        let primary_line = matches!(kind, Kind::Line) || kind == Kind::Scatter;
        let keyed = series.iter().map(|s| (s, primary_line && s.sizes.is_empty())).chain(overlay.iter().map(|s| (s, true)));
        keyed
            .enumerate()
            .filter(|(i, _)| !deleted.contains(i))
            .map(|(_, (s, line))| {
                let key = if line { LegendKey::Line(s.markers.then(|| (s.marker.clone(), s.marker_size))) } else { LegendKey::Swatch { hollow: s.hollow, outline: s.outline, sp: s.sp } };
                (s.name.clone(), s.color.or(s.line).unwrap_or(accents[0]), key)
            })
            .collect()
    };
    // Names go the way the bars do: up from the bottom.
    let side_legend = matches!(pos.as_str(), "r" | "l" | "tr");
    if kind == Kind::Bar && grouping == "clustered" && !vary || kind == Kind::Col && grouping != "clustered" && grouping != "standard" && side_legend || surface.is_some() && side_legend {
        entries.reverse();
    }
    let (lface, lcolor, ..) = text_style(legend.and_then(|l| l.child("c:txPr")), color, base_face, fonts);
    let lsize = lface.size;
    let mut plot_box = [MARGIN, top, w - 2.0 * MARGIN, h - top - MARGIN];
    if legend.is_some() && !entries.is_empty() {
        let ml = manual(legend);
        let entry_h = if ml.is_some() { lsize * 1.5 } else { line_h(lface) };
        let key_w = entries[0].2.advance(lsize);
        // Names wrap when they'd take more than a third of the chart.
        let name_room = (w * 0.3).max(lsize * 4.0);
        let names: Vec<Vec<f32>> = entries.iter().map(|e| wrapped(&e.0, lface, name_room)).collect();
        let name_w = names.iter().flatten().fold(0.0f32, |a, b| a.max(*b));
        let row_h = if ml.is_some() { entry_h } else { entry_h + 5.86 };
        let rows: Vec<f32> = names.iter().map(|l| if ml.is_some() { row_h } else { row_h + (l.len() - 1) as f32 * entry_h }).collect();
        let longest = name_w + key_w;
        let all: f32 = rows.iter().sum();
        // A manual legend's box decides: entries stack when the box is taller than it is wide.
        let vertical = match ml {
            Some(m) if m[2] > 0.0 && m[3] > 0.0 => m[3] * h > m[2] * w,
            _ => matches!(pos.as_str(), "r" | "l" | "tr") || ml.is_some_and(|m| m[3] > 0.0 && m[3] * h > row_h * 1.8),
        };
        // They're centred as if each had one line, any others going up from there.
        let singles = row_h * entries.len() as f32;
        let middle = (h + top - MARGIN + singles) / 2.0 + 2.4 - all;
        let (lx, ly, lw) = match (ml, pos.as_str()) {
            (Some(m), _) => (m[0] * w, m[1] * h, if m[2] > 0.0 { m[2] * w } else { longest }),
            (None, "b") => (0.0, h - 9.5 - entry_h, w),
            (None, "t") => (0.0, top - 2.55, w),
            (None, "tr") => (w - 10.0 - longest, top - 2.55, longest),
            (None, "l") => (10.7, middle, longest),
            _ => (w - 10.0 - longest, middle, longest),
        };
        let overlay_legend = legend.is_some_and(|l| overlays(l, !old));
        // Entries across: what each takes besides its name, with some of it before its key. A row of
        // them is a fifth wider than they are, up to nine tenths of the chart, the rest shared out
        // around them. More go in rows of columns as wide as the widest, as many as there need to
        // be; what would take more than about half the height isn't shown (measured in Word).
        let cell = if key_w == 21.3 { 24.0 } else { lsize * 1.1 };
        let pad = cell - key_w + 0.4;
        let all_w: f32 = entries.iter().map(|e| text_w(&e.0, lface) + cell).sum();
        let gap = (all_w * 0.2).min(w * 0.9 - all_w).max(0.0) / (entries.len() + 1) as f32;
        let grid = (all_w > w * 0.9 + 1.0 && !vertical && ml.is_none()).then(|| {
            let room = w * 0.9 - cell;
            let names: Vec<Vec<f32>> = entries.iter().map(|e| wrapped(&e.0, lface, room)).collect();
            let pitch = names.iter().flatten().fold(0.0f32, |a, b| a.max(*b)) + cell;
            let fit = (((w * 0.9 - 1.2) / pitch) as usize).clamp(1, entries.len());
            let rows = entries.len().div_ceil(fit);
            let cols = entries.len().div_ceil(rows);
            // (The last row is as high as what's in it, the others as the highest of all.)
            let more = |names: &[Vec<f32>]| (names.iter().map(Vec::len).max().unwrap_or(1) - 1) as f32 * entry_h;
            let last = more(&names[(rows - 1) * cols..]);
            let row_h = row_h + more(&names);
            let most = (((h * 0.5 + 12.0) / row_h) as usize).max(1);
            let above = if rows > most { most as f32 * row_h } else { (rows - 1) as f32 * row_h + last };
            LegendGrid { cols, pitch, room, row_h, above, shown: most * cols }
        });
        if vertical {
            let mut y = ly;
            for ((name, c, key), row) in entries.iter().zip(&rows) {
                let (slot_h, text_h) = match ml {
                    Some(m) if m[3] > 0.0 => ((m[3] * h / entries.len() as f32).max(row_h), row_h),
                    Some(_) => (row_h, row_h),
                    None => (*row, row - row_h + entry_h),
                };
                let top = if ml.is_some() { y + (slot_h - text_h) / 2.0 } else { y };
                let adv = legend_key(&mut cv, lx, top + entry_h * 0.5 + lsize * 0.05, lsize, *c, key, color);
                let room = if ml.is_some() { (lw - adv).max(lsize * 4.0) } else { name_w + 1.0 };
                cv.text(name, lx + adv, top, room, text_h, lface, lcolor.unwrap_or(ink), false, Align::Left);
                y += slot_h;
            }
        } else {
            // Entries sit across a manual box, spaced evenly horizontally and centred vertically.
            let ly = match ml {
                Some(m) if m[3] > 0.0 => ly + ((m[3] * h - row_h) / 2.0).max(0.0),
                _ => ly,
            };
            if ml.is_some_and(|m| m[2] > 0.0) {
                let cwidths: Vec<f32> = entries
                    .iter()
                    .map(|(name, _, key)| text_w(name, lface) + key.advance(lsize))
                    .collect();
                let sum_cw: f32 = cwidths.iter().sum();
                let gap = ((lw - sum_cw) / (entries.len() as f32 + 1.0)).max(lsize * 0.8);
                let mut x = lx + if lw > sum_cw { gap } else { ((lw - sum_cw) / 2.0).max(0.0) };
                for ((name, c, key), cw) in entries.iter().zip(cwidths) {
                    let adv = legend_key(&mut cv, x, ly + row_h * 0.5 + lsize * 0.05, lsize, *c, key, color);
                    cv.text(name, x + adv, ly, (cw - adv + lsize).max(lsize * 2.0), row_h, lface, lcolor.unwrap_or(ink), false, Align::Left);
                    x += cw + gap;
                }
            } else if let Some(g) = &grid {
                let left = (lw - g.pitch * g.cols as f32) / 2.0 + pad;
                let ly = match pos.as_str() {
                    "t" => ly,
                    _ => ly + 1.5 - g.above,
                };
                for (i, (name, c, key)) in entries.iter().take(g.shown).enumerate() {
                    let (x, y) = (left + (i % g.cols) as f32 * g.pitch, ly + (i / g.cols) as f32 * g.row_h);
                    let adv = legend_key(&mut cv, x, y + entry_h * 0.5 + lsize * 0.05, lsize, *c, key, color);
                    let lines = wrapped(name, lface, g.room).len() as f32;
                    cv.text(name, x + adv, y, if lines > 1.0 { g.room } else { text_w(name, lface) + 1.0 }, lines * entry_h, lface, lcolor.unwrap_or(ink), false, Align::Left);
                }
            } else {
                let mut x = (lw - all_w - gap * (entries.len() - 1) as f32) / 2.0 + pad;
                for (name, c, key) in &entries {
                    let adv = legend_key(&mut cv, x, ly + entry_h * 0.5 + lsize * 0.05, lsize, *c, key, color);
                    let name_w = text_w(name, lface);
                    cv.text(name, x + adv, ly, name_w + 1.0, entry_h, lface, lcolor.unwrap_or(ink), false, Align::Left);
                    x += name_w + cell + gap;
                }
            }
        }
        let across = match &grid {
            Some(g) => g.above + row_h + 4.5,
            None => line_h(lface) + 11.85,
        };
        if matches!(pos.as_str(), "b" | "t") {
            room_h -= across;
        }
        if !overlay_legend {
            let side_w = longest + if key_w == 21.3 { 14.65 } else { 12.25 + 0.276 * lsize };
            match pos.as_str() {
                "b" => plot_box[3] -= across,
                "t" => {
                    plot_box[1] += across;
                    plot_box[3] -= across;
                }
                "l" => {
                    plot_box[0] += side_w;
                    plot_box[2] -= side_w;
                }
                _ => plot_box[2] -= side_w,
            }
            if pos == "tr" {
                plot_box[1] += all;
                plot_box[3] -= all + 6.0;
            }
        }
    }
    room_h -= title_h;
    if let Some(m) = manual(Some(plot)).filter(|m| m[2] > 0.0 && m[3] > 0.0) {
        plot_box = [m[0] * w, m[1] * h, m[2] * w, m[3] * h];
    }
    let [px, py, pw, ph] = plot_box;
    let (dface, dcolor, ..) = text_style(
        ser_dlbls
            .and_then(|d| d.child("c:txPr"))
            .or_else(|| group_dlbls.and_then(|d| d.child("c:txPr"))),
        color,
        base_face,
        fonts,
    );
    let dsize = dface.size;

    match kind {
        Kind::Surface => {
            let Some(bands) = &surface else { return cv.parts };
            // Its lines are black in charts without a style.
            let styled = cs.child("c:style").is_some() || cs.child("mc:AlternateContent").is_some();
            let theme_line = theme_line.map(|(c, w)| (if styled { c } else { 0x000000FF }, w));
            let axis = |tag: &str, line: Option<(u32, f32)>| {
                let ax = surface_axis(tag);
                let (face, ink_of, ..) = text_style(ax.and_then(|a| a.child("c:txPr")), color, base_face, fonts);
                let gone = ax.and_then(|a| val(a, "c:delete")).is_some_and(|v| v == "1");
                surface::Axis { ax, line: if gone { None } else { line_of(ax, color, line) }, face, ink: ink_of.unwrap_or(ink) }
            };
            let along = theme_line.or(Some((AXIS, 0.75)));
            let code = value_code(group);
            let grid = surface_axis("c:valAx").and_then(|a| a.child("c:majorGridlines"));
            let drawn = surface::Surface {
                chart,
                group,
                series: &series,
                bands,
                axes: [axis("c:catAx", along), axis("c:valAx", theme_line), axis("c:serAx", along)],
                code: code.as_deref(),
                grid: grid.and_then(|g| line_of(Some(g), color, theme_line.or(Some((GRID, 0.75))))),
                ticks: match () {
                    _ if theme_line.is_none() => "none",
                    _ if old => "out",
                    _ => "cross",
                },
                floor: theme_line.or(Some((GRID, 0.75))),
                manual: manual(Some(plot)).is_some_and(|m| m[2] > 0.0 && m[3] > 0.0),
            };
            drawn.draw(&mut cv, plot_box, color);
        }
        Kind::Pie | Kind::Doughnut => {
            if plot_fill.is_some() || plot_line.is_some() {
                cv.styled_rect(px, py, pw, ph, plot_fill, plot_line);
            }
            let s = &series[0];
            let total: f64 = s.vals.iter().flatten().filter(|v| **v > 0.0).sum();
            if total <= 0.0 {
                return cv.parts;
            }
            // (The size of bubbles is a label too, if an empty one.)
            let has = |l: &El| l.child("c:delete").is_none() && ["c:showVal", "c:showPercent", "c:showCatName", "c:showSerName", "c:showBubbleSize"].iter().any(|t| val(l, t).is_none_or(|v| v == "1"));
            let some = unsaid && ser_dlbls.is_some_and(|d| d.children_named("c:dLbl").any(has));
            let has_labels = show_val || show_pct || show_cat || show_ser || shows("c:showBubbleSize") || some || !s.labels.is_empty();
            let manual_plot = manual(Some(plot)).filter(|m| m[2] > 0.0 && m[3] > 0.0).is_some();
            let has_chrome = chart.child("c:title").is_some() || (legend.is_some() && !entries.is_empty());
            let (cx, cy) = if !manual_plot && !has_chrome {
                (w / 2.0, h / 2.0)
            } else {
                (px + pw / 2.0, py + ph / 2.0)
            };
            let hole = if kind == Kind::Doughnut { val(group, "c:holeSize").and_then(|v| v.parse::<f32>().ok()).filter(|v| *v >= 10.0).unwrap_or(50.0) / 100.0 } else { 0.0 };
            // Word insets unlabelled pie charts by 11 pt from the chart frame and leaves outside or
            // bestFit labels a sixteenth of the chart's height at each side.
            let base_r = if manual_plot {
                pw.min(ph) / 2.0
            } else {
                (pw.min(ph) / 2.0).min((w.min(h) - 22.0).max(16.0) / 2.0)
            };
            let r = if !manual_plot && hole == 0.0 && has_labels && matches!(dlbl_pos.as_str(), "outEnd" | "bestFit") {
                (base_r * 0.875 - 1.375).max(8.0)
            } else {
                base_r
            };
            let less = if manual_plot { 0.0 } else { base_r - r };
            // Slices pulled out leave room for it if the whole series is; one that's further out than
            // that goes no further than the chart's edge (measured in Word).
            let r = r / (1.0 + s.explosion);
            let disc = (group.name == "c:pie3DChart").then(|| Disc::of(chart, [px + less, py + less, pw - 2.0 * less, ph - 2.0 * less]));
            let first = disc.as_ref().map_or_else(|| val(group, "c:firstSliceAng").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0), |d| d.first);
            let mut a0 = (first - 90.0).to_radians();
            let own_line = |sp: Option<&'a El>| sp.and_then(|p| p.child("a:ln"));
            let pale_lines = cs.children_named("c:style").chain(cs.child("mc:AlternateContent").and_then(|a| a.find("c:style"))).filter_map(|e| e.int("val")).any(|n| (9..=16).contains(&n));
            let mut slice_labels: Vec<(f32, f32, String, [f32; 2])> = Vec::new();
            for (i, v) in s.vals.iter().enumerate() {
                let v = v.unwrap_or(0.0).max(0.0);
                if v <= 0.0 {
                    continue;
                }
                let sweep = (v / total) as f32 * std::f32::consts::TAU;
                let a1 = a0 + sweep;
                let n = ((sweep / 0.05).ceil() as usize).max(2);
                let pt = |a: f32, rr: f32| (cx + rr * a.cos(), cy + rr * a.sin());
                let out = s.explosions.iter().find(|p| p.0 == i).map_or(s.explosion, |p| p.1) * r;
                let (dx, dy) = ((a0 + sweep / 2.0).cos(), (a0 + sweep / 2.0).sin());
                let (cx, cy) = if out > 0.0 && disc.is_none() {
                    let rim = (0..=n).map(|k| pt(a0 + sweep * k as f32 / n as f32, r)).chain([(cx, cy)]);
                    let room = |at: f32, by: f32, to: f32| if by > 0.001 { (to - at) / by } else if by < -0.001 { at / -by } else { f32::MAX };
                    let out = rim.fold(out, |o, (x, y)| o.min(room(x, dx, w - 0.4)).min(room(y, dy, h - 0.4))).max(0.0);
                    (cx + dx * out, cy + dy * out)
                } else {
                    (cx, cy)
                };
                let pt = |a: f32, rr: f32| (cx + rr * a.cos(), cy + rr * a.sin());
                // The rim is cubic arcs of at most 90°, split from the slice's own start
                // (in outside_long_data_label the 315° slice, starting at -45°, is four
                // cubics ending at 45°, 135°, 225° and 270°, as Word draws it).
                let arc = |d: &mut String, from: f32, to: f32, rr: f32| {
                    let quarter = std::f32::consts::FRAC_PI_2;
                    let step = if to > from { quarter } else { -quarter };
                    let mut cuts = vec![from];
                    let mut q = from + step;
                    while (to - q) * step > 0.0001 {
                        cuts.push(q);
                        q += step;
                    }
                    cuts.push(to);
                    for w in cuts.windows(2) {
                        let (a, b) = (w[0], w[1]);
                        let k = 4.0 / 3.0 * ((b - a) / 4.0).tan() * rr;
                        let (x0, y0) = pt(a, rr);
                        let (x1, y1) = pt(b, rr);
                        d.push_str(&format!("C{} {} {} {} {x1} {y1} ", x0 - k * a.sin(), y0 + k * a.cos(), x1 + k * b.sin(), y1 - k * b.cos()));
                    }
                };
                let mut d = String::new();
                let (x, y) = pt(a0, r);
                d.push_str(&format!("M{x} {y} "));
                arc(&mut d, a0, a1, r);
                if hole > 0.0 {
                    let (x, y) = pt(a1, r * hole);
                    d.push_str(&format!("L{x} {y} "));
                    arc(&mut d, a1, a0, r * hole);
                } else {
                    d.push_str(&format!("L{cx} {cy} "));
                }
                d.push('Z');
                let fill = s.points.iter().find(|p| p.0 == i).map(|p| p.1).unwrap_or(if vary { accents[i % 6] } else { s.color.unwrap_or(accents[0]) });
                let outline = s.point_outlines.iter().find(|p| p.0 == i).map_or(s.outline, |p| p.1);
                let paint = s.point_sp.iter().find(|p| p.0 == i).map(|p| p.1).or(s.sp);
                if let Some(disc) = &disc {
                    // (Lines are half as wide.)
                    let line = outline.map_or((None, 0.0), |o| (Some(o.0), o.1 / 2.0));
                    let pieces = disc.side(a0, sweep);
                    // (A gradient's end is that of the side.)
                    let end = paint.and_then(|p| p.child("a:gradFill")).and_then(|g| super::read::dml_gradient(g, color).0).and_then(|g| g.stops.last().map(|s| s.1));
                    for (on, light) in &pieces {
                        cv.path(outline_of(on), Some(lit(end.unwrap_or(fill), *light)), None, 0.0);
                    }
                    if let (Some(c), Some((first, _)), Some((last, _))) = (line.0, pieces.first(), pieces.last()) {
                        let rim: Vec<[f32; 2]> = pieces.iter().map(|p| p.0[3]).chain([last[2]]).collect();
                        let rim: String = rim.iter().map(|[x, y]| format!("L{x} {y} ")).collect();
                        cv.path(format!("M{} {} {rim}L{} {}", first[0][0], first[0][1], last[1][0], last[1][1]), None, Some(c), line.1);
                    }
                    let mut top: Vec<[f32; 2]> = (0..=n).map(|k| disc.at(a0 + sweep * k as f32 / n as f32, 1.0, true)).collect();
                    top.push(disc.at(a0, 0.0, true));
                    cv.path(outline_of(&top), Some(fill), line.0, line.1);
                } else {
                    // Only some chart styles have lines around slices by themselves (measured in Word).
                    let auto = pale_lines.then_some((0xFFFFFFFF, 0.75, LineDash::Solid));
                    let line = outline.or(auto.filter(|_| own_line(paint).is_none()));
                    cv.path(d, Some(fill), line.map(|l| l.0), line.map_or(0.0, |l| l.1));
                    cv.last().line_dash = line.map_or(LineDash::Solid, |l| l.2);
                }
                cv.gradient(paint, color);
                let custom = s.labels.iter().find(|l| l.0 == i).map(|l| l.1.clone());
                let text = custom.or_else(|| {
                    let mut parts_txt: Vec<String> = Vec::new();
                    if show_ser && !s.name.is_empty() {
                        parts_txt.push(s.name.clone());
                    }
                    if show_cat
                        && let Some(cat) = s.cats.get(i).filter(|c| !c.is_empty())
                    {
                        parts_txt.push(cat.clone());
                    }
                    if show_val {
                        parts_txt.push(fmt_num_fmt(v, 0.01, s.num_fmt.as_deref()));
                    }
                    if show_pct {
                        parts_txt.push(format!("{:.0}%", v / total * 100.0));
                    }
                    (!parts_txt.is_empty()).then(|| parts_txt.join(&dlbl_sep))
                });
                if let Some(t) = text {
                    slice_labels.push((a0 + sweep / 2.0, sweep, t, [cx, cy]));
                }
                a0 = a1;
            }
            for (mid, sweep, t, [cx, cy]) in slice_labels {
                // A custom label's paragraphs are lines of their own.
                let longest = t.split('\n').map(|l| l.chars().count()).max().unwrap_or(0);
                let own_lines = t.split('\n').count() as f32;
                let single_w = longest as f32 * dsize * 0.52 + dsize * 0.8;
                let outside = if hole > 0.0 {
                    false
                } else {
                    match dlbl_pos.as_str() {
                        "outEnd" => true,
                        "ctr" | "inEnd" => false,
                        _ => {
                            let chord = if sweep >= std::f32::consts::PI {
                                r * 1.4
                            } else {
                                2.0 * (r * 0.72) * (sweep / 2.0).sin()
                            };
                            single_w > chord
                        }
                    }
                };
                if outside {
                    let (ux, uy) = (mid.cos(), mid.sin());
                    let gap = 6.0f32;
                    let pad = 3.0f32;
                    let (lx, lw, base_align) = if ux >= 0.15 {
                        let x = cx + (r + gap) * ux + pad;
                        let avail = (w - 4.0 - x).max(dsize * 3.0);
                        (x, single_w.min(avail), Align::Left)
                    } else if ux <= -0.15 {
                        let rx = cx + (r + gap) * ux - pad;
                        let avail = (rx - 4.0).max(dsize * 3.0);
                        let lw = single_w.min(avail);
                        ((rx - lw).max(4.0), lw, Align::Right)
                    } else {
                        let avail = (w - 8.0).max(dsize * 3.0);
                        let lw = single_w.min(avail);
                        let x = (cx + (r + gap) * ux - lw / 2.0).clamp(4.0, (w - 4.0 - lw).max(4.0));
                        (x, lw, Align::Center)
                    };
                    let wrapped = single_w > lw + 0.5;
                    let lines = own_lines
                        * if wrapped {
                            (single_w / (lw * 0.8).max(1.0)).ceil().max(1.0)
                        } else {
                            1.0
                        };
                    let lh = lines * dsize * 1.35 + 2.0;
                    let cy_lbl = cy + (r + gap) * uy + uy * (lh * 0.45);
                    let ly = (cy_lbl - lh / 2.0).clamp(2.0, (h - 2.0 - lh).max(2.0));
                    let align = if wrapped { Align::Center } else { base_align };
                    let ink = dcolor.unwrap_or(0x404040FF);
                    cv.text(&t, lx, ly, lw, lh, dface, ink, false, align);
                    if show_leaders {
                        let (rim_x, rim_y) = (cx + r * ux, cy + r * uy);
                        let near_x = rim_x.clamp(lx, lx + lw);
                        let near_y = rim_y.clamp(ly, ly + lh);
                        let dist = (near_x - rim_x).hypot(near_y - rim_y);
                        if dist > 10.0 {
                            let (lc, lw_pt, _) = leader_style.unwrap_or((0xA6A6A6FF, 0.75, LineDash::Solid));
                            cv.line(rim_x, rim_y, near_x, near_y, lc, lw_pt);
                        }
                    }
                } else {
                    let lr = if hole > 0.0 {
                        r * (1.0 + hole) / 2.0
                    } else {
                        match dlbl_pos.as_str() {
                            "ctr" => r * 0.5,
                            "inEnd" => (r - dsize * 1.4).max(r * 0.5),
                            _ => r * 0.72,
                        }
                    };
                    let (lx, ly) = disc.as_ref().map_or((cx + lr * mid.cos(), cy + lr * mid.sin()), |d| d.at(mid, lr / r, true).into());
                    let lw = longest as f32 * dsize * 0.6 + dsize;
                    let ink = dcolor.unwrap_or(if hole > 0.0 { 0x404040FF } else { 0xFFFFFFFF });
                    cv.text(&t, lx - lw / 2.0, ly - dsize * 0.75 * own_lines, lw, dsize * 1.5 * own_lines, dface, ink, false, Align::Center);
                }
            }
        }
        Kind::Col | Kind::Bar | Kind::Line | Kind::Area | Kind::Scatter => {
            let horizontal = kind == Kind::Bar;
            let stacked = grouping == "stacked" || grouping == "percentStacked";
            let percent = grouping == "percentStacked";
            let ncat = series.iter().map(|s| s.vals.len().max(s.cats.len())).max().unwrap_or(0).max(1);
            // Areas and stacked lines go on from the sum of those before, whatever its sign.
            let running = stacked && matches!(kind, Kind::Line | Kind::Area);
            // Blanks in areas and lines are zeros unless they're left as gaps, those of stacked
            // ones even then; an area's gap is a zero without a label (measured in Word).
            let blanks = val(chart, "c:dispBlanksAs").unwrap_or_else(|| "zero".into());
            if matches!(kind, Kind::Line | Kind::Area) && group.name != "c:stockChart" && (stacked || blanks == "zero" || kind == Kind::Area && blanks == "span") {
                for s in &mut series {
                    s.vals.resize(ncat, None);
                    s.vals.iter_mut().for_each(|v| *v = v.or(Some(0.0)));
                }
            }
            // Value range.
            let (mut lo, mut hi) = (0.0f64, 0.0f64);
            if stacked && kind != Kind::Scatter {
                for i in 0..ncat {
                    let (mut neg, mut pos) = (0.0, 0.0);
                    let tot: f64 = series.iter().map(|s| s.vals.get(i).copied().flatten().unwrap_or(0.0).abs()).sum::<f64>().max(1e-9);
                    for s in &series {
                        let v = s.vals.get(i).copied().flatten().unwrap_or(0.0);
                        let v = if percent { v / tot * 100.0 } else { v };
                        if running {
                            pos += v;
                            lo = lo.min(pos);
                            hi = hi.max(pos);
                        } else if v < 0.0 {
                            neg += v;
                        } else {
                            pos += v;
                        }
                    }
                    lo = lo.min(neg);
                    hi = hi.max(pos);
                }
            } else {
                // The data's own range: the automatic axis decides whether it starts at zero.
                let mut range: Option<(f64, f64)> = None;
                for v in series.iter().flat_map(|s| s.vals.iter().flatten()) {
                    range = Some(range.map_or((*v, *v), |(a, b)| (a.min(*v), b.max(*v))));
                }
                if let Some((a, b)) = range {
                    (lo, hi) = (a, b);
                }
            }
            for v in overlay.iter().zip(&secondary).filter(|(_, sec)| !**sec).flat_map(|(s, _)| s.vals.iter().flatten()) {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
            // The secondary axis's own range.
            let (mut lo2, mut hi2) = (0.0f64, 0.0f64);
            for v in overlay.iter().zip(&secondary).filter(|(_, sec)| **sec).flat_map(|(s, _)| s.vals.iter().flatten()) {
                lo2 = lo2.min(*v);
                hi2 = hi2.max(*v);
            }
            let has_secondary = secondary.iter().any(|s| *s) && !horizontal;
            if hi < lo || (hi == lo && lo == 0.0) {
                hi = lo + 1.0;
            }
            // Axes: match primary & secondary value axes by axId when present.
            let pri_val_id = val_axis(group);
            let val_axes: Vec<&El> = plot.children_named("c:valAx").collect();
            let val_ax = pri_val_id
                .as_deref()
                .and_then(|id| val_axes.iter().copied().find(|a| val(a, "c:axId").as_deref() == Some(id)))
                .or_else(|| val_axes.first().copied());
            let x_ax = if kind == Kind::Scatter {
                group
                    .children_named("c:axId")
                    .next()
                    .and_then(|id| id.attr("val"))
                    .and_then(|id| {
                        val_axes
                            .iter()
                            .copied()
                            .find(|a| val(a, "c:axId").as_deref() == Some(id))
                    })
            } else {
                None
            };
            let val_ax2 = val_axes.iter().copied().find(|&a| val_ax.is_none_or(|p| !std::ptr::eq(a, p)));
            let pri_cat_id = group.children_named("c:axId").next().and_then(|a| a.attr("val"));
            let cat_axes: Vec<&El> = plot
                .children_named("c:catAx")
                .chain(plot.children_named("c:dateAx"))
                .collect();
            let cat_ax = pri_cat_id
                .and_then(|id| cat_axes.iter().copied().find(|a| val(a, "c:axId").as_deref() == Some(id)))
                .or_else(|| cat_axes.first().copied());
            let auto_plot = manual(Some(plot)).is_none();
            // The axes up the side and along the bottom, and their titles.
            let [side_ax, foot_ax] = if horizontal { [cat_ax, val_ax] } else { [val_ax, if kind == Kind::Scatter { x_ax } else { cat_ax }] };
            let side_title = AxisTitle::of(side_ax, true, [w, h], color, (base_face, fonts), (ink, !old));
            let foot_title = AxisTitle::of(foot_ax, false, [w, h], color, (base_face, fonts), (ink, !old));
            let side_title2 = AxisTitle::of(val_ax2.filter(|_| has_secondary), true, [w, h], color, (base_face, fonts), (ink, !old));
            // The room labels and a title take beyond the plot, `labels` with the gap before them.
            let beyond = |title: &Option<AxisTitle>, side: bool, labels: Option<f32>| {
                let title = title.as_ref().filter(|t| !t.overlay).map(|t| t.extent()[!side as usize]);
                title.unwrap_or(0.0) + labels.map_or(0.0, |l| l + if title.is_some() { 1.5 } else { -REACH })
            };
            let label_style = |a: Option<&'a El>| {
                let (face, c, ..) = text_style(a.and_then(|a| a.child("c:txPr")), color, base_face, fonts);
                (face, c.unwrap_or(ink))
            };
            let (aface, a_ink) = label_style(val_ax);
            let (cface, c_ink) = label_style(if kind == Kind::Scatter { x_ax } else { cat_ax });
            let (asize, csize) = (aface.size, cface.size);
            // A vertical axis has a line of text for each interval, and a horizontal one 4 em or 1.25
            // times its widest label.
            let deep = group.name.contains("3D");
            let head = if deep { 0.0 } else { 0.05 };
            let room_h = room_h - foot_title.as_ref().filter(|t| !t.overlay).map_or(0.0, |t| t.extent()[1] + 6.0);
            let gone = |a: Option<&El>| a.and_then(|a| val(a, "c:delete")).is_some_and(|v| v == "1");
            // (The depth of a 3-D chart takes room too.)
            let tilt = Tilt::of(chart, group, matches!(kind, Kind::Col | Kind::Bar), series.len(), stacked, grouping == "standard", old);
            // An eye sees a box as deep as it has rows, for a width of all categories, or as a column
            // with the gap around it. One of rows is flatter if there are more categories than rows.
            let view = chart.child("c:view3D").filter(|v| kind == Kind::Col && deep && eyed(v));
            let rows = grouping == "standard" && (tilt.is_some() || view.is_some());
            let seen = view.map(|view| {
                let num = |e: &El, k: &str, none: f32| val(e, k).and_then(|v| v.trim_end_matches('%').parse::<f32>().ok()).unwrap_or(none);
                let (slots, nser) = (ncat as f32, series.len());
                let row = if rows { nser as f32 } else { (1.0 + num(group, "c:gapDepth", 150.0) / 100.0) / (if stacked { 1.0 } else { nser as f32 } + num(group, "c:gapWidth", 150.0) / 100.0) };
                let low = if rows { flatness(nser, ncat) } else { 1.0 };
                let high = val(view, "c:hPercent").and_then(|v| v.trim_end_matches('%').parse::<f32>().ok());
                let depth = row / slots * num(view, "c:depthPercent", 100.0) / 100.0;
                move |room: [f32; 4]| Eye::of(view, [1.0, low * high.map_or(room[3] / room[2], |v| v / 100.0), depth], room, h)
            });
            // (Of a chart that leans back, only the front counts.)
            let front = tilt.as_ref().filter(|_| !horizontal).map(|t| t.fit([0.0, 0.0, pw - asize * 1.9, room_h - 36.0], pw - asize * 1.9, ncat, false).0[3]);
            let fit_v = if gone(val_ax) { 10 } else if let Some(front) = front { interval_fit(front + 22.0, line_h(aface) * 1.11, 0.0) } else if deep { interval_fit(room_h, line_h(aface) * 1.18, 4.3) } else { interval_fit(room_h, line_h(aface), 2.0) };
            let fit_h = |lo: f64, hi: f64, ax: Option<&El>, code: Option<&str>| {
                let fit = |each: f32| interval_fit(w, each, 0.0);
                let (min, max, step) = axis_scale(lo, hi, ax, fit(asize * 4.0), head);
                let widest = [min, max, max - step].iter().map(|v| fmt_num_fmt(*v, step, code).chars().count()).max().unwrap_or(1);
                fit((asize * 4.0).max(widest as f32 * asize * 0.507 * 1.25))
            };
            let (vmin2, vmax2, step2) = axis_scale(lo2, if hi2 <= lo2 { lo2 + 1.0 } else { hi2 }, val_ax2, fit_v, head);
            let log_base = val_ax
                .and_then(|a| a.child("c:scaling"))
                .and_then(|s| val(s, "c:logBase"))
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|&b| b > 1.0);
            let source_num_fmt = group.children_named("c:ser").find_map(source_num_format);
            let num_fmt = chart_num_format(
                val_ax.and_then(|a| a.child("c:numFmt")),
                source_num_fmt.as_deref(),
            );
            let fit = if horizontal { fit_h(lo, hi, val_ax, num_fmt.as_deref()) } else { fit_v };
            let (vmin, vmax, step, ticks): (f64, f64, f64, Vec<f64>) = if let Some(base) = log_base {
                let min_pos = series
                    .iter()
                    .flat_map(|s| s.vals.iter().flatten().copied())
                    .filter(|&v| v > 0.0)
                    .fold(f64::INFINITY, f64::min);
                let max_pos = series
                    .iter()
                    .flat_map(|s| s.vals.iter().flatten().copied())
                    .filter(|&v| v > 0.0)
                    .fold(0.0f64, f64::max);
                let (lo_l, hi_l, ts) = log_axis_scale(min_pos, max_pos, val_ax, base);
                (lo_l, hi_l, 1.0, ts)
            } else {
                // A 100%-stacked chart's axis runs exactly to 100%, but on below it (measured in Word).
                let (vmin, vmax, step) = if percent && val_ax.and_then(|a| a.child("c:scaling")).and_then(|s| val(s, "c:max")).is_none() {
                    let (min, _, step) = axis_scale(lo, 100.0, val_ax, fit, if lo < 0.0 { head } else { 0.0 });
                    (if lo < 0.0 { min.max(-100.0) } else { 0.0 }, 100.0, step)
                } else {
                    axis_scale(lo, hi, val_ax, fit, head)
                };
                let mut ts = Vec::new();
                let mut v = vmin;
                let mut guard = 0;
                while v <= vmax + step * 1e-6 && guard < 50 {
                    ts.push(v);
                    v += step;
                    guard += 1;
                }
                (vmin, vmax, step, ts)
            };
            let fmt_val = |v: f64| -> String {
                if percent {
                    format!("{}%", fmt_num(v, step))
                } else {
                    fmt_num_fmt(v, step, num_fmt.as_deref())
                }
            };
            let label_pos = |a: Option<&El>| a.and_then(|a| val(a, "c:tickLblPos")).unwrap_or_else(|| "nextTo".into());
            let labelled = |a: Option<&El>| !gone(a) && label_pos(a) != "none";
            let (show_vals, show_cats) = (labelled(val_ax), labelled(if kind == Kind::Scatter { x_ax } else { cat_ax }));
            let show_vals2 = has_secondary && labelled(val_ax2);
            let tick_lbl_skip = cat_ax
                .and_then(|a| val(a, "c:tickLblSkip"))
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(1)
                .max(1);
            let grid = val_ax.map_or(Some(None), |a| a.child("c:majorGridlines").map(Some));
            let grid = grid.and_then(|g| line_of(g, color, theme_line.or(Some((GRID, 0.75)))));
            let reversed = cat_ax.and_then(|a| a.child("c:scaling")).and_then(|s| val(s, "c:orientation")).is_some_and(|v| v == "maxMin");
            // Bar charts list categories bottom-up unless reversed; others left to right.
            let flip = horizontal != reversed;
            // Axis label room (and optional `c:dTable` data table beneath non-horizontal/non-scatter charts).
            let dtable = (!horizontal && kind != Kind::Scatter).then(|| plot.child("c:dTable")).flatten();
            let dt_rows = series.len() + overlay.len();
            let dt_row_h = asize * 1.55;
            let dt_label_w = if dtable.is_some() {
                series
                    .iter()
                    .chain(overlay.iter())
                    .map(|s| s.name.chars().count())
                    .max()
                    .unwrap_or(4) as f32
                    * asize
                    * 0.55
                    + asize * 2.2
            } else {
                0.0
            };
            let cats: Vec<String> = series.iter().map(|s| s.cats.clone()).max_by_key(|c| c.len()).unwrap_or_default();
            let widest = |ticks: &mut dyn Iterator<Item = String>| ticks.map(|t| text_w(&t, aface)).fold(0.0f32, f32::max);
            let label_w = if show_vals { widest(&mut ticks.iter().map(|v| fmt_val(*v))) } else { 0.0 };
            let label_w2 = if show_vals2 { widest(&mut (0..50).map(|i| vmin2 + i as f64 * step2).take_while(|v| *v <= vmax2 + step2 * 0.5).map(|v| fmt_num(v, step2))) } else { 0.0 };
            // How far labels are from an axis up the side, and one along the bottom.
            let (gap, cat_gap) = (asize * 0.925, csize * 0.64);
            let left = beyond(&side_title, true, show_vals.then_some(label_w + gap)).max(dt_label_w);
            let right = beyond(&side_title2, true, show_vals2.then_some(label_w2 + gap));
            let est_slot = (pw - left - right).max(10.0) / ncat as f32;
            let max_cat_word_w = (0..ncat)
                .step_by(tick_lbl_skip)
                .filter_map(|i| cats.get(i))
                .flat_map(|c| c.split_whitespace())
                .map(|word| text_w(word, cface))
                .fold(0.0f32, f32::max);
            let max_cat_w = (0..ncat)
                .step_by(tick_lbl_skip)
                .filter_map(|i| cats.get(i))
                .map(|c| text_w(c, cface))
                .fold(0.0f32, f32::max);
            // The category axis may turn its labels itself (`a:bodyPr` rot, in 60000ths of a
            // degree; -60000000 is Word's "not turned"). Turned labels wrap where they would
            // take more than half the height left for plot and labels (measured in Word).
            let cat_rot = cat_ax
                .and_then(|a| a.child("c:txPr"))
                .and_then(|t| t.child("a:bodyPr"))
                .and_then(|b| b.int("rot"))
                .map(|r| r as f32 / 60_000.0)
                .filter(|r| *r != 0.0 && r.abs() <= 90.0);
            let auto_rot = !horizontal
                && kind != Kind::Scatter
                && show_cats
                && dtable.is_none()
                && (cat_rot.is_some() || auto_plot && max_cat_word_w > est_slot * tick_lbl_skip as f32);
            let s45 = std::f32::consts::FRAC_1_SQRT_2;
            // Names that don't fit are slanted, or stand upright if even those would touch and none
            // is too long for that.
            let upright = cat_rot.map_or(est_slot * (tick_lbl_skip as f32) < line_h(cface) / s45 && max_cat_w <= h * 0.5 - 23.0, |r| r.abs() >= 67.5);
            // Slanted ones are cut where they'd reach half way up the chart; the dots don't count.
            let cats: Vec<String> = if auto_rot && !upright && cat_rot.is_none() { cats.iter().map(|c| cut(c, cface, (h * 0.5 - 23.0) / s45)).collect() } else { cats };
            let cat_wrap = (cat_rot.is_some() && upright).then(|| (ph / 2.0).max(line_h(cface)));
            let max_cat_w = if let Some(cap) = cat_wrap {
                cats.iter().step_by(tick_lbl_skip).flat_map(|c| wrapped(c, cface, cap)).fold(0.0f32, f32::max)
            } else if auto_rot && !upright {
                cats.iter().step_by(tick_lbl_skip).map(|c| text_w(c.trim_end_matches(DOTS), cface)).fold(0.0f32, f32::max)
            } else {
                max_cat_w
            };
            let turned_h = if upright { max_cat_w + csize * 0.64 } else { max_cat_w * s45 + csize * 1.5 };
            // The groups of categories with several levels, and how many lines each level takes.
            let cat_levels: Vec<(Vec<(usize, String)>, usize)> = cat_groups(group)
                .into_iter()
                .map(|l| {
                    let across = if horizontal { ph / ncat as f32 } else { est_slot };
                    let ends = l.iter().skip(1).map(|g| g.0).chain([ncat]);
                    let lines = l.iter().zip(ends).map(|(g, e)| wrapped(&g.1, cface, across * e.saturating_sub(g.0) as f32).len()).max();
                    (l, lines.unwrap_or(1))
                })
                .filter(|_| kind != Kind::Scatter)
                .collect();
            let multi_level = !cat_levels.is_empty();
            // The categories' lines wrap at their slots.
            let cat_lines = if horizontal || kind == Kind::Scatter {
                1
            } else {
                cats.iter().step_by(tick_lbl_skip).map(|c| wrapped(c, cface, est_slot * tick_lbl_skip as f32).len()).max().unwrap_or(1)
            };
            let foot_face = if horizontal { aface } else { cface };
            let foot_size = foot_face.size;
            let foot_labels = if horizontal { show_vals } else { show_cats };
            // A bar chart's category names run down its left side, so they set the left inset. Word
            // wraps single-level names that would take more than a fifth of the chart's width.
            let name_cap = if multi_level { f32::MAX } else { w * 0.2 };
            let name_w = (series.iter().flat_map(|s| s.cats.iter()).map(|c| text_w(c, cface)).fold(0.0f32, f32::max)).min(name_cap);
            // What a level of categories takes, with its gap to the next: the names, or a level of groups.
            let level_box = |groups: Option<usize>| match groups {
                None if horizontal => name_w + csize * 0.925 + 0.8,
                Some(n) if horizontal => n as f32 * line_h(cface) + csize * 0.925 + 0.8,
                n => n.unwrap_or(cat_lines) as f32 * line_h(cface) + csize * 0.64 + 0.7,
            };
            let all_levels = level_box(None) + cat_levels.iter().map(|l| level_box(Some(l.1))).sum::<f32>();
            let cat_h = if dtable.is_some() {
                (dt_rows as f32 + 1.0) * dt_row_h + asize * 0.5 - REACH
            } else if multi_level && !horizontal && show_cats {
                beyond(&foot_title, false, Some(all_levels - 1.5))
            } else if auto_rot {
                beyond(&foot_title, false, Some(turned_h))
            } else {
                beyond(&foot_title, false, foot_labels.then_some(foot_size * 0.64 + cat_lines as f32 * line_h(foot_face)))
            };
            // The first slanted name ends at its slot's middle.
            let rot_left_overhang = if auto_rot && !upright {
                (cats.first().map_or(0.0, |c| text_w(c.trim_end_matches(DOTS), cface)) * s45 - (pw + 12.0) / (2 * ncat) as f32).max(0.0)
            } else {
                0.0
            };
            // Line and area points sit mid-category, or on the category ticks when the value axis
            // crosses at the midpoints (`midCat`), where the first and last points meet the edges.
            let on_ticks = matches!(kind, Kind::Line | Kind::Area) && val_ax.and_then(|a| val(a, "c:crossBetween")).as_deref() == Some("midCat");
            // Categories are named at zero, wherever that is, unless they're put at the low end.
            let at_zero = !multi_level && label_pos(cat_ax) == "nextTo" && cat_ax.is_none_or(|a| val(a, "c:crosses").is_none_or(|c| c == "autoZero")) && log_base.is_none() && kind != Kind::Scatter && dtable.is_none();
            let crossing = if at_zero { ((0.0f64.clamp(vmin, vmax) - vmin) / (vmax - vmin)) as f32 } else { 0.0 };
            let all = [px, py, pw, ph];
            let (px, py, pw, ph) = if !auto_plot {
                (px, py, pw, ph)
            } else if horizontal {
                // The first and last values' labels stay inside the margins.
                let half = |v: Option<&f64>| v.filter(|_| show_vals).map_or(0.0, |v| text_w(&fmt_val(*v), aface) / 2.0);
                let (first, last) = (half(ticks.first()), half(ticks.last()));
                let title = beyond(&side_title, true, None);
                let names = beyond(&side_title, true, show_cats.then_some(if multi_level { all_levels - 1.5 } else { name_w + csize * 0.925 }));
                let room = pw - last;
                let wide = (room - title - first).min((room - names) / (1.0 - crossing).max(1e-3)).max(10.0);
                (px + room - wide, py, wide, (ph - cat_h).max(10.0))
            } else {
                let (mut left, mut right) = (left.max(rot_left_overhang), if kind == Kind::Scatter { right.max(csize * 0.4) } else { right });
                // The names of the first and last categories on the plot's edges stay inside too.
                if on_ticks && show_cats && !auto_rot && !multi_level && dtable.is_none() {
                    let half = |i: usize| cats.get(i).map_or(0.0, |c| wrapped(c, cface, est_slot * tick_lbl_skip as f32).into_iter().fold(0.0, f32::max) / 2.0);
                    let ends = [half(0), if (ncat - 1) % tick_lbl_skip == 0 { half(ncat - 1) } else { 0.0 }];
                    let [first, last] = if flip { [ends[1], ends[0]] } else { ends };
                    (left, right) = (left.max(first), right.max(last));
                }
                // The top value's label may reach into the margin.
                let up = if show_vals { (line_h(aface) / 2.0 - 6.0).max(0.0) } else { 0.0 };
                let title = beyond(&foot_title, false, None);
                let tall = (ph - up - title).min((ph - up - cat_h) / (1.0 - crossing).max(1e-3)).max(10.0);
                // The depth of 3-D columns, about 0.7 of their width, lowers the plot and moves it
                // from its labels.
                let (dx, dy) = if deep && kind == Kind::Col && tilt.is_none() && seen.is_none() {
                    let gap = val(group, "c:gapWidth").and_then(|v| v.parse::<f32>().ok()).unwrap_or(150.0) / 100.0;
                    (6.0, est_slot / (if stacked { 1.0 } else { series.len() as f32 } + gap) * 0.7)
                } else {
                    (0.0, 0.0)
                };
                (px + left + dx, py + up + dy, (pw - left - right - dx).max(10.0), (tall - dy).max(10.0))
            };
            let tilt = tilt.map(|t| t.fit([px, py, pw, ph], if horizontal { ph } else { pw }, ncat, horizontal));
            let eye = seen.map(|eye| {
                if !auto_plot {
                    return eye([px, py, pw, ph]);
                }
                // The labels take their room on the side they're on, but values on the right don't.
                let first = eye(all);
                let middle = first.at([0.5; 3])[0];
                let (values_left, (beside, names_left)) = (first.values(0.5)[0] < middle, first.beside());
                let [across, down] = [w * EYED[0], h * EYED[1]];
                let title = beyond(&side_title, true, None);
                let values = if show_vals && values_left { label_w + gap - REACH + 1.0 } else { 0.0 };
                let names = if show_cats && beside { max_cat_w + csize * 0.925 - REACH + 1.0 } else { 0.0 };
                let room = |left: bool| (if left { values } else { 0.0f32 }).max(if names_left == left { names } else { 0.0 });
                let (l, r) = (room(true) + title + across, room(false) + across);
                let foot = if beside || crossing * ph > 2.0 * cat_h { beyond(&foot_title, false, None) } else { cat_h } + down;
                let [x, y, w, h] = all;
                eye([x + l, y + down, (w - l - r).max(10.0), (h - down - foot).max(10.0)])
            });
            let ((px, py, pw, ph), tilt) = match tilt {
                Some(([x, y, w, h], by)) => ((x, y, w, h), Some(by)),
                None => ((px, py, pw, ph), None),
            };
            // How far the back is from the front, and the axis up the side from the front's: it's at
            // the back where that comes out on the left.
            let [back, up] = tilt.unwrap_or([0.0; 2]);
            let side = if back < 0.0 { [back, -up] } else { [0.0; 2] };
            // Its labels are a bit lower than a flat chart's.
            let lower = if tilt.is_some() { 0.8 } else { 0.0 };
            // The titles go beyond the labels.
            {
                let past = |labels: f32| if labels > 0.0 { labels + 1.5 } else { 0.0 };
                let mid = [px + pw / 2.0, py + ph / 2.0];
                if let Some(t) = &side_title {
                    let labels = if horizontal { if show_cats && multi_level { all_levels - 1.5 } else if show_cats { name_w + csize * 0.925 - crossing * pw } else { 0.0 } } else if show_vals { label_w + gap } else { 0.0 };
                    t.draw(&mut cv, [px - past(labels) - t.extent()[0] / 2.0, mid[1]]);
                }
                if let Some(t) = &side_title2 {
                    t.draw(&mut cv, [px + pw + past(if show_vals2 { label_w2 + gap } else { 0.0 }) + t.extent()[0] / 2.0, mid[1]]);
                }
                if let Some(t) = &foot_title {
                    let labels = if auto_rot { turned_h } else if foot_labels && multi_level && !horizontal { all_levels - 1.5 } else if foot_labels { foot_size * 0.64 + cat_lines as f32 * line_h(foot_face) - if horizontal { 0.0 } else { crossing * ph } } else { 0.0 };
                    t.draw(&mut cv, [mid[0], py + ph + past(labels) + t.extent()[1] / 2.0]);
                }
            }
            if plot_fill.is_some() && eye.is_none() {
                cv.styled_rect(px, py, pw, ph, plot_fill, None);
            }
            let vpos2 = |v: f64| -> f32 { py + ph - ((v - vmin2) / (vmax2 - vmin2)) as f32 * ph };
            if show_vals2 {
                let mut v = vmin2;
                let mut guard = 0;
                while v <= vmax2 + step2 * 0.5 && guard < 50 {
                    cv.text(&fmt_num(v, step2), px + pw + gap, vpos2(v) - asize * 0.81, label_w2 + 1.0, asize * 1.5, aface, a_ink, false, Align::Left);
                    v += step2;
                    guard += 1;
                }
            }
            let vpos = |v: f64| -> f32 {
                let t = if let Some(base) = log_base {
                    let lv = v.max(vmin).log(base);
                    let l0 = vmin.log(base);
                    let l1 = vmax.log(base);
                    ((lv - l0) / (l1 - l0).max(1e-9)).clamp(0.0, 1.0) as f32
                } else {
                    ((v - vmin) / (vmax - vmin)) as f32
                };
                if horizontal { px + t * pw } else { py + ph - t * ph }
            };
            if tilt.is_some() {
                // The walls behind the bars, and the floor they stand on.
                let (l, r, t, b) = (px, px + pw, py, py + ph);
                let far = |[x, y]: [f32; 2]| [x + back, y - up];
                let behind = |[a, b]: [[f32; 2]; 2]| [a, b, far(b), far(a)];
                let end = if back < 0.0 { r } else { l };
                let (floor, side) = if horizontal { ([[l, t], [l, b]], [[l, b], [r, b]]) } else { ([[l, b], [r, b]], [[end, t], [end, b]]) };
                let auto = theme_line.or(Some((GRID, 0.75)));
                for (name, on, auto) in [("c:backWall", [[l, t], [r, t], [r, b], [l, b]].map(far), None), ("c:sideWall", behind(side), None), ("c:floor", behind(floor), auto)] {
                    let wall = chart.child(name);
                    // (They're lit like the sides and tops of bars.)
                    let light = match name { "c:sideWall" => 0.64, "c:floor" => 0.76, _ => 1.0 };
                    let fill = sp_pr_style(wall.and_then(|w| w.child("c:spPr")), color).0.map(|c| lit(c, light));
                    let line = line_of(wall, color, auto);
                    if fill.is_some() || line.is_some() {
                        cv.path(outline_of(&on), fill, line.map(|l| l.0), line.map_or(0.0, |l| l.1));
                    }
                }
            }
            let axis_line = |a: Option<&El>, auto| if gone(a) { None } else { line_of(a, color, auto) };
            let cat_line = axis_line(if kind == Kind::Scatter { x_ax } else { cat_ax }, theme_line.or(Some((AXIS, 0.75))));
            let val_line = axis_line(val_ax, theme_line);
            if let Some(eye) = &eye {
                let [side, back] = eye.walls();
                let floor = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]];
                let auto = theme_line.or(Some((GRID, 0.75)));
                for (name, on, auto) in [
                    ("c:backWall", [[0.0, 0.0, back], [1.0, 0.0, back], [1.0, 1.0, back], [0.0, 1.0, back]], None),
                    ("c:sideWall", [[side, 0.0, 0.0], [side, 0.0, 1.0], [side, 1.0, 1.0], [side, 1.0, 0.0]], None),
                    ("c:floor", floor, auto),
                ] {
                    let wall = chart.child(name);
                    // (They're lit like the sides and tops of bars.)
                    let light = match name { "c:sideWall" => 0.64, "c:floor" => 0.76, _ => 1.0 };
                    let fill = sp_pr_style(wall.and_then(|w| w.child("c:spPr")), color).0.map(|c| lit(c, light));
                    let line = line_of(wall, color, auto);
                    if (fill.is_some() || line.is_some()) && (name != "c:floor" || eye.turns[1].0 >= 0.0) {
                        cv.path(outline_of(&on.map(|p| eye.at(p))), fill, line.map(|l| l.0), line.map_or(0.0, |l| l.1));
                    }
                }
                // The gridlines go around both walls. The values are at the outer edge of one, where the
                // first category is, and on that side of the box.
                let up = |v: f64| (py + ph - vpos(v)) / ph;
                let edge = |y: f32| eye.values(y);
                let out = if edge(0.5)[0] < eye.at([0.5; 3])[0] { -1.0 } else { 1.0 };
                for &v in &ticks {
                    let y = up(v);
                    if let Some((c, lw)) = grid {
                        let [a, b, d] = [[side, y, 1.0 - back], [side, y, back], [1.0 - side, y, back]].map(|p| eye.at(p));
                        cv.path(format!("M{} {} L{} {} L{} {}", a[0], a[1], b[0], b[1], d[0], d[1]), None, Some(c), lw);
                    }
                    if show_vals {
                        let [x, y] = edge(y);
                        let (x, align) = if out < 0.0 { (x - gap - label_w - 1.0, Align::Right) } else { (x + gap, Align::Left) };
                        cv.text(&fmt_val(v), x, y - 0.7 - asize * 0.81, label_w + 1.0, asize * 1.5, aface, a_ink, false, align);
                    }
                }
                let mut axis = |ax: Option<&El>, (c, lw): (u32, f32), size: f32, on: &dyn Fn(f32) -> [f32; 2], out: [f32; 2], majors: &[f32], minors: &[f32]| {
                    let (a, b) = (on(0.0), on(1.0));
                    cv.line(a[0], a[1], b[0], b[1], c, lw);
                    for (tag, len, marks) in [("c:minorTickMark", size * 0.235, minors), ("c:majorTickMark", size * 0.318, majors)] {
                        let auto = match tag {
                            _ if theme_line.is_none() => "none",
                            _ if !old => "cross",
                            "c:majorTickMark" => "out",
                            _ => "none",
                        };
                        let (inside, outside) = match ax.and_then(|a| val(a, tag)).as_deref().unwrap_or(auto) {
                            "out" => (0.0, len),
                            "in" => (len, 0.0),
                            "cross" => (len, len),
                            _ => continue,
                        };
                        for [x, y] in marks.iter().map(|m| on(*m)) {
                            cv.line(x - inside * out[0], y - inside * out[1], x + outside * out[0], y + outside * out[1], c, lw);
                        }
                    }
                };
                if let Some(l) = val_line {
                    let majors: Vec<f32> = ticks.iter().map(|v| up(*v)).collect();
                    let minors: Vec<f32> = if log_base.is_some() { Vec::new() } else { majors.windows(2).flat_map(|m| (1..5).map(|i| m[0] + (m[1] - m[0]) * i as f32 / 5.0)).collect() };
                    axis(val_ax, l, asize, &edge, [out, 0.0], &majors, &minors);
                }
                // The categories are along the front, below it, or beside it where it's steep.
                let foot = |x: f32| eye.at([x, if at_zero { up(0.0f64.clamp(vmin, vmax)) } else { 0.0 }, 1.0 - back]);
                let (a, b) = (foot(0.0), foot(1.0));
                let slope = (b[1] - a[1]).abs() / (b[0] - a[0]).abs().max(1e-3);
                let (beside, left) = eye.beside();
                let out = if left { -1.0 } else { 1.0 };
                let slots = ncat as f32;
                if let Some(l) = cat_line {
                    let marks: Vec<f32> = (0..=ncat).map(|i| i as f32 / slots).collect();
                    let halves: Vec<f32> = (0..ncat).map(|i| (i as f32 + 0.5) / slots).collect();
                    axis(cat_ax, l, csize, &foot, if beside { [out, 0.0] } else { [0.0, 1.0] }, &marks, &halves);
                }
                if show_cats && dtable.is_none() && eye.turns[1].0 >= 0.0 {
                    for i in (0..ncat).step_by(tick_lbl_skip) {
                        let name = cats.get(i).cloned().unwrap_or_else(|| (i + 1).to_string());
                        let [x, y] = foot((if flip { ncat - 1 - i } else { i } as f32 + 0.5) / slots);
                        let (wide, tall) = (text_w(&name, cface), line_h(cface));
                        if beside {
                            let (x, align) = if out < 0.0 { (x - csize * 0.925 - wide - 1.0, Align::Right) } else { (x + csize * 0.925, Align::Left) };
                            cv.text(&name, x, y - csize * 0.81, wide + 1.0, tall, cface, c_ink, false, align);
                        } else {
                            cv.text(&name, x - wide / 2.0 - 1.0, y - 0.7 + cat_gap + slope * wide / 2.0, wide + 2.0, tall, cface, c_ink, false, Align::Center);
                        }
                    }
                }
            }
            let flat = eye.is_none();
            // Gridlines and value labels.
            for &v in ticks.iter().filter(|_| flat) {
                let p = vpos(v);
                let label = fmt_val(v);
                if horizontal {
                    if let Some((c, lw)) = grid {
                        match tilt {
                            Some(_) => cv.path(format!("M{p} {} L{} {} L{} {}", py + ph, p + back, py + ph - up, p + back, py - up), None, Some(c), lw),
                            None => {
                                cv.line(p, py, p, py + ph, c, lw);
                                // Interior gridlines sit on printer dots; the plot's edges don't.
                                cv.last().dots = if v > vmin && v < vmax { Dots::Line } else { Dots::None };
                            }
                        }
                    }
                    if show_vals {
                        let half = label_w / 2.0 + 1.0;
                        cv.text(&label, p - half, py + ph + asize * 0.64, half * 2.0, line_h(aface), aface, a_ink, false, Align::Center);
                    }
                } else {
                    if let Some((c, lw)) = grid {
                        let (near, far) = if back < 0.0 { (px + pw, px) } else { (px, px + pw) };
                        match tilt {
                            Some(_) => cv.path(format!("M{near} {p} L{} {} L{} {}", near + back, p - up, far + back, p - up), None, Some(c), lw),
                            None => {
                                cv.line(px, p, px + pw, p, c, lw);
                                cv.last().dots = if v > vmin && v < vmax { Dots::Line } else { Dots::None };
                            }
                        }
                    }
                    if show_vals {
                        cv.text(&label, px + side[0] - gap - label_w - 1.0, p + side[1] + lower - asize * 0.81, label_w + 1.0, asize * 1.5, aface, a_ink, false, Align::Right);
                    }
                }
            }
            // Plot area border (drawn over gridlines and under the category axis and series, as in Word).
            if plot_line.is_some() && flat {
                cv.styled_rect(px, py, pw, ph, None, plot_line);
            }
            // Category axis.
            let zero = vpos(0.0f64.clamp(vmin, vmax));
            let (cat_line, val_line) = (cat_line.filter(|_| flat), val_line.filter(|_| flat));
            // An axis with its tick marks, `at` along it, `out` being the way out of the plot.
            let mut draw_axis = |ax: Option<&El>, (c, lw): (u32, f32), size: f32, upright: bool, at: f32, out: f32, majors: &[f32], minors: &[f32]| {
                let [sx, sy] = if upright { side } else { [0.0; 2] };
                let at = at + sx;
                let mut line = |a: [f32; 2], b: [f32; 2]| if upright { cv.line(a[1], a[0], b[1], b[0], c, lw) } else { cv.line(a[0], a[1], b[0], b[1], c, lw) };
                let (from, to) = if upright { (py + sy, py + sy + ph) } else { (px, px + pw) };
                line([from, at], [to, at]);
                for (tag, len, marks) in [("c:minorTickMark", size * 0.235, minors), ("c:majorTickMark", size * 0.318, majors)] {
                    let auto = match tag {
                        _ if theme_line.is_none() => "none",
                        _ if !old => "cross",
                        "c:majorTickMark" => "out",
                        _ => "none",
                    };
                    let (inside, outside) = match ax.and_then(|a| val(a, tag)).as_deref().unwrap_or(auto) {
                        "out" => (0.0, len),
                        "in" => (len, 0.0),
                        "cross" => (len, len),
                        _ => continue,
                    };
                    for m in marks {
                        line([*m + sy, at - inside * out], [*m + sy, at + outside * out]);
                    }
                }
            };
            if let Some(l) = val_line {
                let majors: Vec<f32> = ticks.iter().map(|v| vpos(*v)).collect();
                let minors: Vec<f32> = if log_base.is_some() { Vec::new() } else { majors.windows(2).flat_map(|m| (1..5).map(|i| m[0] + (m[1] - m[0]) * i as f32 / 5.0)).collect() };
                draw_axis(val_ax, l, asize, !horizontal, if horizontal { py + ph } else { px }, if horizontal { 1.0 } else { -1.0 }, &majors, &minors);
            }
            if let Some(l) = cat_line.filter(|_| kind != Kind::Scatter) {
                let (from, len) = if horizontal { (py, ph) } else { (px, pw) };
                let slots = if on_ticks { (ncat - 1).max(1) } else { ncat };
                let mark = |i: usize| from + len * i as f32 / (slots * 2) as f32;
                let skip = cat_ax.and_then(|a| val(a, "c:tickMarkSkip")).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).max(1);
                let majors: Vec<f32> = if cat_levels.is_empty() { (0..=slots).step_by(skip).map(|i| mark(i * 2)).collect() } else { Vec::new() };
                let minors: Vec<f32> = if cat_levels.is_empty() { (0..slots).map(|i| mark(i * 2 + 1)).collect() } else { Vec::new() };
                draw_axis(cat_ax, l, csize, horizontal, zero, if horizontal { -1.0 } else { 1.0 }, &majors, &minors);
            } else if let Some((c, lw)) = cat_line {
                cv.line(px, zero, px + pw, zero, c, lw);
            }
            let slot = if horizontal { ph } else { pw } / ncat as f32;
            // The slot index along the category axis for category `i`.
            let at = |i: usize| if flip { (ncat - 1 - i) as f32 } else { i as f32 };
            let cat_x = |i: usize| if on_ticks { px + pw * at(i) / (ncat - 1).max(1) as f32 } else { px + slot * (at(i) + 0.5) };
            if kind != Kind::Scatter && show_cats && dtable.is_none() && flat {
                for i in (0..ncat).step_by(tick_lbl_skip) {
                    let name = cats.get(i).cloned().unwrap_or_else(|| (i + 1).to_string());
                    if horizontal {
                        let y = py + slot * at(i);
                        let x = if at_zero { zero } else { px };
                        cv.text(&name, x + side[0] - name_w - csize * 0.925 - 1.0, y + side[1] + lower + slot / 2.0 - csize * 0.81, name_w + 1.0, csize * 1.5, cface, c_ink, false, Align::Right);
                    } else if auto_rot && upright {
                        let lines = cat_wrap.map_or(vec![text_w(&name, cface)], |cap| wrapped(&name, cface, cap));
                        let (lw, lh) = (lines.iter().fold(0.0f32, |a, b| a.max(*b)) + 2.0, lines.len() as f32 * line_h(cface));
                        cv.text(&name, cat_x(i) - lw / 2.0, py + ph + cat_gap + (lw - 2.0 - lh) / 2.0, lw, lh, cface, c_ink, false, Align::Center);
                        if let Some(p) = cv.parts.last_mut() {
                            p.rot = if cat_rot.is_some_and(|r| r > 0.0) { 90.0 } else { 270.0 };
                            p.no_wrap = cat_wrap.is_none();
                        }
                    } else if auto_rot {
                        let lw = text_w(&name, cface) + 2.0;
                        let dots = lw - 2.0 - text_w(name.trim_end_matches(DOTS), cface);
                        let lh = csize * 1.3;
                        let tx = cat_x(i);
                        let ty = py + ph + csize * 1.07;
                        let s45 = std::f32::consts::FRAC_1_SQRT_2;
                        let sign = if cat_rot.is_some_and(|r| r > 0.0) { 1.0 } else { -1.0 };
                        let cx_b = tx + sign * (lw * 0.5 - dots) * s45;
                        let cy_b = ty + (lw * 0.5 - dots) * s45;
                        let before = cv.parts.len();
                        cv.text(&name, cx_b - lw * 0.5, cy_b - lh * 0.5, lw, lh, cface, c_ink, false, if sign > 0.0 { Align::Left } else { Align::Right });
                        if let Some(p) = cv.parts.get_mut(before) {
                            p.rot = cat_rot.map_or(315.0, |r| r.rem_euclid(360.0));
                            p.no_wrap = true;
                        }
                    } else {
                        let lw = slot * tick_lbl_skip as f32;
                        let y = if at_zero { zero } else { py + ph };
                        cv.text(&name, cat_x(i) - lw / 2.0, y + cat_gap, lw, wrapped(&name, cface, lw).len() as f32 * line_h(cface), cface, c_ink, false, Align::Center);
                    }
                }
            }
            // Categories' groups, each level in a box of its own beyond the names.
            if show_cats && !cat_levels.is_empty() && flat {
                let mut from = level_box(None);
                                for (li, (level, lines)) in cat_levels.iter().enumerate() {
                    let to = from + level_box(Some(*lines));
                    let ends: Vec<usize> = level.iter().skip(1).map(|g| g.0).chain([ncat]).collect();
                    // Where the first of a group starts and the last ends.
                    let edge = |i: usize| if flip { (ncat - i.min(ncat)) as f32 * slot } else { i.min(ncat) as f32 * slot };
                    let marks: Vec<f32> = level.iter().map(|g| edge(g.0)).chain([edge(ncat)]).collect();
                    let start = if li == 0 { 0.0 } else { from };
                    if let Some((c, lw)) = cat_line {
                        for m in &marks {
                            if horizontal { cv.line(px - start, py + m, px - to, py + m, c, lw) } else { cv.line(px + m, py + ph + start, px + m, py + ph + to, c, lw) }
                        }
                    }
                    for ((i, name), end) in level.iter().zip(ends) {
                        let (a, b) = (edge(*i).min(edge(end)), edge(*i).max(edge(end)));
                        let len = b - a;
                        let tall = wrapped(name, cface, len).len() as f32 * line_h(cface);
                        if horizontal {
                            let cx = px - from - csize * 0.89 - 0.45 - tall / 2.0;
                            cv.text(name, cx - len / 2.0, py + (a + b) / 2.0 - tall / 2.0, len, tall, cface, c_ink, false, Align::Center);
                            if let Some(p) = cv.parts.last_mut() {
                                p.rot = 270.0;
                            }
                        } else {
                            cv.text(name, px + a, py + ph + from + cat_gap, len, tall, cface, c_ink, false, Align::Center);
                        }
                    }
                    from = to;
                }
            }
            // Wide outlines are cut off at the plot's edge, a pixel further right and down (measured in Word).
            let plot_clip = cv.frac(px, py, pw + 0.7, ph + 0.7);
            match kind {
                Kind::Col | Kind::Bar => {
                    // Bars are `bw` wide; neighbours in a cluster overlap by `overlap` of a bar, and
                    // the gap between clusters is `gap` of a bar.
                    let gap = val(group, "c:gapWidth").and_then(|v| v.parse::<f32>().ok()).unwrap_or(150.0) / 100.0;
                    let overlap = val(group, "c:overlap").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0).clamp(-100.0, 100.0) / 100.0;
                    let nser = if stacked || rows { 1 } else { series.len().max(1) };
                    let units = nser as f32 - (nser as f32 - 1.0) * overlap;
                    let bw = slot / (units + gap);
                    let group_w = bw * units;
                    let step = bw * (1.0 - overlap);
                    let mut acc = vec![(0.0f64, 0.0f64); ncat];
                    let mut solids: Vec<Solid> = Vec::new();
                    let before = cv.parts.len();
                    // Each series is drawn over the one before.
                    for (si, s) in series.iter().enumerate() {
                        for (i, (pos_acc, neg_acc)) in acc.iter_mut().enumerate() {
                            let tot: f64 = series.iter().map(|s| s.vals.get(i).copied().flatten().unwrap_or(0.0).abs()).sum::<f64>().max(1e-9);
                            let Some(v) = s.vals.get(i).copied().flatten() else { continue };
                            let v = if percent { v / tot * 100.0 } else { v };
                            let (a, b) = if stacked {
                                let acc = if v < 0.0 { neg_acc } else { pos_acc };
                                *acc += v;
                                (*acc - v, *acc)
                            } else {
                                (0.0, v)
                            };
                            let k = if flip { series.len() - 1 - si } else { si };
                            let off = slot * at(i) + (slot - group_w) / 2.0 + if stacked || rows { 0.0 } else { step * k as f32 };
                            let (p0, p1) = (vpos(a.clamp(vmin, vmax)), vpos(b.clamp(vmin, vmax)));
                            let fill = s.points.iter().find(|p| p.0 == i).map(|p| p.1).or(s.color).unwrap_or(accents[si % 6]);
                            let mut fill = (!s.hollow || s.points.iter().any(|p| p.0 == i)).then_some(fill);
                            let mut outline = s.point_outlines.iter().find(|p| p.0 == i).map_or(s.outline, |p| p.1);
                            if let Some(lw) = s.invert.filter(|_| v < 0.0) {
                                fill = fill.map(|_| 0xFFFFFFFF);
                                outline = outline.or(Some((0x000000FF, lw, LineDash::Solid)));
                            }
                            if tilt.is_some() || eye.is_some() {
                                let at = if horizontal { [p0.min(p1), py + off, (p1 - p0).abs(), bw] } else { [px + off, p0.min(p1), bw, (p1 - p0).abs()] };
                                let sp = s.sp.filter(|_| fill.is_some() && !s.points.iter().any(|p| p.0 == i));
                                solids.push(Solid { at, plane: if rows { si } else { 0 }, tip: p1, fill, gradient: sp.and_then(|p| p.child("a:gradFill")), outline });
                            } else if horizontal {
                                cv.outlined_rect(p0.min(p1), py + off, (p1 - p0).abs(), bw, fill, outline);
                            } else {
                                cv.outlined_rect(px + off, p0.min(p1), bw, (p1 - p0).abs(), fill, outline);
                            }
                            if tilt.is_none() && eye.is_none() {
                                // A bar's edges sit on printer dots, but not the baseline edge.
                                cv.last().dots = Dots::Edges(if horizontal {
                                    [a.min(b) != 0.0, true, a.max(b) != 0.0, true]
                                } else {
                                    [true, a.max(b) != 0.0, true, a.min(b) != 0.0]
                                });
                                cv.last().clip = outline.map(|_| plot_clip);
                                if fill == s.color && !s.hollow {
                                    cv.gradient(s.sp, color);
                                }
                            }
                            if let Some(eb) = &s.err_bars {
                                let (dm, dp) = error_deltas(s, eb, i, v);
                                let ec = eb.color.unwrap_or(INK);
                                let cap = (bw * 0.3).clamp(2.0, 5.0);
                                let (e0, e1) = (vpos((b - dm).clamp(vmin, vmax)), vpos((b + dp).clamp(vmin, vmax)));
                                if horizontal {
                                    let cy = py + off + bw / 2.0;
                                    cv.line(e0, cy, e1, cy, ec, 0.85);
                                    if eb.cap {
                                        cv.line(e0, cy - cap, e0, cy + cap, ec, 0.85);
                                        cv.line(e1, cy - cap, e1, cy + cap, ec, 0.85);
                                    }
                                } else {
                                    let cx = px + off + bw / 2.0;
                                    cv.line(cx, e0, cx, e1, ec, 0.85);
                                    if eb.cap {
                                        cv.line(cx - cap, e0, cx + cap, e0, ec, 0.85);
                                        cv.line(cx - cap, e1, cx + cap, e1, ec, 0.85);
                                    }
                                }
                            }
                            if show_val {
                                let t = fmt_num_fmt(v, 0.1, s.num_fmt.as_deref());
                                if horizontal {
                                    cv.text(&t, p0.max(p1) + 2.0, py + off, dsize * 4.0, bw, dface, dcolor.unwrap_or(INK), false, Align::Left);
                                } else {
                                    let (x, y) = match &eye {
                                        Some(eye) => {
                                            let z = if rows { (si as f32 + 0.5) / series.len() as f32 } else { 0.5 };
                                            let [x, y] = eye.at([(off + bw / 2.0) / pw, (py + ph - p0.min(p1)) / ph, z]);
                                            (x - bw / 2.0, y)
                                        }
                                        None => (px + off, p0.min(p1)),
                                    };
                                    cv.text(&t, x - dsize, y - dsize * 1.5, bw + dsize * 2.0, dsize * 1.4, dface, dcolor.unwrap_or(INK), false, Align::Center);
                                }
                            }
                        }
                    }
                    if tilt.is_some() || eye.is_some() {
                        // Their labels and the line they stand on go over them.
                        let labels = cv.parts.split_off(before);
                        let gap = val(group, "c:gapDepth").and_then(|v| v.parse::<f32>().ok()).unwrap_or(150.0) / 100.0;
                        let shape = val(group, "c:shape").filter(|s| !stacked || s == "cylinder").unwrap_or_default();
                        let planes = if rows { series.len() } else { 1 };
                        match &eye {
                            Some(eye) => cv.seen(solids, eye, [px, py, pw, ph], planes, gap, &shape, color),
                            None => cv.solids(solids, [back, up], planes, gap, &shape, horizontal, color),
                        }
                        if let Some((c, lw)) = cat_line.filter(|_| crossing > 0.0 && !horizontal) {
                            cv.line(px, zero, px + pw, zero, c, lw);
                        }
                        cv.parts.extend(labels);
                    }
                    // Series trendlines on column charts.
                    if !horizontal {
                        for (si, s) in series.iter().enumerate() {
                            for tl in &s.trendlines {
                                let data: Vec<(f64, f64)> = s.vals.iter().enumerate().filter_map(|(i, v)| Some(((i + 1) as f64, (*v)?))).collect();
                                let xs: Vec<f64> = (0..=16).map(|k| 1.0 + (ncat.saturating_sub(1) as f64) * k as f64 / 16.0).collect();
                                let fitted = fit_trendline(&tl.kind, &data, &xs);
                                if fitted.len() >= 2 {
                                    let c = tl.color.or(s.color).unwrap_or(accents[si % 6]);
                                    let d: String = fitted
                                        .iter()
                                        .enumerate()
                                        .map(|(k, &(xv, yv))| {
                                            let fx = if flip { ncat as f32 - xv as f32 } else { xv as f32 - 1.0 };
                                            let x = px + slot * (fx + 0.5);
                                            let y = vpos(yv.clamp(vmin, vmax));
                                            format!("{}{x} {y} ", if k == 0 { "M" } else { "L" })
                                        })
                                        .collect();
                                    cv.dashed_path(d, c, 1.25);
                                }
                            }
                        }
                    }
                }
                Kind::Line | Kind::Area | Kind::Scatter => {
                    let xs: Vec<f64> = series.iter().flat_map(|s| s.xs.iter().copied()).filter(|x| x.is_finite()).collect();
                    let x_data_min = xs.iter().copied().fold(f64::INFINITY, f64::min);
                    let x_data_max = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    let x_log_base = x_ax
                        .and_then(|a| a.child("c:scaling"))
                        .and_then(|s| val(s, "c:logBase"))
                        .and_then(|v| v.parse::<f64>().ok())
                        .filter(|b| *b > 1.0);
                    let (xmin, xmax, xticks, xstep) = if kind == Kind::Scatter {
                        if let Some(base) = x_log_base {
                            let (min, max, ticks) = log_axis_scale(x_data_min, x_data_max, x_ax, base);
                            (min, max, ticks, 1.0)
                        } else {
                            let (min, max, step) = axis_scale(
                                x_data_min,
                                x_data_max,
                                x_ax,
                                fit_h(x_data_min, x_data_max, x_ax, None),
                                head,
                            );
                            let mut ticks = Vec::new();
                            let mut x = min;
                            while x <= max + step * 0.5 && ticks.len() < 100 {
                                ticks.push(x);
                                x += step;
                            }
                            (min, max, ticks, step)
                        }
                    } else {
                        (0.0, 1.0, Vec::new(), 1.0)
                    };
                    let x_num_fmt = chart_num_format(x_ax.and_then(|a| a.child("c:numFmt")), None);
                    let x_label_w = xticks.iter().map(|&x| text_w(&fmt_num_fmt(x, xstep, x_num_fmt.as_deref()), cface)).fold(0.0f32, f32::max) + 2.0;
                    let x_pos = |x: f64| -> f32 {
                        let t = if let Some(base) = x_log_base {
                            ((x.max(xmin).ln() / base.ln() - xmin.ln() / base.ln())
                                / (xmax.ln() / base.ln() - xmin.ln() / base.ln()).max(1e-9))
                                as f32
                        } else {
                            ((x - xmin) / (xmax - xmin).max(1e-9)) as f32
                        };
                        px + t.clamp(0.0, 1.0) * pw
                    };
                    if kind == Kind::Scatter {
                        for &x in &xticks {
                            let p = x_pos(x);
                            if x_ax.is_some_and(|a| a.child("c:majorGridlines").is_some()) {
                                cv.line(p, py, p, py + ph, GRID, 0.75);
                            }
                            let label = fmt_num_fmt(x, xstep, x_num_fmt.as_deref());
                            if show_cats {
                                cv.text(&label, p - x_label_w / 2.0, py + ph + cat_gap, x_label_w, line_h(cface), cface, c_ink, false, Align::Center);
                            }
                        }
                    }
                    // Stock charts: a line from each category's low to its high, the close ticked.
                    if group.name == "c:stockChart" {
                        for i in 0..ncat {
                            let vs: Vec<f64> = series.iter().filter_map(|s| s.vals.get(i).copied().flatten()).collect();
                            let (Some(lo), Some(hi)) = (vs.iter().cloned().reduce(f64::min), vs.iter().cloned().reduce(f64::max)) else { continue };
                            let x = px + slot * (at(i) + 0.5);
                            cv.line(x, vpos(lo.clamp(vmin, vmax)), x, vpos(hi.clamp(vmin, vmax)), INK, 1.0);
                            if let Some(close) = series.last().and_then(|s| s.vals.get(i).copied().flatten()) {
                                let y = vpos(close.clamp(vmin, vmax));
                                cv.line(x, y, x + slot * 0.2, y, INK, 1.5);
                            }
                        }
                    }
                    let stock = group.name == "c:stockChart";
                    let mut acc = vec![0.0f64; ncat];
                    let totals: Vec<f64> = (0..ncat).map(|i| series.iter().filter_map(|s| s.vals.get(i).copied().flatten()).map(f64::abs).sum::<f64>().max(1e-9)).collect();
                    for (si, s) in series.iter().enumerate() {
                        let c = s.line.or(s.color).unwrap_or(accents[si % 6]);
                        // Each run of points without a gap in the line, the other edge of an area under them.
                        let (mut runs, mut base, mut gap): (Vec<Vec<(f32, f32)>>, Vec<(f32, f32)>, bool) = (Vec::new(), Vec::new(), true);
                        for i in 0..s.vals.len() {
                            let Some(raw) = s.vals[i].or((kind == Kind::Area).then_some(0.0)) else {
                                gap |= kind == Kind::Line && blanks == "gap";
                                continue;
                            };
                            let from = if stacked { acc[i] } else { 0.0 };
                            let v = from + if percent && stacked { raw / totals[i] * 100.0 } else { raw };
                            if stacked {
                                acc[i] = v;
                            }
                            let x = if kind == Kind::Scatter { x_pos(s.xs.get(i).copied().unwrap_or(i as f64)) } else { cat_x(i) };
                            if std::mem::take(&mut gap) {
                                runs.push(Vec::new());
                            }
                            runs.last_mut().unwrap().push((x, vpos(v.clamp(vmin, vmax))));
                            base.push((x, vpos(from.clamp(vmin, vmax))));
                        }
                        let pts = runs.concat();
                        if pts.is_empty() {
                            continue;
                        }
                        let d: String = runs.iter().map(|r| line_path(r, s.smooth && kind != Kind::Area)).collect();
                        if stock {
                            continue;
                        }
                        if !s.sizes.is_empty() {
                            // Bubbles: circles whose area follows the size, see-through.
                            let biggest = series.iter().flat_map(|s| s.sizes.iter()).fold(0.0f64, |a, b| a.max(*b)).max(1e-9);
                            let rmax = pw.min(ph) * 0.12;
                            for ((x, y), size) in pts.iter().zip(&s.sizes) {
                                let r = rmax * (size.max(0.0) / biggest).sqrt() as f32;
                                let n = 32;
                                let mut d = String::new();
                                for k in 0..=n {
                                    let a = std::f32::consts::TAU * k as f32 / n as f32;
                                    d.push_str(&format!("{}{} {} ", if k == 0 { "M" } else { "L" }, x + r * a.cos(), y + r * a.sin()));
                                }
                                d.push('Z');
                                cv.path(d, Some((c & 0xFFFFFF00) | 0xB0), Some(c), 0.75);
                            }
                        } else if kind == Kind::Area {
                            let mut a = d.clone();
                            a.extend(base.iter().rev().map(|(x, y)| format!("L{x} {y} ")));
                            a.push('Z');
                            let fill = s.color.unwrap_or(c);
                            cv.path(a, (!s.hollow).then_some(fill), s.outline.map(|o| o.0), s.outline.map_or(0.0, |o| o.1));
                            cv.last().line_dash = s.outline.map_or(LineDash::Solid, |o| o.2);
                            cv.last().clip = Some(plot_clip);
                        } else if s.color.is_some() || s.line.is_some() || kind == Kind::Line {
                            cv.path(d, None, Some(c), 2.25);
                        }
                        if s.markers && kind != Kind::Area {
                            for (x, y) in &pts {
                                draw_marker(&mut cv, *x, *y, &s.marker, s.marker_size, s.marker_color.unwrap_or(c));
                            }
                        }
                        if show_val {
                            let vals: Vec<Option<f64>> = if kind == Kind::Area { s.vals.clone() } else { s.vals.iter().copied().filter(Option::is_some).collect() };
                            // An area's are in its middle, others at the right of the point unless they
                            // say where; 4.5pt and half the marker clear of it, and 1.5 more beside it
                            // (measured in Word).
                            let clear = s.marker_size / 2.0 + 4.5;
                            for ((&(x, y), &(_, foot)), v) in pts.iter().zip(&base).zip(vals) {
                                let Some(v) = v else { continue };
                                let t = fmt_num_fmt(v, 0.1, s.num_fmt.as_deref());
                                let wide = dsize * 4.0;
                                let (dx, dy, align) = match dlbl_pos.as_str() {
                                    _ if kind == Kind::Area => (-wide / 2.0, (foot - y) / 2.0, Align::Center),
                                    "t" => (-wide / 2.0, -clear - line_h(dface) / 2.0, Align::Center),
                                    "b" => (-wide / 2.0, clear + line_h(dface) / 2.0, Align::Center),
                                    "ctr" => (-wide / 2.0, 0.0, Align::Center),
                                    "l" => (-wide - clear - 1.5, 0.0, Align::Right),
                                    _ => (clear + 1.5, 0.0, Align::Left),
                                };
                                cv.text(&t, x + dx, y + dy - dsize * 0.755, wide, dsize * 1.5, dface, dcolor.unwrap_or(INK), false, align);
                            }
                        }
                        if let Some(eb) = &s.err_bars {
                            let ec = eb.color.unwrap_or(INK);
                            let mut pi = 0usize;
                            for (i, v) in s.vals.iter().enumerate() {
                                let Some(v) = v else { continue };
                                let Some(&(x, _)) = pts.get(pi) else { break };
                                pi += 1;
                                let (dm, dp) = error_deltas(s, eb, i, *v);
                                let (e0, e1) = (vpos((v - dm).clamp(vmin, vmax)), vpos((v + dp).clamp(vmin, vmax)));
                                cv.line(x, e0, x, e1, ec, 0.85);
                                if eb.cap {
                                    cv.line(x - 3.0, e0, x + 3.0, e0, ec, 0.85);
                                    cv.line(x - 3.0, e1, x + 3.0, e1, ec, 0.85);
                                }
                            }
                        }
                        for tl in &s.trendlines {
                            let data: Vec<(f64, f64)> = s
                                .vals
                                .iter()
                                .enumerate()
                                .filter_map(|(i, v)| {
                                    let xv = if kind == Kind::Scatter { s.xs.get(i).copied().unwrap_or((i + 1) as f64) } else { (i + 1) as f64 };
                                    Some((xv, (*v)?))
                                })
                                .collect();
                            if data.len() < 2 {
                                continue;
                            }
                            let x0 = data.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
                            let x1 = data.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
                            let xs: Vec<f64> = (0..=16).map(|k| x0 + (x1 - x0) * k as f64 / 16.0).collect();
                            let fitted = fit_trendline(&tl.kind, &data, &xs);
                            if fitted.len() >= 2 {
                                let tc = tl.color.unwrap_or(c);
                                let d: String = fitted
                                    .iter()
                                    .enumerate()
                                    .map(|(k, &(xv, yv))| {
                                        let x = if kind == Kind::Scatter {
                                            x_pos(xv)
                                        } else {
                                            let fx = if flip { ncat as f32 - xv as f32 } else { xv as f32 - 1.0 };
                                            px + slot * (fx + 0.5)
                                        };
                                        let y = vpos(yv.clamp(vmin, vmax));
                                        format!("{}{x} {y} ", if k == 0 { "M" } else { "L" })
                                    })
                                    .collect();
                                cv.dashed_path(d, tc, 1.25);
                            }
                        }
                    }
                }
                _ => {}
            }
            // Lines over columns (combination charts), through each category's middle.
            if !horizontal {
                for (s, sec) in overlay.iter().zip(&secondary) {
                    let c = s.line.or(s.color).unwrap_or(accents[0]);
                    let y = |v: f64| if *sec { vpos2(v.clamp(vmin2, vmax2)) } else { vpos(v.clamp(vmin, vmax)) };
                    let pts: Vec<(f32, f32)> = (0..s.vals.len()).filter_map(|i| Some((cat_x(i), y(s.vals[i]?)))).collect();
                    if pts.is_empty() {
                        continue;
                    }
                    let d = line_path(&pts, s.smooth);
                    cv.path(d, None, Some(c), 2.25);
                    if s.markers {
                        for (x, y) in &pts {
                            draw_marker(&mut cv, *x, *y, &s.marker, s.marker_size, s.marker_color.unwrap_or(c));
                        }
                    }
                }
            }
            // Data table (`c:dTable`) underneath the category axis.
            if let Some(dt) = dtable {
                let flag = |n: &str| dt.child(n).is_none_or(|e| e.attr("val") != Some("0"));
                let show_h = flag("c:showHorzBorder");
                let show_v = flag("c:showVertBorder");
                let show_out = flag("c:showOutline");
                let show_keys = flag("c:showKeys");
                let y0 = py + ph + 2.0;
                let total_h = (dt_rows as f32 + 1.0) * dt_row_h;
                let x_lbl = (px - dt_label_w).max(2.0);
                // Category header row.
                for i in 0..ncat {
                    let name = cats.get(i).cloned().unwrap_or_else(|| (i + 1).to_string());
                    cv.text(&name, px + slot * at(i), y0, slot, dt_row_h, aface.sized(asize * 0.9), INK, true, Align::Center);
                }
                // Series rows.
                for (ri, s) in series.iter().chain(overlay.iter()).enumerate() {
                    let ry = y0 + (ri + 1) as f32 * dt_row_h;
                    let sc = s.color.or(s.line).unwrap_or(accents[ri % 6]);
                    let mut tx = x_lbl + 2.0;
                    if show_keys {
                        cv.rect(tx, ry + dt_row_h * 0.3, asize * 0.65, asize * 0.65, Some(sc), None);
                        tx += asize * 0.95;
                    }
                    cv.text(&s.name, tx, ry, (px - tx - 2.0).max(4.0), dt_row_h, aface.sized(asize * 0.9), INK, false, Align::Left);
                    for i in 0..ncat {
                        if let Some(v) = s.vals.get(i).copied().flatten() {
                            cv.text(&fmt_val(v), px + slot * at(i), ry, slot, dt_row_h, aface.sized(asize * 0.9), INK, false, Align::Center);
                        }
                    }
                }
                if show_out {
                    cv.rect(x_lbl, y0, (px + pw) - x_lbl, total_h, None, Some(AXIS));
                }
                if show_h {
                    for r in 1..=dt_rows {
                        let ry = y0 + r as f32 * dt_row_h;
                        cv.line(x_lbl, ry, px + pw, ry, GRID, 0.5);
                    }
                }
                if show_v {
                    cv.line(px, y0, px, y0 + total_h, GRID, 0.5);
                    for i in 1..ncat {
                        let vx = px + slot * i as f32;
                        cv.line(vx, y0, vx, y0 + total_h, GRID, 0.5);
                    }
                }
            }
        }
        Kind::Radar => {
            if plot_fill.is_some() || plot_line.is_some() {
                cv.styled_rect(px, py, pw, ph, plot_fill, plot_line);
            }
            // Spokes for the categories, rings for the value axis, a polygon per series.
            use std::f32::consts::{FRAC_PI_2, TAU};
            let ncat = series.iter().map(|s| s.vals.len().max(s.cats.len())).max().unwrap_or(0).max(3);
            let hi = series.iter().flat_map(|s| s.vals.iter().flatten()).fold(0.0f64, |a, v| a.max(*v));
            let (_, vmax, step) = nice_axis(0.0, hi.max(1e-9));
            let asize = 9.0;
            let aface = Face::new(fonts[0], asize);
            let r = (pw.min(ph) / 2.0 - asize * 2.0).max(4.0);
            let (cx, cy) = (px + pw / 2.0, py + ph / 2.0);
            let at = |i: usize, v: f64| {
                let a = -FRAC_PI_2 + TAU * i as f32 / ncat as f32;
                let rr = r * (v / vmax).clamp(0.0, 1.0) as f32;
                (cx + rr * a.cos(), cy + rr * a.sin())
            };
            let mut v = step;
            let mut guard = 0;
            while v <= vmax + step * 0.5 && guard < 20 {
                let d: String = (0..=ncat).map(|i| { let (x, y) = at(i % ncat, v); format!("{}{x} {y} ", if i == 0 { "M" } else { "L" }) }).collect();
                cv.path(d, None, Some(GRID), 0.75);
                let (_, y) = at(0, v);
                cv.text(&fmt_num(v, step), cx + 2.0, y - asize * 0.75, asize * 4.0, asize * 1.5, aface, INK, false, Align::Left);
                v += step;
                guard += 1;
            }
            let cats: Vec<String> = series.iter().map(|s| s.cats.clone()).max_by_key(|c| c.len()).unwrap_or_default();
            for i in 0..ncat {
                let (x, y) = at(i, vmax);
                cv.line(cx, cy, x, y, AXIS, 0.75);
                let name = cats.get(i).cloned().unwrap_or_else(|| (i + 1).to_string());
                let lw = name.chars().count() as f32 * asize * 0.55 + asize;
                let (lx, ly) = (cx + (x - cx) * 1.12, cy + (y - cy) * 1.12);
                cv.text(&name, lx - lw / 2.0, ly - asize * 0.75, lw, asize * 1.5, aface, INK, false, Align::Center);
            }
            let filled = val(group, "c:radarStyle").as_deref() == Some("filled");
            for (si, s) in series.iter().enumerate() {
                let c = s.line.or(s.color).unwrap_or(accents[si % 6]);
                let pts: Vec<(f32, f32)> = (0..ncat).map(|i| at(i, s.vals.get(i).copied().flatten().unwrap_or(0.0))).collect();
                let mut d: String = pts.iter().enumerate().map(|(k, (x, y))| format!("{}{x} {y} ", if k == 0 { "M" } else { "L" })).collect();
                d.push('Z');
                if filled {
                    cv.path(d, Some((c & 0xFFFFFF00) | 0x99), Some(c), 1.0);
                } else {
                    cv.path(d, None, Some(c), 2.0);
                    if s.markers {
                        for (x, y) in &pts {
                            draw_marker(&mut cv, *x, *y, &s.marker, s.marker_size, s.marker_color.unwrap_or(c));
                        }
                    }
                }
            }
        }
    }
    cv.parts
}

#[cfg(test)]
mod tests {

    #[test]
    fn excel_automatic_axes() {
        // (data low, data high, most intervals) -> Word's (min, max, major unit), measured.
        assert_eq!(excel_axis(4.3, 4.3, 10, 0.05), (0.0, 5.0, 0.5));
        assert_eq!(excel_axis(1.8, 5.0, 10, 0.05), (0.0, 6.0, 1.0));
        assert_eq!(excel_axis(23.0, 32.0, 10, 0.05), (0.0, 35.0, 5.0));
        let (lo, hi, step) = excel_axis(5.0, 6.0, 10, 0.05);
        assert!((lo - 4.4).abs() < 1e-9 && (hi - 6.2).abs() < 1e-9 && (step - 0.2).abs() < 1e-12, "{lo} {hi} {step}");
        assert_eq!(excel_axis(1.0, 3.0, 3, 0.05), (0.0, 4.0, 2.0), "a short axis takes fewer, wider steps");
        assert_eq!(excel_axis(1.8, 5.0, 10, 0.0), (0.0, 5.0, 0.5), "a 3-D chart's reaches just to the data");
        assert_eq!(fmt_num(4.0, 0.5), "4");
        assert_eq!(fmt_num(4.5, 0.5), "4.5");
    }

    #[test]
    fn num_formats_keep_escaped_locale_group_separator_and_source_linking() {
        assert_eq!(fmt_num_fmt(600_000.0, 1.0, Some(r"#\٬##0")), "600٬000");
        assert_eq!(fmt_num_fmt(600_000.0, 1.0, Some("#,##0")), "600,000");
        let linked = crate::xml::parse(
            br##"<c:numFmt xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" formatCode="#,##0" sourceLinked="1"/>"##,
        )
        .unwrap();
        assert_eq!(
            chart_num_format(Some(&linked), Some("0.0")),
            Some("0.0".to_owned())
        );
        assert_eq!(
            chart_num_format(Some(&linked), None),
            Some("#,##0".to_owned())
        );
    }

    #[test]
    fn chart_value_axis_applies_the_saved_number_format() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        let series = ser(0, "Revenue", &[200_000.0, 240_000.0, 280_000.0]);
        let xml = format!(
            r##"<c:chartSpace {C}><c:chart><c:plotArea><c:barChart><c:barDir val="col"/>{series}</c:barChart><c:catAx/><c:valAx><c:numFmt formatCode="#\٬##0" sourceLinked="0"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"##
        );
        let parts = chart_parts(&crate::xml::parse(xml.as_bytes()).unwrap(), 400.0, 200.0, &none, accents);
        let labels = texts(&parts);
        assert!(labels.iter().any(|t| t == "200٬000"), "{labels:?}");
    }

    use super::*;

    const C: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

    fn ser(i: usize, name: &str, vals: &[f64]) -> String {
        let pts = |f: &dyn Fn(usize) -> String| (0..vals.len()).map(|k| format!(r#"<c:pt idx="{k}"><c:v>{}</c:v></c:pt>"#, f(k))).collect::<String>();
        format!(r#"<c:ser><c:idx val="{i}"/><c:tx><c:strRef><c:strCache><c:pt idx="0"><c:v>{name}</c:v></c:pt></c:strCache></c:strRef></c:tx><c:cat><c:strRef><c:strCache>{}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:numCache>{}</c:numCache></c:numRef></c:val></c:ser>"#, pts(&|k| format!("Q{}", k + 1)), pts(&|k| vals[k].to_string()))
    }

    fn texts(parts: &[ShapePart]) -> Vec<String> {
        parts.iter().flat_map(|p| p.text.iter()).filter_map(|b| b.as_para()).map(|p| p.text.to_string()).collect()
    }

    #[test]
    fn scatter_groups_share_logarithmic_axes_and_render_axis_titles() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        let series = |idx: usize, name: &str, xs: &[f64], ys: &[f64]| {
            let pts = |values: &[f64]| {
                values
                    .iter()
                    .enumerate()
                    .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
                    .collect::<String>()
            };
            format!(
                r#"<c:ser><c:idx val="{idx}"/><c:tx><c:v>{name}</c:v></c:tx><c:xVal><c:numRef><c:numCache>{}</c:numCache></c:numRef></c:xVal><c:yVal><c:numRef><c:numCache>{}</c:numCache></c:numRef></c:yVal></c:ser>"#,
                pts(xs),
                pts(ys)
            )
        };
        let xml = format!(
            r##"<c:chartSpace {C}><c:chart><c:plotArea><c:scatterChart><c:scatterStyle val="lineMarker"/>{}<c:axId val="10"/><c:axId val="20"/></c:scatterChart><c:scatterChart><c:scatterStyle val="lineMarker"/>{}<c:axId val="10"/><c:axId val="20"/></c:scatterChart><c:valAx><c:axId val="10"/><c:axPos val="b"/><c:scaling><c:logBase val="10"/><c:min val="10000"/><c:max val="10000000"/></c:scaling><c:numFmt formatCode="0.00E+00" sourceLinked="0"/><c:title><c:tx><c:rich><a:p><a:r><a:t>Frequency (Hz)</a:t></a:r></a:p></c:rich></c:tx></c:title><c:majorGridlines/></c:valAx><c:valAx><c:axId val="20"/><c:axPos val="l"/><c:scaling><c:min val="-35"/><c:max val="5"/></c:scaling><c:majorUnit val="5"/><c:title><c:tx><c:rich><a:p><a:r><a:t>Output Voltage (dB)</a:t></a:r></a:p></c:rich></c:tx></c:title><c:majorGridlines/></c:valAx></c:plotArea><c:legend><c:legendPos val="r"/></c:legend></c:chart></c:chartSpace>"##,
            series(0, "Vout(dB)", &[10000.0, 10000000.0], &[0.0, -30.0]),
            series(1, "(-3dB)", &[10000.0, 2850000.0, 2850000.0], &[-3.0, -3.0, -35.0]),
        );
        let parts = chart_parts(&crate::xml::parse(xml.as_bytes()).unwrap(), 500.0, 300.0, &none, accents);
        let labels = texts(&parts);
        for expected in ["Vout(dB)", "(-3dB)", "1.00E+04", "1.00E+05", "1.00E+06", "1.00E+07", "Frequency (Hz)", "Output Voltage (dB)"] {
            assert!(labels.iter().any(|label| label == expected), "missing {expected:?}: {labels:?}");
        }
        assert!(parts.iter().any(|part| matches!(part.geom, Geom::Paths(..)) && part.line == Some(accents[1])));
    }

    /// A line group after a column group shares its axes and legend; radar charts draw a
    /// polygon per series over rings.
    #[test]
    fn combo_and_radar_charts() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:plotArea><c:barChart><c:barDir val="col"/>{}</c:barChart><c:lineChart>{}</c:lineChart><c:catAx/><c:valAx><c:majorGridlines/></c:valAx></c:plotArea><c:legend><c:legendPos val="b"/></c:legend></c:chart></c:chartSpace>"#, ser(0, "Revenue", &[10.0, 20.0]), ser(1, "Target", &[15.0, 40.0]));
        let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 400.0, 200.0, &none, accents);
        assert!(texts(&parts).contains(&"Target".to_string()), "{:?}", texts(&parts));
        // The axis reaches the line's 40, and the line is drawn in the second accent.
        assert!(texts(&parts).contains(&"40".to_string()), "{:?}", texts(&parts));
        assert!(parts.iter().any(|p| matches!(p.geom, Geom::Paths(..)) && p.line == Some(accents[1]) && p.fill.is_none()));
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:plotArea><c:radarChart><c:radarStyle val="filled"/>{}{}</c:radarChart></c:plotArea></c:chart></c:chartSpace>"#, ser(0, "A", &[1.0, 2.0, 3.0]), ser(1, "B", &[3.0, 2.0, 1.0]));
        let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 300.0, 300.0, &none, accents);
        let filled = parts.iter().filter(|p| matches!(p.geom, Geom::Paths(..)) && p.fill.is_some()).count();
        assert_eq!(filled, 2);
        assert!(texts(&parts).contains(&"Q3".to_string()));
    }

    /// A line on its own value axis gets a scale at the right; bubbles are sized circles.
    #[test]
    fn secondary_axis_and_bubbles() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:plotArea><c:barChart><c:barDir val="col"/>{}<c:axId val="1"/><c:axId val="2"/></c:barChart><c:lineChart>{}<c:axId val="3"/><c:axId val="4"/></c:lineChart><c:catAx/><c:valAx/></c:plotArea></c:chart></c:chartSpace>"#, ser(0, "Revenue", &[100.0, 200.0]), ser(1, "Growth", &[0.5, 2.5]));
        let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 400.0, 200.0, &none, accents);
        let t = texts(&parts);
        assert!(t.contains(&"200".to_string()) && t.contains(&"2.5".to_string()), "{t:?}");
        // The growth line reaches the top (2.5 of 2.5), not the bottom (2.5 of 200).
        let line = parts.iter().find(|p| matches!(p.geom, Geom::Paths(..)) && p.line == Some(accents[1])).expect("line");
        let Geom::Paths(ps) = &line.geom else { unreachable!() };
        let ys: Vec<f32> = ps[0].2.split(|c: char| c == 'M' || c == 'L').filter_map(|pt| pt.split_whitespace().nth(1).and_then(|y| y.parse().ok())).collect();
        assert!(ys.iter().cloned().fold(f32::MAX, f32::min) < 100.0, "{ys:?}");
        let bub = |i: usize, xs: &[f64], ys: &[f64], ss: &[f64]| {
            let pts = |v: &[f64]| v.iter().enumerate().map(|(k, x)| format!(r#"<c:pt idx="{k}"><c:v>{x}</c:v></c:pt>"#)).collect::<String>();
            format!(r#"<c:ser><c:idx val="{i}"/><c:xVal><c:numRef><c:numCache>{}</c:numCache></c:numRef></c:xVal><c:yVal><c:numRef><c:numCache>{}</c:numCache></c:numRef></c:yVal><c:bubbleSize><c:numRef><c:numCache>{}</c:numCache></c:numRef></c:bubbleSize></c:ser>"#, pts(xs), pts(ys), pts(ss))
        };
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:plotArea><c:bubbleChart>{}</c:bubbleChart><c:valAx/><c:valAx/></c:plotArea></c:chart></c:chartSpace>"#, bub(0, &[1.0, 2.0, 3.0], &[3.0, 1.0, 2.0], &[10.0, 40.0, 90.0]));
        let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 300.0, 300.0, &none, accents);
        let circles = parts.iter().filter(|p| matches!(p.geom, Geom::Paths(..)) && p.fill.is_some_and(|f| f & 0xFF == 0xB0)).count();
        assert_eq!(circles, 3);
    }

    /// Stock charts draw a high–low line per category and tick its close, without joining
    /// the series.
    #[test]
    fn stock_chart_high_low_close() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:plotArea><c:stockChart>{}{}{}</c:stockChart><c:catAx/><c:valAx/></c:plotArea></c:chart></c:chartSpace>"#, ser(0, "High", &[12.0, 15.0]), ser(1, "Low", &[8.0, 9.0]), ser(2, "Close", &[10.0, 14.0]));
        let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 300.0, 200.0, &none, accents);
        let ink = parts.iter().filter(|p| matches!(p.geom, Geom::Paths(..)) && p.line == Some(INK)).count();
        assert_eq!(ink, 4);
        assert!(!parts.iter().any(|p| matches!(p.geom, Geom::Paths(..)) && p.line == Some(accents[0])));
    }

    #[test]
    fn column_and_pie_charts_draw_from_cached_values() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:title><c:tx><c:rich><a:p><a:r><a:t>Sales</a:t></a:r></a:p></c:rich></c:tx></c:title><c:plotArea><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{}{}</c:barChart><c:catAx/><c:valAx><c:majorGridlines/></c:valAx></c:plotArea><c:legend><c:legendPos val="r"/></c:legend></c:chart></c:chartSpace>"#, ser(0, "North", &[12.0, 18.0, 15.0]), ser(1, "South", &[9.0, 14.0, 20.0]));
        let cs = crate::xml::parse(x.as_bytes()).unwrap();
        let parts = chart_parts(&cs, 400.0, 200.0, &none, accents);
        let t = texts(&parts);
        for want in ["Sales", "North", "South", "Q1", "Q3", "0", "20"] {
            assert!(t.iter().any(|s| s == want), "missing {want:?} in {t:?}");
        }
        // Six bars in the series colours, the taller value drawn taller.
        let bars: Vec<&ShapePart> = parts.iter().filter(|p| p.text.is_empty() && matches!(p.geom, Geom::Preset(..)) && p.rect[2] < 0.1 && p.rect[3] > 0.05).collect();
        assert_eq!(bars.len(), 6, "{:?}", bars.iter().map(|b| b.rect).collect::<Vec<_>>());
        assert_eq!(bars.iter().filter(|b| b.fill == Some(accents[1])).count(), 3);
        assert!(bars[2].rect[3] > bars[0].rect[3]);

        // A pie: one slice per value, labelled with percentages.
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:plotArea><c:pieChart><c:varyColors val="1"/>{}<c:dLbls><c:showPercent val="1"/></c:dLbls></c:pieChart></c:plotArea></c:chart></c:chartSpace>"#, ser(0, "Share", &[1.0, 1.0, 2.0]));
        let cs = crate::xml::parse(x.as_bytes()).unwrap();
        let parts = chart_parts(&cs, 200.0, 200.0, &none, accents);
        let slices = parts.iter().filter(|p| matches!(p.geom, Geom::Paths(..))).count();
        assert_eq!(slices, 3);
        let t = texts(&parts);
        assert!(t.contains(&"50%".to_string()) && t.contains(&"25%".to_string()), "{t:?}");
    }

    #[test]
    fn date_categories_show_their_dates() {
        // Serial 37261 is 5 January 2002 in Excel's 1900 date system (Word's date axis labels).
        assert_eq!(fmt_date(37261.0, "m/d/yyyy"), "1/5/2002");
        assert_eq!(fmt_date(37262.0, "m/d/yyyy"), "1/6/2002");
        assert_eq!(fmt_date(45292.0, r#"mmm d, yy"#), "Jan 1, 24");
        assert_eq!(fmt_date(45292.0, r#"yyyy "y" m"#), "2024 y 1", "quoted text passes through");
        assert!(is_date_code("d-mmm") && !is_date_code(r#"0.0 "d""#) && !is_date_code("#,##0"));
    }

    #[test]
    fn date_category_labels_follow_midpoint_crossing_ticks() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        let x = format!(
            r#"<c:chartSpace {C}><c:chart><c:plotArea><c:areaChart>{}</c:areaChart><c:catAx/><c:valAx><c:crossBetween val="midCat"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#,
            r#"<c:ser><c:tx><c:v>Series</c:v></c:tx><c:cat><c:numRef><c:numCache><c:formatCode>m/d/yyyy</c:formatCode><c:pt idx="0"><c:v>37261</c:v></c:pt><c:pt idx="1"><c:v>37262</c:v></c:pt></c:numCache></c:numRef></c:cat><c:val><c:numRef><c:numCache><c:pt idx="0"><c:v>5</c:v></c:pt><c:pt idx="1"><c:v>6</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser>"#
        );
        let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 400.0, 200.0, &none, accents);
        let label = |wanted: &str| parts.iter().find(|part| part.text.iter().any(|b| b.as_para().is_some_and(|p| p.text.to_string() == wanted))).unwrap();
        let first = label("1/5/2002");
        let last = label("1/6/2002");
        assert!(first.rect[0] < 0.04, "first date sits at first category tick: {:?}", first.rect);
        assert!(last.rect[0] + last.rect[2] > 0.95, "last date sits at final category tick: {:?}", last.rect);
    }

    #[test]
    fn value_axis_uses_its_explicit_font_size_for_labels() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        let x = format!(
            r#"<c:chartSpace {C}><c:chart><c:plotArea><c:barChart><c:barDir val="col"/>{}</c:barChart><c:catAx/><c:valAx><c:txPr><a:p><a:pPr><a:defRPr sz="1800"/></a:pPr></a:p></c:txPr></c:valAx></c:plotArea></c:chart></c:chartSpace>"#,
            ser(0, "A", &[1.0, 2.0]),
        );
        let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 400.0, 200.0, &none, accents);
        let zero = parts.iter().filter_map(|part| part.text.iter().find_map(|b| b.as_para()))
            .find(|para| para.text.to_string() == "0").expect("zero axis label");
        assert_eq!(zero.mark.size, Some(36), "18pt OOXML axis labels");
    }

    #[test]
    fn automatic_value_axis_follows_the_data_range() {
        let none = |_: &El| None;
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let labels = |x: String| {
            let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 400.0, 300.0, &none, accents);
            texts(&parts)
        };
        // Data in the top sixth of their range (5 and 6): the axis starts at 4.4, as Word's does.
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:plotArea><c:areaChart>{}</c:areaChart><c:catAx/><c:valAx/></c:plotArea></c:chart></c:chartSpace>"#, ser(0, "A", &[5.0, 6.0]));
        let t = labels(x);
        assert!(t.contains(&"4.4".to_string()) && t.contains(&"6.2".to_string()), "{t:?}");
        // A fixed minimum keeps the automatic major unit for its length: -35..5 gets 5-point steps.
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:plotArea><c:lineChart>{}</c:lineChart><c:catAx/><c:valAx><c:scaling><c:min val="-35"/></c:scaling></c:valAx></c:plotArea></c:chart></c:chartSpace>"#, ser(0, "A", &[0.0, -30.0]));
        let t = labels(x);
        assert!(t.contains(&"-15".to_string()) && t.contains(&"-5".to_string()) && t.contains(&"-35".to_string()), "{t:?}");
    }

    #[test]
    fn placeholder_title_follows_its_text_properties() {
        let none = |_: &El| None;
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        // Several series and no title text: Word shows "Chart Title", regular when its properties say so.
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:title><c:txPr><a:p><a:pPr><a:defRPr sz="1400" b="0"/></a:pPr></a:p></c:txPr></c:title><c:plotArea><c:barChart>{}{}</c:barChart><c:catAx/><c:valAx/></c:plotArea></c:chart></c:chartSpace>"#, ser(0, "A", &[1.0]), ser(1, "B", &[2.0]));
        let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 400.0, 200.0, &none, accents);
        let title = parts.iter().filter_map(|p| p.text.iter().find_map(|b| b.as_para())).find(|p| p.text.to_string() == "Chart Title").expect("the placeholder title");
        assert_eq!(title.mark.bold, Some(false));
    }

    #[test]
    fn plot_areas_end_11_points_from_the_right() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        // One category, one column, no legend: the column is centred in the single slot and
        // (with a gap of 150%) a bar is 1/2.5 of the slot, so the plot's right edge follows.
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{}</c:barChart><c:catAx/><c:valAx/></c:plotArea></c:chart></c:chartSpace>"#, ser(0, "A", &[1.0]));
        let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 400.0, 300.0, &none, accents);
        let bar = parts.iter().find(|p| matches!(p.geom, Geom::Preset(..)) && p.fill == Some(accents[0])).expect("the column").rect;
        let (slot, centre) = (bar[2] * 2.5, bar[0] + bar[2] / 2.0);
        let right = centre + slot / 2.0;
        assert!((right - (1.0 - 11.0 / 400.0)).abs() < 0.001, "plot right edge at {right} of the chart width");
    }

    #[test]
    fn manual_legend_box_lays_its_entries_out_across_and_centred() {
        let none = |_: &El| None;
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        // A wide, short legend box (like Excel's full-width legend): one row of entries, centred in it.
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:plotArea><c:barChart>{}{}{}</c:barChart><c:catAx/><c:valAx/></c:plotArea><c:legend><c:legendPos val="r"/><c:layout><c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="0"/><c:y val="0.1"/><c:w val="1"/><c:h val="0.2"/></c:manualLayout></c:layout></c:legend></c:chart></c:chartSpace>"#, ser(0, "A", &[1.0]), ser(1, "B", &[2.0]), ser(2, "C", &[3.0]));
        let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 400.0, 200.0, &none, accents);
        let entries: Vec<&ShapePart> = ["A", "B", "C"].iter().map(|n| parts.iter().find(|p| p.text.iter().any(|b| b.as_para().is_some_and(|p| p.text.to_string() == *n))).expect(n)).collect();
        assert!(entries.iter().all(|p| (p.rect[1] - entries[0].rect[1]).abs() < 1e-4), "one row");
        let (first, last) = (entries[0].rect[0], entries[2].rect[0]);
        assert!(first > 0.2 && last < 0.8, "centred across the box: {first} .. {last}");
    }

    #[test]
    fn line_markers_follow_their_symbol_and_legend_keys_show_the_line() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        // Series 1 names a diamond of 8pt; series 2 is automatic, which draws a square.
        let x = format!(
            r#"<c:chartSpace {C}><c:chart><c:plotArea><c:lineChart>{}{}</c:lineChart><c:catAx/><c:valAx/></c:plotArea><c:legend><c:legendPos val="b"/></c:legend></c:chart></c:chartSpace>"#,
            ser(0, "Diamonds", &[1.0, 2.0]).replace("</c:tx>", r#"</c:tx><c:marker><c:symbol val="diamond"/><c:size val="8"/></c:marker>"#),
            ser(1, "Auto", &[2.0, 1.0]),
        );
        let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 400.0, 200.0, &none, accents);
        // Diamonds are filled paths, squares are rectangles; each series has two points and a legend key.
        let diamonds = parts.iter().filter(|p| matches!(p.geom, Geom::Paths(..)) && p.fill == Some(accents[0]) && p.line.is_none()).count();
        let squares = parts.iter().filter(|p| matches!(p.geom, Geom::Preset(..)) && p.fill == Some(accents[1])).count();
        assert_eq!((diamonds, squares), (3, 3), "{:?}", parts.iter().map(|p| (p.fill, p.line)).collect::<Vec<_>>());
        // The series' line and its legend key's line sample, both in the series colour.
        assert_eq!(parts.iter().filter(|p| matches!(p.geom, Geom::Paths(..)) && p.line == Some(accents[0]) && p.fill.is_none()).count(), 2);
    }

    #[test]
    fn column_overlap_and_gap_width_set_the_bar_pitch() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        // Two bars per cluster overlapping by 27% of a bar, clusters 219% of a bar apart.
        let x = format!(r#"<c:chartSpace {C}><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{}{}<c:gapWidth val="219"/><c:overlap val="-27"/></c:barChart><c:catAx/><c:valAx/></c:plotArea></c:chart></c:chartSpace>"#, ser(0, "A", &[1.0, 2.0]), ser(1, "B", &[1.0, 2.0]));
        let cs = crate::xml::parse(x.as_bytes()).unwrap();
        let parts = chart_parts(&cs, 400.0, 200.0, &none, accents);
        let bar = |fill: u32, cat: usize| parts.iter().filter(|p| matches!(p.geom, Geom::Preset(..)) && p.fill == Some(fill) && p.rect[3] > 0.05).nth(cat).map(|p| p.rect).unwrap();
        let (a0, b0, a1) = (bar(accents[0], 0), bar(accents[1], 0), bar(accents[0], 1));
        let bw = a0[2];
        assert!(((b0[0] - a0[0]) / bw - 1.27).abs() < 0.01, "{a0:?} {b0:?}");
        assert!(((a1[0] - a0[0]) / bw - 4.46).abs() < 0.02, "{a0:?} {a1:?}");
    }

    #[test]
    fn log_axis_numfmt_trendlines_and_error_bars() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        let x = format!(
            r#"<c:chartSpace {C}><c:chart><c:plotArea>
            <c:lineChart><c:grouping val="standard"/>
            <c:ser><c:idx val="0"/><c:tx><c:v>Growth</c:v></c:tx>
            <c:cat><c:strRef><c:strCache><c:pt idx="0"><c:v>Y1</c:v></c:pt><c:pt idx="1"><c:v>Y2</c:v></c:pt><c:pt idx="2"><c:v>Y3</c:v></c:pt></c:strCache></c:strRef></c:cat>
            <c:val><c:numRef><c:numCache><c:pt idx="0"><c:v>10</c:v></c:pt><c:pt idx="1"><c:v>100</c:v></c:pt><c:pt idx="2"><c:v>1000</c:v></c:pt></c:numCache></c:numRef></c:val>
            <c:errBars><c:errBarType val="both"/><c:errValType val="percentage"/><c:val val="10"/></c:errBars>
            <c:trendline><c:trendlineType val="linear"/></c:trendline>
            </c:ser></c:lineChart>
            <c:catAx/><c:valAx><c:scaling><c:logBase val="10"/></c:scaling><c:numFmt formatCode="$#,##0"/></c:valAx>
            </c:plotArea></c:chart></c:chartSpace>"#
        );
        let cs = crate::xml::parse(x.as_bytes()).unwrap();
        let parts = chart_parts(&cs, 360.0, 200.0, &none, accents);
        let t = texts(&parts);
        assert!(t.contains(&"$10".to_string()) && t.contains(&"$1,000".to_string()), "log + numFmt labels: {t:?}");
        assert!(parts.iter().any(|p| p.effects.line_dash == LineDash::Dash), "should draw dashed trendline");
        let err_lines = parts.iter().filter(|p| matches!(p.geom, Geom::Paths(..)) && p.line == Some(INK) && (p.line_w - 0.85).abs() < 0.01).count();
        assert_eq!(err_lines, 9, "3 points * (vertical + 2 caps) = 9 error bar segments");
    }

    #[test]
    fn smooth_dtable_explicit_axis_and_waterfall_chart() {
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;

        // 1. Smooth line chart + c:dTable + explicit c:min/c:max/c:majorUnit.
        let x = format!(
            r#"<c:chartSpace {C}><c:chart><c:plotArea>
            <c:lineChart><c:grouping val="standard"/>
            <c:ser><c:idx val="0"/><c:tx><c:v>Curve</c:v></c:tx><c:smooth val="1"/>
            <c:cat><c:strRef><c:strCache><c:pt idx="0"><c:v>Jan</c:v></c:pt><c:pt idx="1"><c:v>Feb</c:v></c:pt><c:pt idx="2"><c:v>Mar</c:v></c:pt></c:strCache></c:strRef></c:cat>
            <c:val><c:numRef><c:numCache><c:pt idx="0"><c:v>25</c:v></c:pt><c:pt idx="1"><c:v>60</c:v></c:pt><c:pt idx="2"><c:v>45</c:v></c:pt></c:numCache></c:numRef></c:val>
            </c:ser></c:lineChart>
            <c:dTable><c:showHorzBorder val="1"/><c:showVertBorder val="1"/><c:showOutline val="1"/><c:showKeys val="1"/></c:dTable>
            <c:catAx/><c:valAx><c:scaling><c:min val="0"/><c:max val="100"/></c:scaling><c:majorUnit val="25"/></c:valAx>
            </c:plotArea></c:chart></c:chartSpace>"#
        );
        let parts = chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 360.0, 220.0, &none, accents);
        let has_bezier = parts.iter().any(|p| match &p.geom {
            Geom::Paths(ps) => ps.iter().any(|(_, _, d, _, _)| d.contains('C')),
            _ => false,
        });
        assert!(has_bezier, "smooth line series should emit cubic Bezier C path");
        let t = texts(&parts);
        assert!(t.contains(&"Curve".to_string()) && t.contains(&"60".to_string()), "data table should render series name & values: {t:?}");
        assert!(t.contains(&"25".to_string()) && t.contains(&"75".to_string()) && t.contains(&"100".to_string()), "explicit min/max/majorUnit ticks: {t:?}");

        // 2. Modern Office 2016+ cx:chartSpace waterfall chart.
        let wf = r#"<cx:chartSpace xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
          <cx:chartData><cx:data id="0">
            <cx:strDim type="cat"><cx:lvl ptCount="4"><cx:pt idx="0">Start</cx:pt><cx:pt idx="1">Rev</cx:pt><cx:pt idx="2">Cost</cx:pt><cx:pt idx="3">Net</cx:pt></cx:lvl></cx:strDim>
            <cx:numDim type="val"><cx:lvl ptCount="4"><cx:pt idx="0">100</cx:pt><cx:pt idx="1">50</cx:pt><cx:pt idx="2">-30</cx:pt><cx:pt idx="3">120</cx:pt></cx:lvl></cx:numDim>
          </cx:data></cx:chartData>
          <cx:chart><cx:title><cx:tx><cx:rich><a:p><a:r><a:t>Cash Flow</a:t></a:r></a:p></cx:rich></cx:tx></cx:title>
            <cx:plotArea><cx:plotAreaRegion><cx:series layoutId="waterfall"><cx:dataId val="0"/><cx:layoutPr><cx:subtotals><cx:idx val="3"/></cx:subtotals></cx:layoutPr></cx:series></cx:plotAreaRegion></cx:plotArea>
          </cx:chart>
        </cx:chartSpace>"#;
        let wf_parts = chart_parts(&crate::xml::parse(wf.as_bytes()).unwrap(), 360.0, 220.0, &none, accents);
        let wt = texts(&wf_parts);
        assert!(wt.contains(&"Cash Flow".to_string()) && wt.contains(&"Net".to_string()), "waterfall title & categories: {wt:?}");
        assert!(wf_parts.iter().any(|p| p.fill == Some(accents[2])), "subtotal bar should use accent 2");
        assert!(wf_parts.iter().any(|p| p.effects.line_dash == LineDash::Dash), "waterfall should draw dashed connector lines");
    }

    #[test]
    fn chart_background_is_white_and_pie_rims_are_cubic_arcs() {
        // Measured in Word (issue #19): the background is white with no spPr fill, unfilled
        // with a:noFill; a 45° pie slice is one cubic and a 315° slice four.
        let accents = [0x4472C4FF, 0xED7D31FF, 0xA5A5A5FF, 0xFFC000FF, 0x5B9BD5FF, 0x70AD47FF];
        let none = |_: &El| None;
        let pie = |sp: &str| {
            let x = format!(r#"<c:chartSpace {C}><c:chart><c:plotArea><c:pieChart>{}</c:pieChart></c:plotArea></c:chart>{sp}</c:chartSpace>"#, ser(0, "Share", &[1.0, 7.0]));
            chart_parts(&crate::xml::parse(x.as_bytes()).unwrap(), 200.0, 200.0, &none, accents)
        };
        let parts = pie("");
        assert_eq!(parts[0].fill, Some(0xFFFFFFFF), "white background");
        let cubics: Vec<usize> = parts
            .iter()
            .filter_map(|p| match &p.geom {
                Geom::Paths(ps) => Some(ps.iter().map(|(_, _, d, _, _)| d.matches('C').count()).sum()),
                _ => None,
            })
            .filter(|n| *n > 0)
            .collect();
        assert_eq!(cubics, [1, 4], "cubic arcs per slice");
        let parts = pie(r#"<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>"#);
        assert!(parts.iter().all(|p| p.fill != Some(0xFFFFFFFF)), "noFill background");
    }
}

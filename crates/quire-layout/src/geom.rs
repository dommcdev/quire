//! Shape outlines: preset geometries and custom paths as polygons in a part's box, with its
//! rotation and flips applied, for the screen and PDF to fill and stroke alike.

use quire_model::*;

/// A contour: points, and whether it closes (and so can be filled).
pub struct Contour {
    pub points: Vec<[f32; 2]>,
    pub closed: bool,
    pub fill: bool,
    pub stroke: bool,
}

fn ellipse_pts(cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32, n: usize) -> Vec<[f32; 2]> {
    (0..=n).map(|i| {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        [cx + rx * a.cos(), cy + ry * a.sin()]
    })
    .collect()
}

fn rounded_rect(w: f32, h: f32, r: f32) -> Vec<[f32; 2]> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let mut v = Vec::new();
    v.extend(ellipse_pts(w - r, r, r, r, -FRAC_PI_2, 0.0, 6));
    v.extend(ellipse_pts(w - r, h - r, r, r, 0.0, FRAC_PI_2, 6));
    v.extend(ellipse_pts(r, h - r, r, r, FRAC_PI_2, PI, 6));
    v.extend(ellipse_pts(r, r, r, r, PI, PI + FRAC_PI_2, 6));
    v
}

fn regular(n: usize, w: f32, h: f32, start: f32) -> Vec<[f32; 2]> {
    (0..n).map(|i| {
        let a = start + std::f32::consts::TAU * i as f32 / n as f32;
        [w / 2.0 + w / 2.0 * a.cos(), h / 2.0 + h / 2.0 * a.sin()]
    })
    .collect()
}

/// A rectangle with corners of radius `r` and a callout tail to `tip` from the side facing it
/// (none when the tip is inside).
fn rect_callout(w: f32, h: f32, r: f32, tip: [f32; 2]) -> Vec<[f32; 2]> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let (dx, dy) = (tip[0] - w / 2.0, tip[1] - h / 2.0);
    let inside = tip[0] >= 0.0 && tip[0] <= w && tip[1] >= 0.0 && tip[1] <= h;
    // Side: 0 top, 1 right, 2 bottom, 3 left; the base a sixth of the side, toward the tip.
    let side = if inside { 4 } else if dx.abs() / w.max(1e-3) > dy.abs() / h.max(1e-3) { if dx > 0.0 { 1 } else { 3 } } else if dy > 0.0 { 2 } else { 0 };
    let base = |len: f32, d: f32| {
        let c = len / 2.0 + d.clamp(-len / 4.0, len / 4.0);
        (c - len / 12.0, c + len / 12.0)
    };
    let corner = |cx: f32, cy: f32, a0: f32| ellipse_pts(cx, cy, r, r, a0, a0 + FRAC_PI_2, 6);
    let mut v = Vec::new();
    v.extend(corner(r, r, PI));
    if side == 0 {
        let (b0, b1) = base(w, dx);
        v.extend([[b0, 0.0], tip, [b1, 0.0]]);
    }
    v.extend(corner(w - r, r, -FRAC_PI_2));
    if side == 1 {
        let (b0, b1) = base(h, dy);
        v.extend([[w, b0], tip, [w, b1]]);
    }
    v.extend(corner(w - r, h - r, 0.0));
    if side == 2 {
        let (b0, b1) = base(w, dx);
        v.extend([[b1, h], tip, [b0, h]]);
    }
    v.extend(corner(r, h - r, FRAC_PI_2));
    if side == 3 {
        let (b0, b1) = base(h, dy);
        v.extend([[0.0, b1], tip, [0.0, b0]]);
    }
    v
}

/// An ellipse filling the box with a wedge out to `tip`, its base 11° either side of the tip's
/// direction (as Word draws `wedgeEllipseCallout`).
fn ellipse_callout(w: f32, h: f32, tip: [f32; 2]) -> Vec<[f32; 2]> {
    let (rx, ry) = (w / 2.0, h / 2.0);
    let a = ((tip[1] - ry) / ry.max(1e-3)).atan2((tip[0] - rx) / rx.max(1e-3));
    let half = 11f32.to_radians();
    let mut v = ellipse_pts(rx, ry, rx, ry, a + half, a + std::f32::consts::TAU - half, 48);
    let (nx, ny) = ((tip[0] - rx) / rx.max(1e-3), (tip[1] - ry) / ry.max(1e-3));
    if nx * nx + ny * ny > 1.0 {
        v.push(tip);
    }
    v
}

/// A cloud: the outer edge of ten overlapping lobes around an ellipse filling the box.
fn cloud_pts(w: f32, h: f32) -> Vec<[f32; 2]> {
    use std::f32::consts::TAU;
    let (n, d, r) = (10, 0.72f32, 0.28f32);
    (0..180)
        .map(|i| {
            let t = TAU * i as f32 / 180.0;
            // The farthest a ray from the centre at `t` meets any lobe (unit circle space).
            let far = (0..n)
                .map(|k| {
                    let a = t - (TAU * k as f32 / n as f32 + 0.3);
                    let s = d * a.sin();
                    if s.abs() > r { 0.0 } else { d * a.cos() + (r * r - s * s).sqrt() }
                })
                .fold(0.0f32, f32::max);
            [w / 2.0 + w / 2.0 * far * t.cos(), h / 2.0 + h / 2.0 * far * t.sin()]
        })
        .collect()
}

/// A preset's outline in a `w`×`h` box: (points, closed).
fn preset(name: &str, adj: &[i64], w: f32, h: f32) -> Vec<(Vec<[f32; 2]>, bool)> {
    let a = |i: usize, d: i64| adj.get(i).copied().unwrap_or(d) as f32 / 100_000.0;
    let m = w.min(h);
    let closed = |p: Vec<[f32; 2]>| vec![(p, true)];
    match name {
        "line" | "straightConnector1" | "bentConnector2" | "bentConnector3" | "curvedConnector3" => vec![(vec![[0.0, 0.0], [w, h]], false)],
        "cloud" => closed(cloud_pts(w, h)),
        "ellipse" | "flowChartConnector" | "donut" | "flowChartOnlineStorage" => closed(ellipse_pts(w / 2.0, h / 2.0, w / 2.0, h / 2.0, 0.0, std::f32::consts::TAU, 48)),
        // Callouts: the tail's tip is offset from the centre by adj1, adj2 of the size.
        "wedgeRectCallout" | "wedgeRoundRectCallout" => {
            let tip = [w / 2.0 + a(0, -20_833) * w, h / 2.0 + a(1, 62_500) * h];
            let r = if name == "wedgeRoundRectCallout" { a(2, 16_667) * m } else { 0.0 };
            closed(rect_callout(w, h, r, tip))
        }
        "wedgeEllipseCallout" => closed(ellipse_callout(w, h, [w / 2.0 + a(0, -20_833) * w, h / 2.0 + a(1, 62_500) * h])),
        "cloudCallout" => {
            // A cloud (drawn as an ellipse) and three shrinking bubbles out to the tip.
            let tip = [w / 2.0 + a(0, -20_833) * w, h / 2.0 + a(1, 62_500) * h];
            let mut v = closed(cloud_pts(w, h));
            let ang = ((tip[1] - h / 2.0) / (h / 2.0).max(1e-3)).atan2((tip[0] - w / 2.0) / (w / 2.0).max(1e-3));
            let edge = [w / 2.0 + w / 2.0 * ang.cos(), h / 2.0 + h / 2.0 * ang.sin()];
            for (t, r) in [(1.0f32, 0.035f32), (0.62, 0.06), (0.25, 0.085)] {
                let c = [edge[0] + (tip[0] - edge[0]) * t, edge[1] + (tip[1] - edge[1]) * t];
                v.push((ellipse_pts(c[0], c[1], r * m, r * m, 0.0, std::f32::consts::TAU, 16), true));
            }
            v
        }
        "roundRect" | "flowChartAlternateProcess" | "snip1Rect" | "round1Rect" | "round2SameRect" => closed(rounded_rect(w, h, a(0, 16_667) * m)),
        "flowChartTerminator" => closed(rounded_rect(w, h, h / 2.0)),
        "triangle" | "flowChartExtract" => closed(vec![[w * a(0, 50_000), 0.0], [w, h], [0.0, h]]),
        "rtTriangle" => closed(vec![[0.0, 0.0], [w, h], [0.0, h]]),
        "diamond" | "flowChartDecision" => closed(vec![[w / 2.0, 0.0], [w, h / 2.0], [w / 2.0, h], [0.0, h / 2.0]]),
        "parallelogram" | "flowChartInputOutput" => {
            let o = a(0, 25_000) * m;
            closed(vec![[o, 0.0], [w, 0.0], [w - o, h], [0.0, h]])
        }
        "trapezoid" => {
            let o = a(0, 25_000) * m;
            closed(vec![[0.0, h], [o, 0.0], [w - o, 0.0], [w, h]])
        }
        "pentagon" => closed(regular(5, w, h, -std::f32::consts::FRAC_PI_2)),
        "hexagon" => {
            let o = a(0, 25_000) * m;
            closed(vec![[o, 0.0], [w - o, 0.0], [w, h / 2.0], [w - o, h], [o, h], [0.0, h / 2.0]])
        }
        "octagon" => {
            let o = a(0, 29_289) * m;
            closed(vec![[o, 0.0], [w - o, 0.0], [w, o], [w, h - o], [w - o, h], [o, h], [0.0, h - o], [0.0, o]])
        }
        "star5" | "star4" | "star6" | "star8" => {
            let n: usize = name[4..].parse().unwrap_or(5);
            let inner = if n == 5 { a(0, 19_098) * 2.0 } else { 0.5 };
            closed((0..n * 2)
                .map(|i| {
                    let ang = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / n as f32;
                    let r = if i % 2 == 0 { 1.0 } else { inner };
                    [w / 2.0 + w / 2.0 * r * ang.cos(), h / 2.0 + h / 2.0 * r * ang.sin()]
                })
                .collect())
        }
        "rightArrow" | "leftArrow" | "upArrow" | "downArrow" => {
            let vertical = name == "upArrow" || name == "downArrow";
            let (len, thick) = if vertical { (h, w) } else { (w, h) };
            let t = thick * a(0, 50_000) / 2.0;
            let hl = (m * a(1, 50_000)).min(len);
            let c = thick / 2.0;
            let pts = vec![[0.0, c - t], [len - hl, c - t], [len - hl, 0.0], [len, c], [len - hl, thick], [len - hl, c + t], [0.0, c + t]];
            let map = |p: [f32; 2]| match name {
                "leftArrow" => [len - p[0], p[1]],
                "downArrow" => [p[1], p[0]],
                "upArrow" => [p[1], len - p[0]],
                _ => p,
            };
            closed(pts.into_iter().map(map).collect())
        }
        "chevron" => {
            let o = (a(0, 50_000) * m).min(w);
            closed(vec![[0.0, 0.0], [w - o, 0.0], [w, h / 2.0], [w - o, h], [0.0, h], [o, h / 2.0]])
        }
        "homePlate" => {
            let o = (a(0, 50_000) * m).min(w);
            closed(vec![[0.0, 0.0], [w - o, 0.0], [w, h / 2.0], [w - o, h], [0.0, h]])
        }
        "plus" | "mathPlus" => {
            let o = a(0, 25_000) * m;
            closed(vec![[o, 0.0], [w - o, 0.0], [w - o, o], [w, o], [w, h - o], [w - o, h - o], [w - o, h], [o, h], [o, h - o], [0.0, h - o], [0.0, o], [o, o]])
        }
        _ => closed(vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]),
    }
}

/// Flattens SVG path data (absolute M, L, C, Q, Z) into contours, scaled by `sx`, `sy`.
fn flatten(d: &str, sx: f32, sy: f32) -> Vec<(Vec<[f32; 2]>, bool)> {
    let mut out = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let mut pos = [0.0f32, 0.0];
    let mut toks = d.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).peekable();
    let mut cmd = 'M';
    let mut nums: Vec<f32> = Vec::new();
    let flush_cmd = |cmd: char, nums: &[f32], cur: &mut Vec<[f32; 2]>, out: &mut Vec<(Vec<[f32; 2]>, bool)>, pos: &mut [f32; 2]| {
        let p = |i: usize| [nums[i] * sx, nums[i + 1] * sy];
        match cmd {
            'M' if nums.len() >= 2 => {
                if cur.len() > 1 {
                    out.push((std::mem::take(cur), false));
                }
                cur.clear();
                *pos = p(0);
                cur.push(*pos);
            }
            'L' if nums.len() >= 2 => {
                *pos = p(0);
                cur.push(*pos);
            }
            'C' if nums.len() >= 6 => {
                let (a, b, c) = (p(0), p(2), p(4));
                let s = *pos;
                for k in 1..=12 {
                    let t = k as f32 / 12.0;
                    let u = 1.0 - t;
                    cur.push([
                        u * u * u * s[0] + 3.0 * u * u * t * a[0] + 3.0 * u * t * t * b[0] + t * t * t * c[0],
                        u * u * u * s[1] + 3.0 * u * u * t * a[1] + 3.0 * u * t * t * b[1] + t * t * t * c[1],
                    ]);
                }
                *pos = c;
            }
            'Q' if nums.len() >= 4 => {
                let (a, c) = (p(0), p(2));
                let s = *pos;
                for k in 1..=8 {
                    let t = k as f32 / 8.0;
                    let u = 1.0 - t;
                    cur.push([u * u * s[0] + 2.0 * u * t * a[0] + t * t * c[0], u * u * s[1] + 2.0 * u * t * a[1] + t * t * c[1]]);
                }
                *pos = c;
            }
            'Z' => {
                if cur.len() > 1 {
                    out.push((std::mem::take(cur), true));
                }
            }
            _ => {}
        }
    };
    while let Some(t) = toks.next() {
        let (head, rest) = t.split_at(t.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(t.len()));
        if !head.is_empty() {
            flush_cmd(cmd, &nums, &mut cur, &mut out, &mut pos);
            nums.clear();
            cmd = head.chars().next().unwrap_or('M');
            if cmd == 'Z' {
                flush_cmd('Z', &[], &mut cur, &mut out, &mut pos);
                cmd = ' ';
            }
        }
        if let Ok(v) = rest.parse::<f32>() {
            nums.push(v);
        }
        let _ = toks.peek();
    }
    flush_cmd(cmd, &nums, &mut cur, &mut out, &mut pos);
    if cur.len() > 1 {
        out.push((cur, false));
    }
    out
}

/// The part's contours in a `w`×`h` box at the origin, rotated and flipped about its centre.
pub fn part_contours(part: &ShapePart, w: f32, h: f32) -> Vec<Contour> {
    let mut cs: Vec<Contour> = match &part.geom {
        Geom::Preset(name, adj) => {
            let is_line = matches!(&**name, "line" | "straightConnector1" | "bentConnector2" | "bentConnector3" | "curvedConnector3");
            preset(name, adj, w, h).into_iter().map(|(points, closed)| Contour { points, closed, fill: closed && !is_line, stroke: true }).collect()
        }
        Geom::Paths(paths) => paths
            .iter()
            .flat_map(|(pw, ph, d, fill, stroke)| {
                let (sx, sy) = (if *pw > 0.0 { w / pw } else { 1.0 }, if *ph > 0.0 { h / ph } else { 1.0 });
                flatten(d, sx, sy).into_iter().map(move |(points, closed)| Contour { points, closed, fill: *fill, stroke: *stroke })
            })
            .collect(),
    };
    let (cx, cy) = (w / 2.0, h / 2.0);
    let (sin, cos) = part.rot.to_radians().sin_cos();
    for c in &mut cs {
        for p in &mut c.points {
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
    cs
}

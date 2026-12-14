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
        "line" | "straightConnector1" => vec![(vec![[0.0, 0.0], [w, h]], false)],
        "bentConnector2" => vec![(vec![[0.0, 0.0], [w, 0.0], [w, h]], false)],
        "bentConnector3" => {
            let mx = w * a(0, 50_000);
            vec![(vec![[0.0, 0.0], [mx, 0.0], [mx, h], [w, h]], false)]
        }
        "curvedConnector3" => {
            let mx = w * a(0, 50_000);
            let pts: Vec<[f32; 2]> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    let u = 1.0 - t;
                    [
                        3.0 * u * u * t * mx + 3.0 * u * t * t * mx + t * t * t * w,
                        3.0 * u * t * t * h + t * t * t * h,
                    ]
                })
                .collect();
            vec![(pts, false)]
        }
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
        "star4" | "star5" | "star6" | "star7" | "star8" | "star10" | "star12" | "star16" | "star24" | "star32" => {
            let n: usize = name[4..].parse().unwrap_or(5);
            let inner = if n == 5 { a(0, 19_098) * 2.0 } else { a(0, 37_500).clamp(0.15, 0.9) };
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
        "leftRightArrow" | "upDownArrow" => {
            let vertical = name == "upDownArrow";
            let (len, thick) = if vertical { (h, w) } else { (w, h) };
            let t = thick * a(0, 50_000) / 2.0;
            let hl = (m * a(1, 50_000)).min(len / 2.0);
            let c = thick / 2.0;
            let pts = vec![
                [0.0, c], [hl, 0.0], [hl, c - t], [len - hl, c - t], [len - hl, 0.0], [len, c],
                [len - hl, thick], [len - hl, c + t], [hl, c + t], [hl, thick],
            ];
            let map = |p: [f32; 2]| if vertical { [p[1], p[0]] } else { p };
            closed(pts.into_iter().map(map).collect())
        }
        "notchedRightArrow" => {
            let t = h * a(0, 50_000) / 2.0;
            let hl = (m * a(1, 50_000)).min(w);
            let c = h / 2.0;
            let notch = (hl * 0.5).min(w - hl);
            closed(vec![[0.0, c - t], [w - hl, c - t], [w - hl, 0.0], [w, c], [w - hl, h], [w - hl, c + t], [0.0, c + t], [notch, c]])
        }
        "bentArrow" => {
            let sw = (m * a(0, 25_000)).min(w * 0.4).min(h * 0.4);
            let hw = sw * 1.8;
            let hl = (m * a(2, 25_000)).min(w * 0.4);
            let yc = (hw / 2.0).min(h * 0.35);
            closed(vec![
                [0.0, h], [0.0, yc + sw / 2.0], [0.0, yc - sw / 2.0],
                [w - hl, yc - sw / 2.0], [w - hl, 0.0], [w, yc],
                [w - hl, yc * 2.0], [w - hl, yc + sw / 2.0], [sw, yc + sw / 2.0], [sw, h],
            ])
        }
        "uturnArrow" => {
            let sw = (m * a(0, 25_000)).min(w * 0.3);
            let hl = (m * a(2, 25_000)).min(h * 0.35);
            let ah = (sw * 1.6).min(w * 0.45);
            let rx = w - ah / 2.0;
            closed(vec![
                [0.0, h], [0.0, sw], [sw, 0.0], [rx + sw / 2.0, 0.0],
                [rx + sw / 2.0, h - hl], [w, h - hl], [rx, h], [rx - ah / 2.0, h - hl],
                [rx - sw / 2.0, h - hl], [rx - sw / 2.0, sw], [sw, sw], [sw, h],
            ])
        }
        "flowChartPreparation" => {
            let o = (0.2 * w).min(h / 2.0);
            closed(vec![[o, 0.0], [w - o, 0.0], [w, h / 2.0], [w - o, h], [o, h], [0.0, h / 2.0]])
        }
        "flowChartDocument" => {
            let mut pts = vec![[0.0, 0.0], [w, 0.0], [w, h * 0.84]];
            for i in (0..=20).rev() {
                let t = i as f32 / 20.0;
                let y = h * (0.88 + 0.11 * (t * std::f32::consts::TAU).sin());
                pts.push([w * t, y]);
            }
            closed(pts)
        }
        "flowChartManualInput" => closed(vec![[0.0, h * 0.2], [w, 0.0], [w, h], [0.0, h]]),
        "flowChartCard" => {
            let o = m * 0.2;
            closed(vec![[o, 0.0], [w, 0.0], [w, h], [0.0, h], [0.0, o]])
        }
        "flowChartDelay" => {
            use std::f32::consts::FRAC_PI_2;
            let r = (h / 2.0).min(w / 2.0);
            let mut pts = vec![[0.0, 0.0], [w - r, 0.0]];
            pts.extend(ellipse_pts(w - r, h / 2.0, r, h / 2.0, -FRAC_PI_2, FRAC_PI_2, 16));
            pts.push([0.0, h]);
            closed(pts)
        }
        "flowChartPredefinedProcess" => {
            let o = w * 0.125;
            vec![
                (vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]], true),
                (vec![[o, 0.0], [o, h]], false),
                (vec![[w - o, 0.0], [w - o, h]], false),
            ]
        }
        "leftBracket" | "rightBracket" => {
            let r = (a(0, 8_333) * m).min(h / 4.0);
            let pts = if name == "leftBracket" {
                vec![[w, 0.0], [r, 0.0], [0.0, r], [0.0, h - r], [r, h], [w, h]]
            } else {
                vec![[0.0, 0.0], [w - r, 0.0], [w, r], [w, h - r], [w - r, h], [0.0, h]]
            };
            vec![(pts, false)]
        }
        "leftBrace" | "rightBrace" => {
            let r = (a(0, 8_333) * m).min(h / 6.0);
            let mid = h * a(1, 50_000).clamp(0.15, 0.85);
            let mx = w / 2.0;
            let pts = vec![
                [w, 0.0], [mx + r, 0.0], [mx, r], [mx, (mid - r).max(r)],
                [0.0, mid],
                [mx, (mid + r).min(h - r)], [mx, h - r], [mx + r, h], [w, h],
            ];
            let pts = if name == "rightBrace" {
                pts.into_iter().map(|p| [w - p[0], p[1]]).collect()
            } else {
                pts
            };
            vec![(pts, false)]
        }
        "blockArc" => {
            let a0 = (adj.first().copied().unwrap_or(10_800_000) as f32 / 60_000.0).to_radians();
            let a1 = (adj.get(1).copied().unwrap_or(0) as f32 / 60_000.0).to_radians();
            let sweep = if a1 > a0 { a1 - a0 } else { a1 + std::f32::consts::TAU - a0 };
            let thick = a(2, 25_000).clamp(0.05, 0.48);
            let (rx, ry) = (w / 2.0, h / 2.0);
            let (irx, iry) = ((rx - m * thick).max(0.0), (ry - m * thick).max(0.0));
            let mut pts = ellipse_pts(rx, ry, rx, ry, a0, a0 + sweep, 32);
            let inner = ellipse_pts(rx, ry, irx, iry, a0, a0 + sweep, 32);
            pts.extend(inner.into_iter().rev());
            closed(pts)
        }
        "heart" => {
            let pts: Vec<[f32; 2]> = (0..64)
                .map(|i| {
                    let t = std::f32::consts::TAU * i as f32 / 64.0;
                    let hx = 16.0 * t.sin().powi(3);
                    let hy = -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos());
                    [w * (0.5 + hx / 34.0), h * (0.45 + hy / 32.0)]
                })
                .collect();
            closed(pts)
        }
        "lightningBolt" => closed(vec![
            [w * 0.40, 0.0], [w * 0.0, h * 0.22], [w * 0.34, h * 0.44],
            [w * 0.20, h * 0.54], [w * 0.52, h * 0.72], [w * 0.40, h * 0.80],
            [w * 1.0, h * 1.0], [w * 0.65, h * 0.66], [w * 0.76, h * 0.58],
            [w * 0.50, h * 0.36], [w * 0.62, h * 0.28],
        ]),
        "ribbon" | "ribbon2" => {
            let fold = w * 0.14;
            let drop = h * 0.18;
            if name == "ribbon2" {
                closed(vec![
                    [0.0, h], [fold * 0.5, h - drop], [0.0, h - drop * 2.0],
                    [fold, h - drop * 2.0], [fold, 0.0], [w - fold, 0.0],
                    [w - fold, h - drop * 2.0], [w, h - drop * 2.0],
                    [w - fold * 0.5, h - drop], [w, h], [w - fold * 1.4, h],
                    [w - fold * 1.4, h - drop], [fold * 1.4, h - drop], [fold * 1.4, h],
                ])
            } else {
                closed(vec![
                    [0.0, 0.0], [fold * 1.4, 0.0], [fold * 1.4, drop],
                    [w - fold * 1.4, drop], [w - fold * 1.4, 0.0], [w, 0.0],
                    [w - fold * 0.5, drop], [w, drop * 2.0], [w - fold, drop * 2.0],
                    [w - fold, h], [fold, h], [fold, drop * 2.0], [0.0, drop * 2.0],
                    [fold * 0.5, drop],
                ])
            }
        }
        "wave" | "doubleWave" => {
            let amp = h * a(0, 12_500).clamp(0.02, 0.25);
            let cycles = if name == "doubleWave" { 2.0 } else { 1.0 };
            let mut pts = Vec::new();
            for i in 0..=24 {
                let t = i as f32 / 24.0;
                pts.push([w * t, amp + amp * (t * cycles * std::f32::consts::TAU).sin()]);
            }
            for i in (0..=24).rev() {
                let t = i as f32 / 24.0;
                pts.push([w * t, h - amp + amp * (t * cycles * std::f32::consts::TAU).sin()]);
            }
            closed(pts)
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

/// Samples a `LinearGradient` at `t` in `0.0..=1.0`, returning `0xRRGGBBAA`.
pub fn sample_gradient(grad: &LinearGradient, t: f32) -> u32 {
    if grad.stops.is_empty() {
        return 0;
    }
    let t = t.clamp(0.0, 1.0);
    if t <= grad.stops[0].0 {
        return grad.stops[0].1;
    }
    for w in grad.stops.windows(2) {
        let ((p0, c0), (p1, c1)) = (w[0], w[1]);
        if t <= p1 {
            let u = if (p1 - p0).abs() < 1e-6 { 0.0 } else { ((t - p0) / (p1 - p0)).clamp(0.0, 1.0) };
            let lerp = |shift: u32| -> u32 {
                let a = ((c0 >> shift) & 0xFF) as f32;
                let b = ((c1 >> shift) & 0xFF) as f32;
                ((a + (b - a) * u).round().clamp(0.0, 255.0) as u32) << shift
            };
            return lerp(24) | lerp(16) | lerp(8) | lerp(0);
        }
    }
    grad.stops.last().unwrap().1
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

/// Slices a closed contour into `steps` gradient bands so screen and PDF render identical linear gradients.
pub fn gradient_strips(pts: &[[f32; 2]], grad: &LinearGradient, steps: usize) -> Vec<(Vec<[f32; 2]>, u32)> {
    if pts.len() < 3 || grad.stops.is_empty() {
        return Vec::new();
    }
    let rad = grad.angle.to_radians();
    let (ux, uy) = (rad.cos(), rad.sin());
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for p in pts {
        let d = p[0] * ux + p[1] * uy;
        lo = lo.min(d);
        hi = hi.max(d);
    }
    let span = hi - lo;
    if span < 1e-4 {
        return vec![(pts.to_vec(), sample_gradient(grad, 0.5))];
    }
    let n = steps.clamp(4, 48);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t0 = i as f32 / n as f32;
        let t1 = (i + 1) as f32 / n as f32;
        let d0 = lo + span * t0 - 0.15;
        let d1 = lo + span * t1 + 0.15;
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

/// Subdivides a polyline according to `dash` into stroked sub-polylines.
pub fn dash_polyline(pts: &[[f32; 2]], closed: bool, dash: LineDash, line_w: f32) -> Vec<Vec<[f32; 2]>> {
    if pts.len() < 2 || dash == LineDash::Solid {
        return vec![pts.to_vec()];
    }
    let w = line_w.max(0.75);
    let pattern: &[f32] = match dash {
        LineDash::Solid => return vec![pts.to_vec()],
        LineDash::Dot => &[w, w * 2.0],
        LineDash::Dash => &[w * 4.0, w * 3.0],
        LineDash::DashDot => &[w * 4.0, w * 2.5, w, w * 2.5],
        LineDash::LongDash => &[w * 8.0, w * 3.0],
        LineDash::LongDashDot => &[w * 8.0, w * 2.5, w, w * 2.5],
    };
    let n_segs = if closed { pts.len() } else { pts.len() - 1 };
    let mut out = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let mut pi = 0usize;
    let mut rem = pattern[0];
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
                rem = pattern[pi];
                drawing = pi % 2 == 0;
            }
        }
    }
    if drawing && cur.len() >= 2 {
        out.push(cur);
    }
    out
}

/// Generates arrow head contours for open polylines (`head` at start, `tail` at end).
pub fn arrow_heads(pts: &[[f32; 2]], line_w: f32, head: ArrowEnd, tail: ArrowEnd) -> Vec<Contour> {
    if pts.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let sz = (line_w * 4.0).clamp(4.0, 24.0);
    let mut add = |tip: [f32; 2], from: [f32; 2], kind: ArrowEnd| {
        if kind == ArrowEnd::None {
            return;
        }
        let (dx, dy) = (tip[0] - from[0], tip[1] - from[1]);
        let len = dx.hypot(dy);
        if len < 1e-4 {
            return;
        }
        let (ux, uy) = (dx / len, dy / len);
        let (px, py) = (-uy, ux);
        match kind {
            ArrowEnd::Triangle => {
                let b = [tip[0] - ux * sz, tip[1] - uy * sz];
                let hw = sz * 0.55;
                out.push(Contour {
                    points: vec![tip, [b[0] + px * hw, b[1] + py * hw], [b[0] - px * hw, b[1] - py * hw]],
                    closed: true,
                    fill: true,
                    stroke: false,
                });
            }
            ArrowEnd::Stealth => {
                let b = [tip[0] - ux * sz * 1.15, tip[1] - uy * sz * 1.15];
                let notch = [tip[0] - ux * sz * 0.72, tip[1] - uy * sz * 0.72];
                let hw = sz * 0.55;
                out.push(Contour {
                    points: vec![tip, [b[0] + px * hw, b[1] + py * hw], notch, [b[0] - px * hw, b[1] - py * hw]],
                    closed: true,
                    fill: true,
                    stroke: false,
                });
            }
            ArrowEnd::Open => {
                let b = [tip[0] - ux * sz, tip[1] - uy * sz];
                let hw = sz * 0.55;
                out.push(Contour {
                    points: vec![[b[0] + px * hw, b[1] + py * hw], tip, [b[0] - px * hw, b[1] - py * hw]],
                    closed: false,
                    fill: false,
                    stroke: true,
                });
            }
            ArrowEnd::Diamond => {
                let c = [tip[0] - ux * sz * 0.5, tip[1] - uy * sz * 0.5];
                let b = [tip[0] - ux * sz, tip[1] - uy * sz];
                let hw = sz * 0.5;
                out.push(Contour {
                    points: vec![tip, [c[0] + px * hw, c[1] + py * hw], b, [c[0] - px * hw, c[1] - py * hw]],
                    closed: true,
                    fill: true,
                    stroke: false,
                });
            }
            ArrowEnd::Oval => {
                let r = sz * 0.42;
                let c = [tip[0] - ux * r, tip[1] - uy * r];
                out.push(Contour {
                    points: ellipse_pts(c[0], c[1], r, r, 0.0, std::f32::consts::TAU, 16),
                    closed: true,
                    fill: true,
                    stroke: false,
                });
            }
            ArrowEnd::None => {}
        }
    };
    add(pts[0], pts[1], head);
    add(pts[pts.len() - 1], pts[pts.len() - 2], tail);
    out
}

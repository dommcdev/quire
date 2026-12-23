//! `draw:enhanced-geometry`: the outline of an ODF custom shape.

use std::collections::HashMap;
use std::fmt::Write;

use quire_model::Geom;

use crate::xml::El;

/// The geometry of a `w` by `h` shape and, where that isn't its preset's, the box of its text in
/// fractions of it.
pub fn geometry(g: &El, w: f32, h: f32) -> (Geom, Option<[f32; 4]>) {
    let kind = g.attr("draw:type").unwrap_or("");
    let mods: Vec<f64> = g.attr("draw:modifiers").unwrap_or("").split([' ', ',']).filter_map(|v| v.parse().ok()).collect();
    let rect = || Geom::Preset("rect".into(), Vec::new());
    // LibreOffice's names for DrawingML's own shapes.
    if let Some(name) = kind.strip_prefix("ooxml-") {
        let adj = |i: usize| if mods.len() == 1 { "adj".into() } else { format!("adj{}", i + 1).into() };
        let known = !matches!(name, "non-primitive" | "rect");
        return (if known { Geom::Preset(name.into(), mods.iter().enumerate().map(|(i, v)| (adj(i), *v as i64)).collect()) } else { rect() }, None);
    }
    // These keep their corners' shape whatever the size, as the presets do.
    let preset = match kind {
        "rectangle" => Some(("rect", false)),
        "ellipse" => Some(("ellipse", false)),
        "diamond" => Some(("diamond", false)),
        "round-rectangle" => Some(("roundRect", true)),
        "octagon" => Some(("octagon", true)),
        _ => None,
    };
    if let Some((name, adjusts)) = preset {
        let adj = mods.first().filter(|_| adjusts).map(|v| ("adj".into(), (v / 21_600.0 * 100_000.0).round() as i64));
        return (Geom::Preset(name.into(), adj.into_iter().collect()), None);
    }
    let Some(path) = g.attr("draw:enhanced-path").filter(|p| !p.trim().is_empty()) else { return (rect(), None) };
    let view: Vec<f64> = g.attr("svg:viewBox").unwrap_or("").split([' ', ',']).filter_map(|v| v.parse().ok()).collect();
    let [x0, y0, vw, vh] = view[..] else { return (rect(), None) };
    if vw <= 0.0 || vh <= 0.0 || w <= 0.0 || h <= 0.0 {
        return (rect(), None);
    }
    // With stretch points the outline is scaled alike both ways, and as wide or high as that makes it.
    let (mut fw, mut fh) = (vw, vh);
    let (cw, ch) = (w as f64 / vw, h as f64 / vh);
    if g.attr("draw:path-stretchpoint-x").is_some() && cw > ch {
        fw = w as f64 / ch;
    }
    if g.attr("draw:path-stretchpoint-y").is_some() && ch > cw {
        fh = h as f64 / cw;
    }
    let mut f = Formulas {
        text: g.children_named("draw:equation").filter_map(|e| Some((e.attr("draw:name")?, e.attr("draw:formula")?))).collect(),
        done: HashMap::new(),
        mods: &mods,
        view: [x0, y0, x0 + fw, y0 + fh],
        depth: 0,
    };
    let mut t = path_tokens(path).into_iter().peekable();
    let mut paths = Vec::new();
    let (mut d, mut fill, mut stroke) = (String::new(), true, true);
    let mut cur = [x0, y0];
    while let Some(tok) = t.next() {
        let Some(cmd) = tok.chars().next().filter(|c| c.is_ascii_uppercase()) else { continue };
        let mut args = Vec::new();
        while let Some(a) = t.next_if(|a| !a.starts_with(|c: char| c.is_ascii_uppercase())) {
            args.push(f.value(a));
        }
        let pts: Vec<[f64; 2]> = args.chunks_exact(2).map(|p| [p[0], p[1]]).collect();
        let mut to = |d: &mut String, op: char, ps: &[[f64; 2]]| {
            d.push(op);
            for p in ps {
                write!(d, "{} {} ", (p[0] - x0) as f32, (p[1] - y0) as f32).ok();
            }
            cur = ps[ps.len() - 1];
        };
        match cmd {
            'M' | 'L' => {
                for (i, p) in pts.iter().enumerate() {
                    to(&mut d, if cmd == 'M' && i == 0 { 'M' } else { 'L' }, &[*p]);
                }
            }
            'C' => pts.chunks_exact(3).for_each(|p| to(&mut d, 'C', p)),
            'Q' => {
                for p in pts.chunks_exact(2) {
                    // As a cubic curve.
                    let near = |a: [f64; 2]| [a[0] + (p[0][0] - a[0]) * 2.0 / 3.0, a[1] + (p[0][1] - a[1]) * 2.0 / 3.0];
                    let c = [near(cur), near(p[1]), p[1]];
                    d.push('C');
                    for q in c {
                        write!(d, "{} {} ", (q[0] - x0) as f32, (q[1] - y0) as f32).ok();
                    }
                    cur = p[1];
                }
            }
            // Quarters of ellipses, leaving along one axis and the other by turns.
            'X' | 'Y' => {
                for (i, &[x, y]) in pts.iter().enumerate() {
                    const K: f64 = 0.552_285;
                    let [a, b] = cur;
                    let along_x = (cmd == 'X') == (i % 2 == 0);
                    let c = if along_x { [[a + K * (x - a), b], [x, y - K * (y - b)], [x, y]] } else { [[a, b + K * (y - b)], [x - K * (x - a), y], [x, y]] };
                    d.push('C');
                    for q in c {
                        write!(d, "{} {} ", (q[0] - x0) as f32, (q[1] - y0) as f32).ok();
                    }
                    cur = [x, y];
                }
            }
            // Ellipses' arcs between angles.
            'T' | 'U' => {
                for p in args.chunks_exact(6) {
                    let mut sweep = p[5] - p[4];
                    if sweep <= 0.0 {
                        sweep += 360.0;
                    }
                    let arc = arc([p[0], p[1]], [p[2], p[3]], p[4].to_radians(), sweep.to_radians());
                    let op = if cmd == 'U' || d.is_empty() { 'M' } else { 'L' };
                    to(&mut d, op, &[arc[0]]);
                    arc[1..].chunks_exact(3).for_each(|c| to(&mut d, 'C', c));
                }
            }
            // Those of the ellipse in a box, between the directions of two points: anticlockwise
            // (A and B) or clockwise.
            'A' | 'B' | 'W' | 'V' => {
                for p in args.chunks_exact(8) {
                    let c = [(p[0] + p[2]) / 2.0, (p[1] + p[3]) / 2.0];
                    let r = [(p[2] - p[0]).abs() / 2.0, (p[3] - p[1]).abs() / 2.0];
                    if r[0] <= 0.0 || r[1] <= 0.0 {
                        continue;
                    }
                    let angle = |x: f64, y: f64| ((y - c[1]) / r[1]).atan2((x - c[0]) / r[0]);
                    let (a, b) = (angle(p[4], p[5]), angle(p[6], p[7]));
                    let turn = std::f64::consts::TAU;
                    let mut sweep = (b - a).rem_euclid(turn);
                    if sweep == 0.0 {
                        sweep = turn;
                    }
                    if matches!(cmd, 'A' | 'B') && sweep < turn {
                        sweep -= turn;
                    }
                    let arc = arc(c, r, a, sweep);
                    let op = if matches!(cmd, 'B' | 'V') || d.is_empty() { 'M' } else { 'L' };
                    to(&mut d, op, &[arc[0]]);
                    arc[1..].chunks_exact(3).for_each(|c| to(&mut d, 'C', c));
                }
            }
            'Z' => d.push_str("Z "),
            'F' => fill = false,
            'S' => stroke = false,
            'N' => {
                if !d.is_empty() {
                    paths.push((fw as f32, fh as f32, std::mem::take(&mut d).into(), fill, stroke));
                }
                (fill, stroke) = (true, true);
            }
            _ => {}
        }
    }
    if !d.is_empty() {
        paths.push((fw as f32, fh as f32, d.into(), fill, stroke));
    }
    let area: Vec<f64> = g.attr("draw:text-areas").map(|a| path_tokens(a).iter().take(4).map(|t| f.value(t)).collect()).unwrap_or_default();
    let area = match area[..] {
        [l, t, r, b] if r > l && b > t => Some([(l - x0) / fw, (t - y0) / fh, (r - x0) / fw, (b - y0) / fh].map(|v| v as f32)),
        _ => None,
    };
    (Geom::Paths(paths), area)
}

/// The commands (single capitals), numbers, `?equations` and `$modifiers` of a path.
fn path_tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for w in s.split(|c: char| c.is_whitespace() || c == ',') {
        let mut rest = w;
        while let Some(c) = rest.chars().next().filter(char::is_ascii_uppercase) {
            out.push(&rest[..c.len_utf8()]);
            rest = &rest[c.len_utf8()..];
        }
        if !rest.is_empty() {
            out.push(rest);
        }
    }
    out
}

/// An arc's start and then its cubic curves' points, from `start` on over `sweep` (radians,
/// clockwise on the page).
fn arc(c: [f64; 2], r: [f64; 2], start: f64, sweep: f64) -> Vec<[f64; 2]> {
    let n = (sweep.abs() / std::f64::consts::FRAC_PI_2 - 1e-6).ceil().max(1.0);
    let step = sweep / n;
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    let at = |a: f64, k: f64| [c[0] + r[0] * (a.cos() - k * a.sin()), c[1] + r[1] * (a.sin() + k * a.cos())];
    let mut out = vec![at(start, 0.0)];
    for i in 0..n as usize {
        let a = start + step * i as f64;
        out.extend([at(a, k), at(a + step, -k), at(a + step, 0.0)]);
    }
    out
}

struct Formulas<'a> {
    text: HashMap<&'a str, &'a str>,
    done: HashMap<&'a str, f64>,
    mods: &'a [f64],
    /// Left, top, right and bottom.
    view: [f64; 4],
    depth: u32,
}

impl<'a> Formulas<'a> {
    /// A number, `?equation` or `$modifier`.
    fn value(&mut self, t: &'a str) -> f64 {
        if let Some(n) = t.strip_prefix('$') {
            return n.parse::<usize>().ok().and_then(|i| self.mods.get(i)).copied().unwrap_or(0.0);
        }
        let Some(name) = t.strip_prefix('?') else { return t.parse().unwrap_or(0.0) };
        if let Some(v) = self.done.get(name) {
            return *v;
        }
        let Some(text) = self.text.get(name).copied().filter(|_| self.depth < 200) else { return 0.0 };
        self.depth += 1;
        let v = self.sum(&mut formula_tokens(text).into_iter().peekable());
        self.depth -= 1;
        let v = if v.is_finite() { v } else { 0.0 };
        self.done.insert(name, v);
        v
    }

    fn sum(&mut self, t: &mut Tokens<'a>) -> f64 {
        let mut v = self.product(t);
        while let Some(op) = t.next_if(|t| matches!(*t, "+" | "-")) {
            let r = self.product(t);
            v = if op == "+" { v + r } else { v - r };
        }
        v
    }

    fn product(&mut self, t: &mut Tokens<'a>) -> f64 {
        let mut v = self.term(t);
        while let Some(op) = t.next_if(|t| matches!(*t, "*" | "/")) {
            let r = self.term(t);
            v = if op == "*" { v * r } else { v / r };
        }
        v
    }

    fn term(&mut self, t: &mut Tokens<'a>) -> f64 {
        let Some(tok) = t.next() else { return 0.0 };
        self.depth += 1;
        let v = match tok {
            _ if self.depth > 400 => 0.0,
            "-" => -self.term(t),
            "+" => self.term(t),
            "(" => {
                let v = self.sum(t);
                t.next_if_eq(&")");
                v
            }
            "pi" => std::f64::consts::PI,
            "left" => self.view[0],
            "top" => self.view[1],
            "right" => self.view[2],
            "bottom" => self.view[3],
            "width" | "logwidth" => self.view[2] - self.view[0],
            "height" | "logheight" => self.view[3] - self.view[1],
            "hasstroke" | "hasfill" => 1.0,
            _ if t.next_if_eq(&"(").is_some() => {
                let mut a = [0.0; 3];
                for i in 0.. {
                    let v = self.sum(t);
                    if let Some(a) = a.get_mut(i) {
                        *a = v;
                    }
                    if t.next_if_eq(&",").is_none() {
                        break;
                    }
                }
                t.next_if_eq(&")");
                match tok {
                    "abs" => a[0].abs(),
                    "sqrt" => a[0].max(0.0).sqrt(),
                    "sin" => a[0].sin(),
                    "cos" => a[0].cos(),
                    "tan" => a[0].tan(),
                    "atan" => a[0].atan(),
                    "atan2" => a[0].atan2(a[1]),
                    "min" => a[0].min(a[1]),
                    "max" => a[0].max(a[1]),
                    "if" => if a[0] > 0.0 { a[1] } else { a[2] },
                    _ => 0.0,
                }
            }
            _ => self.value(tok),
        };
        self.depth -= 1;
        v
    }
}

type Tokens<'a> = std::iter::Peekable<std::vec::IntoIter<&'a str>>;

fn formula_tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let start = i;
        i += 1;
        match b[start] {
            c if c.is_ascii_whitespace() => continue,
            b'+' | b'-' | b'*' | b'/' | b'(' | b')' | b',' => {}
            _ => {
                while i < b.len() && !b[i].is_ascii_whitespace() && !b"+-*/(),".contains(&b[i]) {
                    // (The sign of an exponent.)
                    i += if matches!(b[i], b'e' | b'E') && b[start].is_ascii_digit() && b.get(i + 1) == Some(&b'-') { 2 } else { 1 };
                }
            }
        }
        out.push(&s[start..i]);
    }
    out
}

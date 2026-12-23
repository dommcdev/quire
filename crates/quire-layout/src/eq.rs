//! `EQ` fields, laid out as Word does (all measured in Word).

use std::sync::Arc;

use quire_model::*;

use crate::math::Piece;
use crate::ruby::{Letter, letters};
use crate::shape::{DrawStyle, ObjBox, ShapeInput, Shaper};

/// The thickness of rules and roots.
const PEN: f32 = 0.72;
/// The size of the parts tall fences and integral signs are put together from.
const PART: f32 = 12.0;

/// Something laid out: its width, height above and below the baseline, and pieces.
#[derive(Default)]
struct Part {
    w: f32,
    asc: f32,
    desc: f32,
    pieces: Vec<(f32, f32, Piece)>,
}

impl Part {
    fn height(&self) -> f32 {
        self.asc + self.desc
    }

    /// Puts `part` at `(x, y)`, without taking its width.
    fn put(&mut self, x: f32, y: f32, part: Part) {
        if !part.pieces.is_empty() || part.w > 0.0 {
            (self.asc, self.desc) = (self.asc.max(part.asc - y), self.desc.max(part.desc + y));
        }
        self.pieces.extend(part.pieces.into_iter().map(|(px, py, p)| (px + x, py + y, p)));
    }

    /// Puts `part` at the end, on the baseline.
    fn append(&mut self, part: Part) {
        let (x, w) = (self.w, part.w);
        self.put(x, 0.0, part);
        self.w += w;
    }

    fn rule(&mut self, x: f32, y: f32, w: f32) {
        self.pieces.push((x, y - PEN / 2.0, Piece::Rule(w, PEN)));
    }

    fn line(&mut self, x: f32, y: f32, points: Vec<[f32; 2]>) {
        self.pieces.push((x, y, Piece::Line(points, PEN)));
    }
}

struct Setter<'a, 'b> {
    shaper: &'a mut Shaper,
    input: &'a ShapeInput<'b>,
    letters: Vec<(usize, Letter)>,
    /// Spread letters have half the gap at the ends too (`\* jc2`).
    room_at_ends: bool,
    rev: Option<Arc<Revision>>,
}

pub(crate) fn layout(shaper: &mut Shaper, input: &ShapeInput, eq: &EqField, rev: Option<Arc<Revision>>) -> ObjBox {
    let letters = letters(shaper, input, &eq.code, &rev);
    let room_at_ends = eq.switches().any(|s| s.eq_ignore_ascii_case("jc2"));
    let mut set = Setter { shaper, input, letters, room_at_ends, rev };
    let part = match eq.nodes() {
        Some(nodes) => set.row(&nodes, 0.0),
        None => {
            let bold = CharProps { bold: Some(true), ..Default::default() };
            set.string("Error!", &bold)
        }
    };
    ObjBox::Math { w: part.w, asc: part.asc, desc: part.desc, parts: Arc::new(part.pieces), display: None }
}

impl Setter<'_, '_> {
    fn string(&mut self, text: &str, props: &CharProps) -> Part {
        let mut out = Part::default();
        for (_, l) in letters(self.shaper, self.input, &Paragraph::new(text, Arc::new(props.clone())), &self.rev) {
            out.append(letter(&l));
        }
        out
    }

    /// A sign as wide as the Symbol font's, which Word sets it in, from a font that surely has it.
    fn sign(&mut self, c: char, w: f32, size: f32) -> Part {
        let sign = CharProps { fonts: Fonts::all("Times New Roman"), size: Some((size * 2.0).round().max(2.0) as u16), ..Default::default() };
        Part { w: w * size, ..self.string(c.encode_utf8(&mut [0; 4]), &sign) }
    }

    /// The height fractions and stacks are centred on: half the ascent of the switch's font.
    fn axis(&self, at: usize) -> f32 {
        self.style(at).map_or(0.0, |s| s.size * 0.4525)
    }

    fn style(&self, at: usize) -> Option<&DrawStyle> {
        self.letters.iter().find(|(start, _)| *start >= at).map(|(_, l)| &l.style)
    }

    /// How many letters there are to spread, in text and what's raised or lowered.
    fn count(&self, nodes: &[EqNode]) -> usize {
        let of = |n: &EqNode| match n {
            EqNode::Text(r) => self.letters.iter().filter(|(at, _)| r.contains(at)).count(),
            EqNode::Switch { kind: 's', args, .. } if args.len() == 1 => self.count(&args[0]),
            EqNode::Switch { .. } => 1,
        };
        nodes.iter().map(of).sum()
    }

    /// One after the other, with a gap after every letter.
    fn row(&mut self, nodes: &[EqNode], gap: f32) -> Part {
        let mut out = Part::default();
        for n in nodes {
            match n {
                EqNode::Text(r) => {
                    for (_, l) in self.letters.iter().filter(|(at, _)| r.contains(at)) {
                        out.append(letter(l));
                        out.w += gap;
                    }
                }
                EqNode::Switch { kind, at, options, args } => {
                    let part = self.switch(*kind, *at, options, args, gap);
                    out.append(part);
                }
            }
        }
        out
    }

    fn switch(&mut self, kind: char, at: usize, options: &[EqOption], args: &[Vec<EqNode>], gap: f32) -> Part {
        let has = |name: &str| options.iter().any(|o| o.name == name);
        let value = |name: &str| options.iter().find(|o| o.name == name).map(|o| o.value.unwrap_or(2) as f32);
        let char_of = |name: &str| options.iter().find(|o| o.name == name).and_then(|o| o.ch);
        // Where what's narrower goes, as a share of the room.
        let side = |auto: f32| if has("al") { 0.0 } else if has("ar") { 1.0 } else if has("ac") { 0.5 } else { auto };
        let axis = self.axis(at);
        // (Only what's raised or lowered has its letters spread.)
        let inner = if kind == 's' && args.len() == 1 { gap } else { 0.0 };
        let mut parts: Vec<Part> = args.iter().map(|a| self.row(a, inner)).collect();
        let widest = parts.iter().map(|p| p.w).fold(0.0, f32::max);
        let mut out = Part::default();
        match kind {
            'o' => {
                let side = side(if has("ad") { 0.0 } else { 0.5 });
                for (i, mut part) in parts.into_iter().enumerate() {
                    let n = self.count(&args[i]);
                    let mut x = (widest - part.w) * side;
                    if has("ad") && n > 1 && part.w < widest {
                        let gap = (widest - part.w) / if self.room_at_ends { n } else { n - 1 } as f32;
                        part = self.row(&args[i], gap);
                        x = if self.room_at_ends { gap / 2.0 } else { 0.0 };
                    }
                    out.put(x, 0.0, part);
                }
                out.w = widest;
            }
            's' if parts.len() == 1 => {
                let part = parts.remove(0);
                let raise = value("up").or(value("do").map(|v| -v)).unwrap_or(3.0);
                if part.w > 0.0 {
                    out.w = part.w;
                    out.put(0.0, -raise, part);
                    out.asc += value("ai").unwrap_or(0.0);
                    out.desc += value("di").unwrap_or(0.0);
                }
            }
            's' => out = stack(parts, 1, [0.0; 2], 0.0, axis),
            'a' => {
                let space = |name: &str| options.iter().find(|o| o.name == name).and_then(|o| o.value).unwrap_or(0) as f32;
                let columns = options.iter().find(|o| o.name == "co").and_then(|o| o.value).unwrap_or(1).max(1) as usize;
                out = stack(parts, columns, [space("hs"), space("vs")], side(0.5), axis);
            }
            'd' => {
                let by = value("fo").unwrap_or(0.0) - value("ba").unwrap_or(0.0);
                if has("li") && by > 0.0 {
                    out.rule(0.0, 0.0, by);
                }
                out.w = by;
                parts.into_iter().for_each(|p| out.append(p));
            }
            'f' => {
                let (under, over) = (parts.pop().unwrap_or_default(), parts.pop().unwrap_or_default());
                out.w = widest;
                out.rule(0.0, -axis, widest);
                let (x, y) = ((widest - over.w) / 2.0, -axis - over.desc);
                out.put(x, y, over);
                let (x, y) = ((widest - under.w) / 2.0, -axis + under.asc);
                out.put(x, y, under);
                out.desc += 1.0;
            }
            'x' => {
                let part = parts.remove(0);
                let (top, bottom, right) = (-part.asc, part.desc + 0.3, part.w + 6.1);
                let all = !["to", "bo", "le", "ri"].iter().any(|s| has(s));
                out.w = part.w + 8.0;
                out.put(4.1, 0.0, part);
                for (name, from, to) in [("to", [1.1, top], [right, top]), ("bo", [1.1, bottom], [right, bottom]), ("le", [1.1, top], [1.1, bottom]), ("ri", [right, top], [right, bottom])] {
                    if all || has(name) {
                        out.line(0.0, 0.0, vec![from, to]);
                    }
                }
                (out.asc, out.desc) = (out.asc + 4.0, out.desc + 4.0);
            }
            'r' => {
                let part = parts.pop().unwrap_or_default();
                let index = parts.pop().filter(|i| i.w > 0.0);
                let (h, bottom) = (part.height(), part.desc);
                // The index ends over the root's hook, and pushes it to the right if it's wide.
                let hook = h * 0.27 + 1.2;
                let x = index.as_ref().map_or(0.0, |i| (i.w + 1.1 - hook).max(0.0));
                if let Some(i) = index {
                    out.put(x + hook - i.w, bottom - h * 0.75, i);
                    out.asc += 4.0;
                }
                let content = x + h * 0.547 + 1.0;
                out.w = content + part.w;
                let end = out.w - 1.0;
                out.line(0.0, bottom, vec![[x, -h * 0.5], [x + h * 0.11, -h * 0.557], [x + h * 0.38, 0.0], [x + h * 0.547, -h], [end.max(x + h * 0.547), -h]]);
                out.put(content, 0.0, part);
                (out.asc, out.desc) = (out.asc + 1.0, out.desc + 1.0);
            }
            'b' => {
                let part = parts.remove(0);
                let (left, right) = match (char_of("bc"), char_of("lc"), char_of("rc")) {
                    (Some(c), ..) => (Some(c), Some(closing(c))),
                    (None, None, None) => (Some('('), Some(')')),
                    (None, l, r) => (l, r),
                };
                let (h, middle) = (part.height(), (part.desc - part.asc) / 2.0);
                let mut fence = |c: Option<char>| c.map(|c| self.fence(c, h, middle, at)).unwrap_or_default();
                let (left, right) = (fence(left), fence(right));
                for p in [left, part, right] {
                    out.append(p);
                }
            }
            'i' => {
                let (of, upper) = (parts.pop().unwrap_or_default(), parts.pop().unwrap_or_default());
                let lower = parts.pop().unwrap_or_default();
                let (h, middle) = (of.height(), (of.desc - of.asc) / 2.0);
                let sum = [("su", '∑', 0.713), ("pr", '∏', 0.823)].into_iter().find(|(name, ..)| has(name));
                let beside = has("in");
                // From the middle of what follows, where the sign's own box ends for the limits.
                let (mut above, mut below) = (h / 2.0 - 0.8, h / 2.0 + 0.9);
                let mut sign = match (sum, char_of("fc"), char_of("vc")) {
                    (Some((_, c, w)), ..) => {
                        (above, below) = (h * 0.425, h * 0.6);
                        let mut out = Part::default();
                        let sign = self.sign(c, w, h.round());
                        out.w = sign.w;
                        out.put(0.0, middle + h * 0.385, sign);
                        out
                    }
                    (_, Some(c), _) => {
                        let size = self.style(at).map_or(h, |s| s.size);
                        self.one(c, size, middle + size * 0.46, at)
                    }
                    (_, _, Some(c)) => self.fence(c, h, middle, at),
                    // (Limits beside it have it reach further.)
                    _ => tall('\u{222B}', PART, if beside { h + 14.0 } else { h }, middle + 0.8),
                };
                (sign.asc, sign.desc) = (above - middle, below + middle);
                let (top, bottom) = (sign.asc, sign.desc);
                if beside {
                    // At the right of the sign, not over and under it.
                    let (x, w) = (sign.w, lower.w.max(upper.w));
                    out.append(sign);
                    out.put(x, middle + h / 2.0 + lower.asc * 0.42, lower);
                    out.put(x, middle - h / 2.0 + upper.asc * 0.68, upper);
                    out.w += w;
                } else {
                    let x = ((lower.w.max(upper.w) - sign.w) / 2.0).max(0.0);
                    let mid = x + sign.w / 2.0;
                    out.w = x + sign.w;
                    out.put(x, 0.0, sign);
                    let (lx, ux) = ((mid - lower.w / 2.0).max(0.0), (mid - upper.w / 2.0).max(0.0));
                    let y = bottom + lower.asc;
                    out.put(lx, y, lower);
                    let y = -top - upper.desc;
                    out.put(ux, y, upper);
                }
                out.append(of);
                (out.asc, out.desc) = (out.asc + 1.0, out.desc + 3.0);
            }
            // The list is its elements with their separators.
            _ => parts.into_iter().for_each(|p| out.append(p)),
        }
        out
    }

    /// A fence beside something `h` high around `middle`: from its parts when it's too tall for one
    /// character.
    fn fence(&mut self, c: char, h: f32, middle: f32, at: usize) -> Part {
        let small = h <= PART * 1.5;
        match c {
            '(' | ')' | '[' | ']' | '|' if !small => tall(c, if h > 60.0 { PART * 1.5 } else { PART }, h, middle),
            '{' | '}' if !small => tall(c, if h > 40.0 { PART * 1.5 } else { PART * 0.75 }, h, middle),
            _ => self.one(c, h, middle + h * 0.35, at),
        }
    }

    /// One character of the switch's font, which doesn't size the line.
    fn one(&mut self, c: char, size: f32, y: f32, at: usize) -> Part {
        let (family, bold, italic) = self.style(at).map_or(("Times New Roman", false, false), |s| (s.family, s.bold, s.italic));
        let props = CharProps { fonts: Fonts::all(family), size: Some((size * 2.0).round().max(2.0) as u16), bold: Some(bold), italic: Some(italic), ..Default::default() };
        let sign = self.string(&c.to_string(), &props);
        let mut out = Part { w: sign.w, ..Default::default() };
        out.put(0.0, y, sign);
        (out.asc, out.desc) = (0.0, 0.0);
        out
    }
}

/// A tall sign as the Symbol font's parts of `size` make it, but in strokes: not every font that
/// stands in for it has them.
fn tall(sign: char, size: f32, h: f32, middle: f32) -> Part {
    let [top, bottom] = [middle - h / 2.0 + size * 0.16, middle + h / 2.0 - size * 0.12];
    let centre = (top + bottom) / 2.0;
    let end = (size * 0.9).min((bottom - top) / 2.0);
    // A quarter of an ellipse from one point to another, setting off upright.
    let bend = |[x0, y0]: [f32; 2], [x1, y1]: [f32; 2]| {
        (0..=8).map(move |i| {
            let (sin, cos) = (i as f32 * std::f32::consts::PI / 16.0).sin_cos();
            [x1 + (x0 - x1) * cos, y0 + (y1 - y0) * sin]
        })
    };
    let (w, stem, tip) = match sign {
        '|' => (0.5, 0.22, 0.22),
        '{' | '}' => (0.494, 0.23, 0.46),
        '\u{222B}' => (0.686, 0.35, 0.69),
        '(' | ')' => (0.384, 0.05, 0.42),
        _ => (0.384, 0.05, 0.34),
    };
    let (stem, tip) = (stem * size, tip * size);
    let mut points: Vec<[f32; 2]> = Vec::new();
    match sign {
        '(' | ')' => {
            points.extend(bend([stem, top + end], [tip, top]));
            points.reverse();
            points.extend(bend([stem, bottom - end], [tip, bottom]));
        }
        '[' | ']' => points.extend([[tip, top], [stem, top], [stem, bottom], [tip, bottom]]),
        '{' | '}' => {
            let (r, point) = ((size * 0.25).min(end / 2.0), size * 0.02);
            points.extend(bend([stem, top + r], [tip, top]));
            points.reverse();
            points.extend(bend([stem, centre - r], [point, centre]));
            let back: Vec<_> = bend([stem, centre + r], [point, centre]).collect();
            points.extend(back.into_iter().rev());
            points.extend(bend([stem, bottom - r], [tip, bottom]));
        }
        '\u{222B}' => {
            points.extend(bend([stem, top + end], [tip, top]));
            points.reverse();
            points.extend(bend([stem, bottom - end], [size * 0.03, bottom]));
        }
        _ => points.extend([[stem, top], [stem, bottom]]),
    }
    if matches!(sign, ')' | ']' | '}') {
        points.iter_mut().for_each(|p| p[0] = w * size - p[0]);
    }
    Part { w: w * size, pieces: vec![(0.0, 0.0, Piece::Line(points, size * 0.045))], ..Default::default() }
}

fn letter(l: &Letter) -> Part {
    let pieces = if l.text.trim().is_empty() || l.style.hidden { Vec::new() } else { vec![(0.0, 0.0, Piece::Text(l.text.clone(), l.style.clone()))] };
    Part { w: l.w, asc: l.asc, desc: l.desc, pieces }
}

fn closing(c: char) -> char {
    match c {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        c => c,
    }
}

/// Elements in rows of so many columns, with room between, the whole centred on `axis`.
fn stack(parts: Vec<Part>, columns: usize, [across, down]: [f32; 2], side: f32, axis: f32) -> Part {
    // A field can declare far more columns than cells. Empty columns only add spacing.
    let mut widths = vec![0.0f32; columns.min(parts.len())];
    let mut rows: Vec<Vec<Part>> = Vec::new();
    for (i, part) in parts.into_iter().enumerate() {
        widths[i % columns] = widths[i % columns].max(part.w);
        if i % columns == 0 {
            rows.push(Vec::new());
        }
        rows.last_mut().unwrap().push(part);
    }
    let size = |r: &[Part]| r.iter().fold((0.0f32, 0.0f32), |(a, d), p| (a.max(p.asc), d.max(p.desc)));
    let total: f32 = rows.iter().map(|r| size(r)).map(|(a, d)| a + d + down).sum();
    let mut y = -axis - total / 2.0;
    let mut out = Part::default();
    for row in rows {
        let (asc, desc) = size(&row);
        let mut x = 0.0;
        for (part, w) in row.into_iter().zip(&widths) {
            let own = x + (w + across - part.w) * side;
            out.put(own, y + down / 2.0 + asc, part);
            x += w + across;
        }
        y += asc + desc + down;
    }
    out.w =
        widths.iter().map(|w| w + across).sum::<f32>() + (columns - widths.len()) as f32 * across;
    out
}

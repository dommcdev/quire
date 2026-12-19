//! Equations (OMML, `m:oMath`): laid out into positioned text, rules and strokes, TeX-style
//! enough for what documents contain — fractions, scripts, radicals, n-ary operators,
//! delimiters, functions, accents, bars, limits, matrices and equation arrays.

use std::sync::Arc;

use quick_xml::events::Event;
use quire_model::Rgb;

use crate::shape::{DrawStyle, Shaper};

/// A piece of a laid-out equation, at an offset from the equation's origin on its baseline
/// (y grows downwards).
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Text(Arc<str>, DrawStyle),
    /// A filled rectangle `w`×`h` (fraction bars, overlines).
    Rule(f32, f32),
    /// A stroked polyline (radical signs), points relative to the piece's offset, and width.
    Line(Vec<[f32; 2]>, f32),
}

/// An equation (or part of one): width, height above and below the baseline, and pieces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MathBox {
    pub w: f32,
    pub asc: f32,
    pub desc: f32,
    pub parts: Vec<(f32, f32, Piece)>,
    pub display_align: Option<quire_model::Align>,
}

impl MathBox {
    fn add(&mut self, other: MathBox, dx: f32, dy: f32) {
        self.parts.extend(other.parts.into_iter().map(|(x, y, p)| (x + dx, y + dy, p)));
    }

    /// Appends `b` to the right, on the same baseline.
    fn push_right(&mut self, b: MathBox, gap: f32) {
        let x = self.w + gap;
        self.asc = self.asc.max(b.asc);
        self.desc = self.desc.max(b.desc);
        self.w = x + b.w;
        self.add(b, x, 0.0);
    }
}

/// A parsed XML element.
#[derive(Default, Debug)]
struct Node {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<Node>,
    text: String,
}

impl Node {
    fn child(&self, n: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == n)
    }

    fn val(&self, child: &str) -> Option<&str> {
        self.child(child)?.attrs.iter().find(|(k, _)| k == "m:val").map(|(_, v)| v.as_str())
    }

    /// The `w:val` of a WordprocessingML property child (`w:sz`, `w:color`).
    fn wval(&self, child: &str) -> Option<&str> {
        self.child(child)?.attrs.iter().find(|(k, _)| k == "w:val").map(|(_, v)| v.as_str())
    }

    fn all_text(&self) -> String {
        let mut s = self.text.clone();
        for c in &self.children {
            s.push_str(&c.all_text());
        }
        s
    }

    fn contains(&self, name: &str) -> bool {
        self.name == name || self.children.iter().any(|child| child.contains(name))
    }
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let Some(end) = tail.find(';') else {
            out.push_str(tail);
            return out;
        };
        let ent = &tail[1..end];
        let ch = match ent {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            e if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32),
            e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => out.push(c),
            None => out.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

fn parse(xml: &str) -> Option<Node> {
    let mut r = quick_xml::Reader::from_str(xml);
    let mut stack: Vec<Node> = vec![Node::default()];
    loop {
        match r.read_event().ok()? {
            Event::Start(e) => {
                let mut n = Node { name: String::from_utf8_lossy(e.name().as_ref()).into_owned(), ..Default::default() };
                for a in e.attributes().with_checks(false).flatten() {
                    n.attrs.push((String::from_utf8_lossy(a.key.as_ref()).into_owned(), unescape(&String::from_utf8_lossy(&a.value))));
                }
                stack.push(n);
            }
            Event::Empty(e) => {
                let mut n = Node { name: String::from_utf8_lossy(e.name().as_ref()).into_owned(), ..Default::default() };
                for a in e.attributes().with_checks(false).flatten() {
                    n.attrs.push((String::from_utf8_lossy(a.key.as_ref()).into_owned(), unescape(&String::from_utf8_lossy(&a.value))));
                }
                stack.last_mut()?.children.push(n);
            }
            Event::Text(t) => {
                if let Some(top) = stack.last_mut()
                    && top.name == "m:t"
                {
                    top.text.push_str(&unescape(&String::from_utf8_lossy(&t)));
                }
            }
            Event::GeneralRef(e) => {
                if let Some(top) = stack.last_mut()
                    && top.name == "m:t"
                {
                    top.text.push_str(&unescape(&format!("&{};", String::from_utf8_lossy(&e))));
                }
            }
            Event::End(_) => {
                let n = stack.pop()?;
                stack.last_mut()?.children.push(n);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    stack.pop()?.children.into_iter().next()
}

/// Letters in mathematical styles, as Word shows equation variables.
fn math_alphabet(s: &str, style: &str, script: Option<&str>) -> String {
    s.chars()
        .map(|c| {
            if script == Some("double-struck") {
                return match c {
                    'C' => 'ℂ',
                    'H' => 'ℍ',
                    'N' => 'ℕ',
                    'P' => 'ℙ',
                    'Q' => 'ℚ',
                    'R' => 'ℝ',
                    'Z' => 'ℤ',
                    'A'..='Z' => char::from_u32(0x1D538 + (c as u32 - 'A' as u32)).unwrap_or(c),
                    'a'..='z' => char::from_u32(0x1D552 + (c as u32 - 'a' as u32)).unwrap_or(c),
                    c => c,
                };
            }
            let bold_italic = style == "bi";
            match c {
                'h' if !bold_italic => 'ℎ',
                'a'..='z' => {
                    let start = if bold_italic { 0x1D482 } else { 0x1D44E };
                    char::from_u32(start + (c as u32 - 'a' as u32)).unwrap_or(c)
                }
                'A'..='Z' => {
                    let start = if bold_italic { 0x1D468 } else { 0x1D434 };
                    char::from_u32(start + (c as u32 - 'A' as u32)).unwrap_or(c)
                }
                'α'..='ω' => {
                    let letters = "αβγδεζηθικλμνξοπρστυφχψω";
                    let start = if bold_italic { 0x1D736 } else { 0x1D6FC };
                    letters.chars().position(|letter| letter == c).and_then(|i| char::from_u32(start + i as u32)).unwrap_or(c)
                }
                '-' => '−',
                c => c,
            }
        })
        .collect()
}

fn is_binary_op(c: char) -> bool {
    "+−-=<>≤≥≠×÷±∓→←⇒⇔∈∉≈≡∝∼≅⊂⊃⊆⊇∪∩∧∨·⋅∙".contains(c)
}

pub(crate) struct MathCx<'a> {
    pub shaper: &'a mut Shaper,
    /// The upright math font and the size of the paragraph's text.
    pub family: &'static str,
    pub base: DrawStyle,
    /// An equation in a line of text (not `m:oMathPara`): its fractions are set smaller.
    pub inline: bool,
}

impl MathCx<'_> {
    fn style(&mut self, size: f32, italic: bool, bold: bool) -> DrawStyle {
        let mut st = self.base.clone();
        st.family = self.family;
        st.metrics = None;
        st.size = size;
        st.line_size = size;
        st.italic = italic;
        st.bold = bold;
        st.shift = 0.0;
        st.raise = 0.0;
        st.underline = quire_model::Underline::None;
        st.strike = false;
        let m = self.shaper.style_metrics_pub(&st);
        st.css_ascent = m.0;
        st.css_descent = m.1;
        st
    }

    fn text(&mut self, s: &str, size: f32, italic: bool, bold: bool) -> MathBox {
        let st = self.style(size, italic, bold);
        let mut b = MathBox { asc: st.css_ascent, desc: st.css_descent, ..Default::default() };
        // Each glyph sits at Word's advance for it (Cambria Math's, not the stand-in's), so an
        // equation keeps Word's widths and spacing.
        let mut buf = [0u8; 4];
        for c in s.chars() {
            let t: &str = c.encode_utf8(&mut buf);
            let w = match crate::math_metrics::advance(c) {
                Some(em) => em * size,
                None => self.shaper.measure(t, &st),
            };
            b.parts.push((b.w, 0.0, Piece::Text(t.into(), st.clone())));
            b.w += w;
        }
        b
    }

    /// A run of math text. Its `w:rPr` sets its size and colour: the size is the run's at the
    /// equation's own level, so a script or fraction part of it scales the same way (Word's
    /// superscript of an 11 pt run is 8 pt).
    fn run(&mut self, r: &Node, size: f32, first: bool) -> MathBox {
        let wrpr = r.child("w:rPr");
        let level = size / self.base.size;
        let size = wrpr.and_then(|p| p.wval("w:sz")).and_then(|v| v.parse::<f32>().ok()).map_or(size, |hp| hp / 2.0 * level);
        let saved_color = wrpr.and_then(|p| p.wval("w:color")).and_then(Rgb::from_hex).map(|c| std::mem::replace(&mut self.base.color, c));
        let out = self.run_text(r, size, first);
        if let Some(c) = saved_color {
            self.base.color = c;
        }
        out
    }

    /// A run of math text: variables in italic, operators spaced.
    fn run_text(&mut self, r: &Node, size: f32, first: bool) -> MathBox {
        let text: String = r.children.iter().filter(|c| c.name == "m:t").map(|c| c.text.as_str()).collect();
        let rpr = r.child("m:rPr");
        let sty = rpr.and_then(|p| p.val("m:sty")).unwrap_or(if rpr.and_then(|p| p.child("m:nor")).is_some() { "p" } else { "i" });
        let plain = sty == "p" || sty == "b";
        let bold = sty == "b" || sty == "bi";
        let script = rpr.and_then(|p| p.val("m:scr"));
        let mut out = MathBox::default();
        let mut buf = String::new();
        let flush = |cx: &mut MathCx, buf: &mut String, out: &mut MathBox| {
            if !buf.is_empty() {
                let t = if plain && script != Some("double-struck") { buf.replace('-', "−") } else { math_alphabet(buf, sty, script) };
                let b = cx.text(&t, size, false, bold);
                out.push_right(b, 0.0);
                buf.clear();
            }
        };
        for (i, c) in text.chars().enumerate() {
            if is_binary_op(c) {
                flush(self, &mut buf, &mut out);
                // A sign at the start of an expression is unary: no space around it.
                let unary = first && i == 0 && matches!(c, '-' | '−' | '+' | '±' | '∓');
                let space = if unary || (first && i == 0) { 0.0 } else { size * 0.22 };
                let op = self.text(&if c == '-' { '−' } else { c }.to_string(), size, false, bold);
                out.push_right(op, space);
                if !unary {
                    out.w += size * 0.22;
                }
            } else {
                buf.push(c);
            }
        }
        flush(self, &mut buf, &mut out);
        out
    }

    /// Children laid side by side (an `m:e`, `m:num`, `m:oMath`, …).
    fn row(&mut self, n: &Node, size: f32) -> MathBox {
        let mut out = MathBox { asc: size * 0.7, desc: size * 0.2, ..Default::default() };
        let mut first = true;
        for c in &n.children {
            if c.name.ends_with("Pr") || c.name == "m:ctrlPr" || c.name == "w:rPr" || c.name == "w:bookmarkStart" || c.name == "w:bookmarkEnd" {
                continue;
            }
            let b = self.node(c, size, first);
            first = false;
            out.push_right(b, 0.0);
        }
        out
    }

    fn sub(&mut self, n: &Node, name: &str, size: f32) -> MathBox {
        n.child(name).map(|c| self.row(c, size)).unwrap_or_default()
    }

    fn node(&mut self, n: &Node, size: f32, first: bool) -> MathBox {
        let axis = size * 0.25;
        let script = (size * 0.7).max(5.0);
        match n.name.as_str() {
            "m:r" => self.run(n, size, first),
            "m:f" => {
                let kind = n.child("m:fPr").and_then(|p| p.val("m:type")).unwrap_or("bar");
                // In a line of text a fraction's parts take the script size (Cambria Math's 73%,
                // measured in Word); displayed, about the text's.
                let fs = if self.inline { (size * 0.73).max(5.0) } else { size * 0.9 };
                let num = self.sub(n, "m:num", fs);
                let den = self.sub(n, "m:den", fs);
                if kind == "lin" {
                    let mut b = num;
                    let slash = self.text("/", size, false, false);
                    b.push_right(slash, size * 0.05);
                    b.push_right(den, size * 0.05);
                    return b;
                }
                let bar = (size * 0.06).max(0.5);
                let gap = size * 0.12;
                let pad = size * 0.1;
                let w = num.w.max(den.w) + pad * 2.0;
                let mut b = MathBox { w, ..Default::default() };
                let num_y = -(axis + bar / 2.0 + gap + num.desc);
                let den_y = -axis + bar / 2.0 + gap + den.asc;
                b.asc = -num_y + num.asc;
                b.desc = den_y + den.desc;
                let (nw, dw) = (num.w, den.w);
                b.add(num, (w - nw) / 2.0, num_y);
                b.add(den, (w - dw) / 2.0, den_y);
                if kind != "noBar" {
                    b.parts.push((pad / 2.0, -axis - bar / 2.0, Piece::Rule(w - pad, bar)));
                }
                b
            }
            "m:sSup" | "m:sSub" | "m:sSubSup" => {
                let mut b = self.sub(n, "m:e", size);
                let sup = (n.name != "m:sSub").then(|| self.sub(n, "m:sup", script));
                let sub = (n.name != "m:sSup").then(|| self.sub(n, "m:sub", script));
                let x = b.w + size * 0.04;
                let mut w = 0.0f32;
                if let Some(s) = sup {
                    let up = (size * 0.42).max(b.asc - s.asc * 0.6);
                    b.asc = b.asc.max(up + s.asc);
                    w = w.max(s.w);
                    b.add(s, x, -up);
                }
                if let Some(s) = sub {
                    let down = (size * 0.2).max(s.asc - size * 0.45);
                    b.desc = b.desc.max(down + s.desc);
                    w = w.max(s.w);
                    b.add(s, x, down);
                }
                b.w = x + w;
                b
            }
            "m:sPre" => {
                let sup = self.sub(n, "m:sup", script);
                let sub = self.sub(n, "m:sub", script);
                let e = self.sub(n, "m:e", size);
                let w = sup.w.max(sub.w);
                let mut b = MathBox { w: w + size * 0.04, asc: e.asc.max(size * 0.42 + sup.asc), desc: e.desc.max(size * 0.2 + sub.desc), ..Default::default() };
                b.add(sup, w - 0.0, -size * 0.42);
                b.add(sub, 0.0, size * 0.2);
                b.push_right(e, 0.0);
                b
            }
            "m:rad" => {
                let hide = n.child("m:radPr").and_then(|p| p.val("m:degHide")).is_some_and(|v| v == "1" || v == "on" || v == "true");
                let deg = if hide { MathBox::default() } else { self.sub(n, "m:deg", size * 0.5) };
                let e = self.sub(n, "m:e", size);
                let gap = size * 0.12;
                let lw = (size * 0.06).max(0.6);
                let top = -(e.asc + gap);
                let bottom = e.desc;
                let sign_w = size * 0.5;
                let lead = deg.w.max(sign_w * 0.4) - sign_w * 0.4;
                let mut b = MathBox { w: lead + sign_w + e.w + size * 0.1, asc: -top + lw, desc: bottom, ..Default::default() };
                let mid = (top + bottom) / 2.0 + size * 0.1;
                b.parts.push((
                    lead,
                    0.0,
                    Piece::Line(vec![[0.0, mid], [sign_w * 0.22, mid - size * 0.08], [sign_w * 0.55, bottom], [sign_w, top], [sign_w + e.w + size * 0.08, top]], lw),
                ));
                if deg.w > 0.0 {
                    let dy = mid - size * 0.12 - deg.desc;
                    b.asc = b.asc.max(-dy + deg.asc);
                    b.add(deg, 0.0, dy);
                }
                b.add(e, lead + sign_w + size * 0.04, 0.0);
                b
            }
            "m:nary" => {
                let pr = n.child("m:naryPr");
                let chr = pr.and_then(|p| p.val("m:chr")).unwrap_or("∫").to_owned();
                let integral = matches!(chr.as_str(), "∫" | "∬" | "∭" | "∮" | "∯" | "∰");
                // In a line of text Word sets limits beside the operator whatever `m:limLoc` says.
                let lim_loc = if self.inline { "subSup" } else { pr.and_then(|p| p.val("m:limLoc")).unwrap_or(if integral { "subSup" } else { "undOvr" }) };
                let hide_sub = pr.and_then(|p| p.val("m:subHide")).is_some_and(|v| v == "1" || v == "on");
                let hide_sup = pr.and_then(|p| p.val("m:supHide")).is_some_and(|v| v == "1" || v == "on");
                // The operator's size, from its ink (measured in Word, 11 pt text): a sum is 10.9 pt
                // tall in a line of text and 18 pt displayed, a single integral 14.9 pt and 18 pt;
                // a triple integral sits at the text's size inline.
                let factor = match (self.inline, integral, chr.as_str()) {
                    (true, _, "∫") => 1.25,
                    (true, _, _) => 1.0,
                    (false, true, _) => 1.5,
                    (false, false, _) => 1.65,
                };
                let op = self.text(&chr, size * factor, false, false);
                // Big operators sit on the baseline, raised a little so they straddle the axis.
                let oy = size * 0.12;
                let sub = if hide_sub { MathBox::default() } else { self.sub(n, "m:sub", script) };
                let sup = if hide_sup { MathBox::default() } else { self.sub(n, "m:sup", script) };
                let e = self.sub(n, "m:e", size);
                let (op_asc, op_desc) = (op.asc - oy, op.desc + oy);
                let mut b = MathBox::default();
                if lim_loc == "undOvr" {
                    let w = op.w.max(sub.w).max(sup.w);
                    let (ow, sw, uw) = (op.w, sub.w, sup.w);
                    b.w = w;
                    b.asc = op_asc + if sup.w > 0.0 { sup.asc + sup.desc + size * 0.05 } else { 0.0 };
                    b.desc = op_desc + if sub.w > 0.0 { sub.asc + sub.desc + size * 0.05 } else { 0.0 };
                    let (sup_y, sub_y) = (-op_asc - size * 0.05 - sup.desc, op_desc + size * 0.05 + sub.asc);
                    b.add(op, (w - ow) / 2.0, oy);
                    b.add(sup, (w - uw) / 2.0, sup_y);
                    b.add(sub, (w - sw) / 2.0, sub_y);
                } else {
                    let x = op.w + size * 0.02;
                    let w = sub.w.max(sup.w);
                    b.w = x + w;
                    b.asc = op_asc.max(op_asc * 0.6 + sup.asc);
                    b.desc = op_desc.max(op_desc * 0.6 + sub.desc);
                    let (up, down) = (op_asc * 0.6, op_desc * 0.6);
                    b.add(op, 0.0, oy);
                    b.add(sup, x, -up);
                    let sub_y = down + sub.asc * 0.3;
                    b.add(sub, x - if integral { size * 0.15 } else { 0.0 }, sub_y);
                }
                b.push_right(e, size * 0.12);
                b
            }
            "m:d" => {
                let pr = n.child("m:dPr");
                let beg = pr.and_then(|p| p.val("m:begChr")).unwrap_or("(").to_owned();
                let end = pr.and_then(|p| p.val("m:endChr")).unwrap_or(")").to_owned();
                let sep = pr.and_then(|p| p.val("m:sepChr")).unwrap_or("|").to_owned();
                let mut inner = MathBox { asc: size * 0.7, desc: size * 0.2, ..Default::default() };
                for (i, e) in n.children.iter().filter(|c| c.name == "m:e").enumerate() {
                    if i > 0 {
                        let s = self.text(&sep, size, false, false);
                        inner.push_right(s, size * 0.05);
                        inner.w += size * 0.05;
                    }
                    let b = self.row(e, size);
                    inner.push_right(b, 0.0);
                }
                // Delimiters grow with what they enclose, centred on the content.
                let (in_asc, in_desc) = (inner.asc, inner.desc);
                let h = in_asc + in_desc;
                let centre = (in_asc - in_desc) / 2.0;
                let mut b = MathBox::default();
                let delim = |cx: &mut MathCx, c: &str, b: &mut MathBox| {
                    if c.is_empty() {
                        return;
                    }
                    // For tall enclosures, draw crisp vector stretchy fences so brackets/parens stay proportional.
                    if h > size * 1.35
                        && let Some(d) = stretchy_fence(c, in_asc, in_desc, size)
                    {
                        let x = b.w;
                        b.w += d.w;
                        b.asc = b.asc.max(d.asc);
                        b.desc = b.desc.max(d.desc);
                        b.add(d, x, 0.0);
                        return;
                    }
                    let fsize = if h > size * 1.25 { h * 0.92 } else { size };
                    let d = cx.text(c, fsize, false, false);
                    let dc = (d.asc - d.desc) / 2.0;
                    let dy = dc - centre;
                    let (asc, desc) = (d.asc - dy, d.desc + dy);
                    let x = b.w;
                    b.w += d.w;
                    b.asc = b.asc.max(asc);
                    b.desc = b.desc.max(desc);
                    b.add(d, x, dy);
                };
                delim(self, &beg, &mut b);
                b.push_right(inner, size * 0.03);
                b.w += size * 0.03;
                delim(self, &end, &mut b);
                b
            }
            "m:func" => {
                let mut b = MathBox::default();
                if let Some(f) = n.child("m:fName") {
                    // Function names are upright.
                    let name = f.all_text();
                    let fb = if f.children.iter().all(|c| c.name == "m:r") { self.text(&name, size, false, false) } else { self.row(f, size) };
                    b.push_right(fb, 0.0);
                }
                let e = self.sub(n, "m:e", size);
                b.push_right(e, size * 0.17);
                b
            }
            "m:acc" => {
                let chr = n.child("m:accPr").and_then(|p| p.val("m:chr")).unwrap_or("\u{302}").to_owned();
                let shown = match chr.as_str() {
                    "\u{302}" => "ˆ",
                    "\u{303}" => "˜",
                    "\u{307}" => "˙",
                    "\u{308}" => "¨",
                    "\u{301}" => "´",
                    "\u{300}" => "`",
                    "\u{20D7}" | "\u{20D1}" => "→",
                    "\u{306}" => "˘",
                    "\u{30C}" => "ˇ",
                    other => other,
                }
                .to_owned();
                let mut b = self.sub(n, "m:e", size);
                if matches!(chr.as_str(), "\u{304}" | "\u{305}" | "¯") {
                    let lw = (size * 0.05).max(0.5);
                    b.parts.push((0.0, -b.asc - lw, Piece::Rule(b.w, lw)));
                    b.asc += lw * 2.0;
                    return b;
                }
                if b.parts.len() == 1
                    && let Piece::Text(base, st) = &b.parts[0].2
                {
                    // A single math atom uses a combining accent, not a separately spaced glyph.
                    // Keeping the mark in the same shaped run matches Word's anchored accent
                    // placement and preserves text extraction as (for example) `𝑎́`.
                    let combined: Arc<str> = format!("{base}{chr}").into();
                    let st = st.clone();
                    let w = self.shaper.measure(&combined, &st);
                    let metrics = self.shaper.style_metrics_pub(&st);
                    b.w = w;
                    b.asc = b.asc.max(metrics.0);
                    b.desc = b.desc.max(metrics.1);
                    b.parts[0].2 = Piece::Text(combined, st);
                    return b;
                }
                let a = self.text(&shown, size * 0.9, false, false);
                let y = -b.asc + a.desc + size * 0.55 - a.asc * 0.6;
                let x = (b.w - a.w) / 2.0;
                let top = -y + a.asc * 0.4;
                b.asc = b.asc.max(top);
                b.add(a, x, y - size * 0.15);
                b
            }
            "m:bar" => {
                let top = n.child("m:barPr").and_then(|p| p.val("m:pos")).is_some_and(|v| v == "top");
                let mut b = self.sub(n, "m:e", size);
                let lw = (size * 0.05).max(0.5);
                if top {
                    b.parts.push((0.0, -b.asc - lw * 2.0, Piece::Rule(b.w, lw)));
                    b.asc += lw * 3.0;
                } else {
                    b.parts.push((0.0, b.desc + lw, Piece::Rule(b.w, lw)));
                    b.desc += lw * 3.0;
                }
                b
            }
            "m:limLow" | "m:limUpp" => {
                let e = self.sub(n, "m:e", size);
                let lim = self.sub(n, "m:lim", script);
                let w = e.w.max(lim.w);
                let (ew, lw) = (e.w, lim.w);
                let mut b = MathBox { w, asc: e.asc, desc: e.desc, ..Default::default() };
                if n.name == "m:limLow" {
                    let y = e.desc + size * 0.05 + lim.asc;
                    b.desc = y + lim.desc;
                    b.add(lim, (w - lw) / 2.0, y);
                } else {
                    let y = -e.asc - size * 0.05 - lim.desc;
                    b.asc = -y + lim.asc;
                    b.add(lim, (w - lw) / 2.0, y);
                }
                b.add(e, (w - ew) / 2.0, 0.0);
                b
            }
            "m:groupChr" => {
                let pr = n.child("m:groupChrPr");
                let chr = pr.and_then(|p| p.val("m:chr")).unwrap_or("⏟").to_owned();
                let top = pr.and_then(|p| p.val("m:pos")).is_some_and(|v| v == "top");
                let e = self.sub(n, "m:e", size);
                let g = self.text(&chr, size, false, false);
                let w = e.w.max(g.w);
                let (ew, gw) = (e.w, g.w);
                let mut b = MathBox { w, asc: e.asc, desc: e.desc, ..Default::default() };
                if top {
                    let y = -e.asc - g.desc;
                    b.asc = -y + g.asc;
                    b.add(g, (w - gw) / 2.0, y);
                } else {
                    let y = e.desc + g.asc;
                    b.desc = y + g.desc;
                    b.add(g, (w - gw) / 2.0, y);
                }
                b.add(e, (w - ew) / 2.0, 0.0);
                b
            }
            "m:m" => {
                let rows: Vec<Vec<MathBox>> = n.children.iter().filter(|c| c.name == "m:mr").map(|r| r.children.iter().filter(|c| c.name == "m:e").map(|e| self.row(e, size)).collect()).collect();
                self.grid(rows, size, true)
            }
            "m:eqArr" => {
                // Split rows on `&` alignment tabs inside `m:t` so aligned equation systems line up.
                let mut rows: Vec<Vec<MathBox>> = Vec::new();
                let mut has_align = false;
                for e in n.children.iter().filter(|c| c.name == "m:e") {
                    let cols = self.eq_arr_row(e, size);
                    if cols.len() > 1 {
                        has_align = true;
                    }
                    rows.push(cols);
                }
                if has_align {
                    self.grid_aligned(rows, size)
                } else {
                    self.grid(rows, size, false)
                }
            }
            "m:box" => self.sub(n, "m:e", size),
            "m:borderBox" => {
                let pr = n.child("m:borderBoxPr");
                let flag = |k: &str| pr.and_then(|p| p.val(k)).is_some_and(|v| v == "1" || v == "on" || v == "true");
                let e = self.sub(n, "m:e", size);
                let lw = (size * 0.05).max(0.5);
                let pad = size * 0.1;
                let mut b = MathBox { w: e.w + pad * 2.0, asc: e.asc + pad, desc: e.desc + pad, ..Default::default() };
                let (w, asc, desc) = (b.w, b.asc, b.desc);
                b.add(e, pad, 0.0);
                if !flag("m:hideTop") {
                    b.parts.push((0.0, 0.0, Piece::Line(vec![[0.0, -asc], [w, -asc]], lw)));
                }
                if !flag("m:hideBot") {
                    b.parts.push((0.0, 0.0, Piece::Line(vec![[0.0, desc], [w, desc]], lw)));
                }
                if !flag("m:hideLeft") {
                    b.parts.push((0.0, 0.0, Piece::Line(vec![[0.0, -asc], [0.0, desc]], lw)));
                }
                if !flag("m:hideRight") {
                    b.parts.push((0.0, 0.0, Piece::Line(vec![[w, -asc], [w, desc]], lw)));
                }
                if flag("m:strikeH") {
                    let mid = (desc - asc) * 0.5;
                    b.parts.push((0.0, 0.0, Piece::Line(vec![[0.0, mid], [w, mid]], lw)));
                }
                if flag("m:strikeV") {
                    b.parts.push((0.0, 0.0, Piece::Line(vec![[w * 0.5, -asc], [w * 0.5, desc]], lw)));
                }
                if flag("m:strikeBLTR") {
                    b.parts.push((0.0, 0.0, Piece::Line(vec![[0.0, desc], [w, -asc]], lw)));
                }
                if flag("m:strikeTLBR") {
                    b.parts.push((0.0, 0.0, Piece::Line(vec![[0.0, -asc], [w, desc]], lw)));
                }
                b
            }
            "m:phant" => {
                let pr = n.child("m:phantPr");
                let flag = |k: &str, d: bool| pr.and_then(|p| p.val(k)).map_or(d, |v| v == "1" || v == "on" || v == "true");
                let show = flag("m:show", false);
                let e = self.sub(n, "m:e", size);
                MathBox {
                    w: if flag("m:zeroWid", false) { 0.0 } else { e.w },
                    asc: if flag("m:zeroAsc", false) { 0.0 } else { e.asc },
                    desc: if flag("m:zeroDesc", false) { 0.0 } else { e.desc },
                    parts: if show { e.parts } else { Vec::new() },
                    display_align: None,
                }
            }
            "m:oMathPara" => {
                // Several equations: one after another with a gap.
                let mut b = MathBox::default();
                for (i, m) in n.children.iter().filter(|c| c.name == "m:oMath").enumerate() {
                    let r = self.row(m, size);
                    b.push_right(r, if i > 0 { size } else { 0.0 });
                }
                b
            }
            _ => self.row(n, size),
        }
    }

    /// Word's 11 pt matrix has 12.84 pt baseline spacing including the 0.03 em gap.
    /// Shorter fallback fonts must not shrink the rows; taller content still expands them.
    fn row_heights(rows: &[Vec<MathBox>], size: f32) -> Vec<(f32, f32)> {
        rows.iter().map(|row| {
            let asc = row.iter().map(|c| c.asc).fold(size * 0.7, f32::max);
            let desc = row.iter().map(|c| c.desc).fold(size * 0.2, f32::max);
            let extra = (1.137 * size - asc - desc).max(0.0) / 2.0;
            (asc + extra, desc + extra)
        }).collect()
    }

    /// Rows of cells (matrices, equation arrays), centred on the math axis.
    fn grid(&mut self, rows: Vec<Vec<MathBox>>, size: f32, centre_cells: bool) -> MathBox {
        let ncols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let mut col_w = vec![0.0f32; ncols];
        for r in &rows {
            for (i, c) in r.iter().enumerate() {
                col_w[i] = col_w[i].max(c.w);
            }
        }
        // Matrix columns sit 1.05 em apart (measured in Word: 17.8 pt between an 11 pt matrix's
        // columns, whose cells are as wide as Cambria Math's glyphs).
        let (col_gap, row_gap) = (size * if centre_cells { 1.05 } else { 1.15 }, size * 0.03);
        let heights = Self::row_heights(&rows, size);
        let total: f32 = heights.iter().map(|(a, d)| a + d).sum::<f32>() + row_gap * rows.len().saturating_sub(1) as f32;
        let axis = size * 0.25;
        let mut y = -axis - total / 2.0;
        let w = col_w.iter().sum::<f32>() + col_gap * ncols.saturating_sub(1) as f32;
        // A matrix occupies the full rows above the centred layout axis; Word leaves extra
        // ascent above its top row (measured in Word on fixture 11).
        let mut b = MathBox { w, asc: axis + total / 2.0 + if centre_cells { size * 0.2 } else { 0.0 }, desc: total / 2.0 - axis, ..Default::default() };
        for (r, (asc, desc)) in rows.into_iter().zip(heights) {
            let base = y + asc;
            let mut x = 0.0;
            for (i, c) in r.into_iter().enumerate() {
                let dx = if centre_cells { (col_w[i] - c.w) / 2.0 } else { 0.0 };
                b.add(c, x + dx, base);
                x += col_w[i] + col_gap;
            }
            y += asc + desc + row_gap;
        }
        b
    }

    /// Splits an `m:eqArr` row at `&` alignment markers in its runs into alignment columns.
    fn eq_arr_row(&mut self, e: &Node, size: f32) -> Vec<MathBox> {
        let mut cols = vec![MathBox::default()];
        for c in &e.children {
            if c.name == "m:r" {
                let t = c.all_text();
                if t.contains('&') {
                    let normal = c.child("m:rPr").and_then(|p| p.val("m:nor")).is_some_and(|v| v == "1" || v == "on");
                    let sty = c.child("m:rPr").and_then(|p| p.val("m:sty")).unwrap_or("i");
                    let italic = !normal && sty != "p" && sty != "b";
                    let bold = sty == "b" || sty == "bi";
                    for (idx, seg) in t.split('&').enumerate() {
                        if idx > 0 {
                            cols.push(MathBox::default());
                        }
                        if !seg.is_empty() {
                            let script = c.child("m:rPr").and_then(|p| p.val("m:scr"));
                            let piece = if italic { self.text(&math_alphabet(seg, sty, script), size, false, bold) } else { self.text(seg, size, false, bold) };
                            cols.last_mut().unwrap().push_right(piece, 0.0);
                        }
                    }
                    continue;
                }
            }
            let piece = self.node(c, size, false);
            cols.last_mut().unwrap().push_right(piece, 0.0);
        }
        cols
    }

    /// Equation array with `&` alignment points: even columns right-aligned, odd columns left-aligned.
    fn grid_aligned(&mut self, rows: Vec<Vec<MathBox>>, size: f32) -> MathBox {
        let ncols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let mut col_w = vec![0.0f32; ncols];
        for r in &rows {
            for (i, c) in r.iter().enumerate() {
                col_w[i] = col_w[i].max(c.w);
            }
        }
        let col_gap = size * 0.18;
        let row_gap = size * 0.08;
        let heights = Self::row_heights(&rows, size);
        let total: f32 = heights.iter().map(|(a, d)| a + d).sum::<f32>() + row_gap * rows.len().saturating_sub(1) as f32;
        // Word centres an aligned system 0.12 em above the matrix's axis (measured in Word, fixture 11).
        let axis = size * 0.37;
        let mut y = -axis - total / 2.0;
        let w = col_w.iter().sum::<f32>() + col_gap * ncols.saturating_sub(1) as f32;
        let mut b = MathBox { w, asc: axis + total / 2.0, desc: total / 2.0 - axis, ..Default::default() };
        for (r, (asc, desc)) in rows.into_iter().zip(heights) {
            let base = y + asc;
            let mut x = 0.0;
            for (i, c) in r.into_iter().enumerate() {
                let dx = if i % 2 == 0 { col_w[i] - c.w } else { 0.0 };
                b.add(c, x + dx, base);
                x += col_w[i] + col_gap;
            }
            y += asc + desc + row_gap;
        }
        b
    }
}

/// Crisp vector stretchy delimiters for tall math enclosures (`( ) [ ] { } | ‖`).
fn stretchy_fence(ch: &str, asc: f32, desc: f32, size: f32) -> Option<MathBox> {
    let top = -asc - size * 0.04;
    let bot = desc + size * 0.04;
    let h = bot - top;
    let lw = (size * 0.055).max(0.6);
    let mut b = MathBox { w: size * 0.34, asc: -top, desc: bot, parts: Vec::new(), display_align: None };
    match ch {
        "[" => {
            let w = size * 0.28;
            b.w = w + lw * 2.0;
            b.parts.push((lw, 0.0, Piece::Line(vec![[w, top], [0.0, top], [0.0, bot], [w, bot]], lw)));
        }
        "]" => {
            let w = size * 0.28;
            b.w = w + lw * 2.0;
            b.parts.push((lw, 0.0, Piece::Line(vec![[0.0, top], [w, top], [w, bot], [0.0, bot]], lw)));
        }
        "|" => {
            b.w = size * 0.22;
            let x = b.w * 0.5;
            b.parts.push((0.0, 0.0, Piece::Line(vec![[x, top], [x, bot]], lw)));
        }
        "‖" | "||" => {
            b.w = size * 0.34;
            let (x0, x1) = (b.w * 0.32, b.w * 0.68);
            b.parts.push((0.0, 0.0, Piece::Line(vec![[x0, top], [x0, bot]], lw)));
            b.parts.push((0.0, 0.0, Piece::Line(vec![[x1, top], [x1, bot]], lw)));
        }
        "(" | ")" => {
            let w = (size * 0.36).min(h * 0.22);
            b.w = w + lw * 2.0;
            let left = ch == "(";
            let pts: Vec<[f32; 2]> = (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    let curve = 4.0 * (t - 0.5) * (t - 0.5);
                    let x = if left { lw + w * curve } else { lw + w * (1.0 - curve) };
                    [x, top + h * t]
                })
                .collect();
            b.parts.push((0.0, 0.0, Piece::Line(pts, lw)));
        }
        "{" | "}" => {
            let w = (size * 0.42).min(h * 0.25);
            b.w = w + lw * 2.0;
            let left = ch == "{";
            let mid = (top + bot) * 0.5;
            let r = (w * 0.45).min(h * 0.12);
            let mx = w * 0.5;
            let pts = vec![
                [w, top],
                [mx + r, top],
                [mx, top + r],
                [mx, mid - r],
                [0.0, mid],
                [mx, mid + r],
                [mx, bot - r],
                [mx + r, bot],
                [w, bot],
            ];
            let pts: Vec<[f32; 2]> = pts
                .into_iter()
                .map(|p| [lw + if left { p[0] } else { w - p[0] }, p[1]])
                .collect();
            b.parts.push((0.0, 0.0, Piece::Line(pts, lw)));
        }
        _ => return None,
    }
    Some(b)
}

/// The size (pt) of the first run in `n` whose `w:rPr` sets one.
fn explicit_run_size(n: &Node) -> Option<f32> {
    if n.name == "m:r"
        && let Some(hp) = n.child("w:rPr").and_then(|p| p.wval("w:sz")).and_then(|v| v.parse::<f32>().ok())
    {
        return Some(hp / 2.0);
    }
    n.children.iter().find_map(explicit_run_size)
}

/// Lays out an `m:oMath`/`m:oMathPara` element's XML at the text style `base`.
pub(crate) fn layout(shaper: &mut Shaper, xml: &str, base: &DrawStyle) -> Option<MathBox> {
    let root = parse(xml)?;
    let family = shaper.fonts.resolve("Cambria Math");
    // An equation's structure is set at the size of its runs (Word: the first run's `w:sz`), not
    // the paragraph's, when they say so.
    let mut base = base.clone();
    if let Some(size) = explicit_run_size(&root) {
        base.size = size;
        base.line_size = size;
    }
    let size = base.size;
    let inline = root.name == "m:oMath";
    let mut cx = MathCx { shaper, family, base: base.clone(), inline };
    let mut b = cx.node(&root, size, true);
    if inline && root.contains("m:f") {
        // Word keeps an inline fraction's glyphs at the math baseline, but its line box is
        // tighter than the full Cambria Math ascent/descent span. Without this correction the
        // next paragraph (and inline objects anchored there) starts about 5 pt too low.
        b.asc = (b.asc - size * 0.12).max(size * 0.7);
        b.desc = (b.desc - size * 0.30).max(size * 0.2);
    }
    // A little room either side, as Word leaves.
    let pad = size * 0.05;
    b.parts.iter_mut().for_each(|p| p.0 += pad);
    b.w += pad * 2.0;
    if root.name == "m:oMathPara" {
        let jc = root.child("m:oMathParaPr").and_then(|p| p.val("m:jc")).unwrap_or("center");
        b.display_align = Some(match jc {
            "left" => quire_model::Align::Left,
            "right" | "end" => quire_model::Align::Right,
            _ => quire_model::Align::Center,
        });
    }
    Some(b)
}

#[cfg(test)]
mod tests {
    use super::math_alphabet;

    #[test]
    fn maps_omml_italic_alphabets() {
        assert_eq!(math_alphabet("ahzA", "i", None), "𝑎ℎ𝑧𝐴");
        assert_eq!(math_alphabet("θ", "i", None), "𝜃");
        assert_eq!(math_alphabet("xR", "bi", None), "𝒙𝑹");
    }

    #[test]
    fn maps_omml_double_struck_with_unicode_holes() {
        assert_eq!(math_alphabet("RABCZ", "bi", Some("double-struck")), "ℝ𝔸𝔹ℂℤ");
    }
}

//! Equations (OMML, `m:oMath`): laid out into positioned text, rules and strokes, TeX-style
//! enough for what documents contain — fractions, scripts, radicals, n-ary operators,
//! delimiters, functions, accents, bars, limits, matrices and equation arrays.

use std::sync::Arc;

use quick_xml::events::Event;
use quire_model::Rgb;
use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    instance::{LocationRef, Size},
    metrics::BoundingBox,
};

use crate::math_fences;
use crate::math_scripts::{self, Corner, Glyph, PLAIN, kern};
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
    /// A filled outline (tall fences), points relative to the piece's offset.
    Fill(Vec<[f32; 2]>),
    /// The colour of the rules and lines from here on; before the first it's that of the first text.
    Ink(Rgb),
}

/// An equation (or part of one): width, height above and below the baseline, and pieces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MathBox {
    pub w: f32,
    pub asc: f32,
    pub desc: f32,
    pub parts: Vec<(f32, f32, Piece)>,
    pub display_align: Option<quire_model::Align>,
    /// The room between it and another displayed equation on its line.
    pub after: f32,
    /// The italic correction of its last letter: room before what isn't a letter, not yet in `w`.
    corr: f32,
    /// Whether it begins with a letter or digit, which that room isn't kept before. Before a
    /// binary operator it is kept: Word's 𝑥 in 𝑥+𝑦 at 12 pt advances 9.48 pt, its advance,
    /// italic correction and the binary gap together (measured in Word).
    letter: bool,
    /// The point accents are centred on, where it isn't the middle.
    accent: Option<f32>,
    /// Whether it's between tall fences, which has it kept apart like a fraction.
    tall: bool,
    /// Whether it's a root around a fraction, which is kept apart from what comes after it only.
    after_root: bool,
    /// The glyphs it begins and ends with, where scripts are tucked in.
    first: Option<Glyph>,
    last: Option<Glyph>,
}

impl MathBox {
    fn add(&mut self, other: MathBox, dx: f32, dy: f32) {
        self.parts.extend(other.parts.into_iter().map(|(x, y, p)| (x + dx, y + dy, p)));
    }

    /// Counts the room from `y` down as ink, though nothing is drawn there (see [`layout`]).
    fn keep(&mut self, y: f32, h: f32) {
        self.parts.push((0.0, y, Piece::Rule(0.0, h)));
    }

    /// Has the rules and lines whose colour isn't set drawn in `color`: those of a construct, not
    /// those of what's in it.
    fn inked(mut self, color: Rgb) -> MathBox {
        let is_line = |p: &Piece| matches!(p, Piece::Rule(w, _) if *w > 0.0) || matches!(p, Piece::Line(..) | Piece::Fill(_));
        if self.parts.iter().any(|p| is_line(&p.2)) {
            let mut set = false;
            for part in std::mem::take(&mut self.parts) {
                if !set && is_line(&part.2) {
                    self.parts.push((0.0, 0.0, Piece::Ink(color)));
                }
                set = matches!(part.2, Piece::Ink(_));
                self.parts.push(part);
            }
        }
        self
    }

    /// Appends `b` to the right, on the same baseline.
    fn push_right(&mut self, b: MathBox, gap: f32) {
        let x = self.w + gap + if b.letter { 0.0 } else { self.corr };
        if self.parts.is_empty() {
            (self.letter, self.first) = (b.letter, b.first);
        }
        (self.corr, self.last) = (b.corr, b.last);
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
    /// Whether it's shown, rather than properties or bookmarks.
    fn is_content(&self) -> bool {
        !(self.name.ends_with("Pr") || self.name == "w:bookmarkStart" || self.name == "w:bookmarkEnd")
    }

    /// A run's text.
    fn run_text(&self) -> String {
        self.children.iter().filter(|c| c.name == "m:t").map(|c| c.text.as_str()).collect()
    }

    /// Whether this run is ordinary text (`m:nor`).
    fn is_normal(&self) -> bool {
        self.child("m:rPr").and_then(|p| p.child("m:nor")).is_some()
    }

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
                'α'..='ω' | '∂' | 'ϵ' | 'ϑ' | 'ϰ' | 'ϕ' | 'ϱ' | 'ϖ' => {
                    let start = if bold_italic { 0x1D736 } else { 0x1D6FC };
                    let i = "∂ϵϑϰϕϱϖ".chars().position(|v| v == c).map_or(c as u32 - 'α' as u32, |i| 25 + i as u32);
                    char::from_u32(start + i).unwrap_or(c)
                }
                'Α'..='Ω' => {
                    let start = if bold_italic { 0x1D71C } else { 0x1D6E2 };
                    char::from_u32(start + (c as u32 - 'Α' as u32)).unwrap_or(c)
                }
                '0'..='9' if bold_italic => char::from_u32(0x1D7CE + (c as u32 - '0' as u32)).unwrap_or(c),
                '-' => '−',
                c => c,
            }
        })
        .collect()
}

/// What a symbol or structure is to its neighbours, which gives the space between them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Class {
    /// The end of a row (an equation, an argument).
    #[default]
    Edge,
    Ord,
    Open,
    Close,
    Slash,
    Punct,
    Comma,
    Relation,
    Binary,
    /// A plus or minus, which is binary or unary.
    Sign,
    Unary,
    /// A fraction, function or sum.
    Inner,
    Dots,
}

fn class(c: char) -> Class {
    match c {
        '+' | '-' | '−' | '–' | '—' | '±' | '∓' => Class::Sign,
        '×' | '÷' | '·' | '⋅' | '∙' | '*' | '∗' | '⋆' | '∘' | '∪' | '∩' | '∧' | '∨' | '∔' | '∖' | '≀' | '⊌'..='⊎' | '⊓' | '⊔' | '⊕'..='⊝' => Class::Binary,
        '=' | '<' | '>' | '†' | '‡' | '∝' | '∶' | '∷' | '⋮' | '⋰' | '⋱' => Class::Relation,
        '\u{2190}'..='\u{21FF}' | '\u{27F0}'..='\u{27FF}' | '\u{2900}'..='\u{297F}' | '∈'..='∍' | '∣'..='∦' | '∴' | '∵' | '∻'..='⊋' | '⊏'..='⊒' | '⊢'..='⊩' | '⊲'..='⊵' => Class::Relation,
        ',' => Class::Comma,
        ';' | ':' | '.' => Class::Punct,
        '(' | '[' | '{' | '⟨' | '⌈' | '⌊' | '√' => Class::Open,
        ')' | ']' | '}' | '⟩' | '⌉' | '⌋' => Class::Close,
        '/' | '\\' => Class::Slash,
        '…' | '⋯' => Class::Dots,
        _ => Class::Ord,
    }
}

/// The space between neighbours, in ems (measured in Word). Signs are resolved.
fn space(left: Class, right: Class) -> f32 {
    use Class::*;
    const THIN: f32 = 1.0 / 6.0;
    match (left, right) {
        (Edge, _) | (_, Edge) => 0.0,
        (Comma | Punct, _) | (Dots, Close) => THIN,
        (Dots, Comma | Punct) => THIN,
        (Open | Slash, _) | (_, Close | Comma | Punct) => 0.0,
        (Relation | Binary, Relation | Binary) | (Unary, Relation) => 0.0,
        (Relation, _) | (_, Relation) => 5.0 / 18.0,
        (Dots, Binary) => THIN,
        (Binary, _) | (_, Binary) => 4.0 / 18.0,
        (Inner | Dots, Unary) | (Unary, Unary) => 0.0,
        (Inner | Dots, _) | (_, Inner | Dots) => THIN,
        _ => 0.0,
    }
}

/// A sign between `prev` and `next` is binary, but unary after an operator, a comma or what opens,
/// and before a relation, a comma or what closes. Others are what they are.
fn resolve(prev: Class, c: Class, next: Class) -> Class {
    use Class::*;
    match c {
        Sign if matches!(prev, Edge | Open | Slash | Comma | Punct | Relation | Binary) || matches!(next, Relation | Close | Comma | Punct) => Unary,
        Sign => Binary,
        c => c,
    }
}

/// The class of the structure `n`.
fn structure(n: &Node) -> Class {
    match n.name.as_str() {
        "m:f" | "m:func" | "m:nary" | "m:groupChr" => Class::Inner,
        "m:sSup" | "m:sSub" | "m:sSubSup" => {
            // (A relation with scripts still is one.)
            let base = n.child("m:e").map(|e| e.all_text()).unwrap_or_default();
            let mut chars = base.trim().chars();
            match (chars.next().map(class), chars.next()) {
                (Some(Class::Relation), None) => Class::Relation,
                _ => Class::Ord,
            }
        }
        _ => Class::Ord,
    }
}

/// The class of what comes last in `nodes`.
fn last_class(nodes: &[Node]) -> Class {
    let shown = |n: &&Node| n.is_content() && (n.name != "m:r" || !n.run_text().trim().is_empty());
    match nodes.iter().rfind(shown) {
        Some(n) if n.name != "m:r" => structure(n),
        Some(n) if !n.is_normal() => n.run_text().trim_end().chars().next_back().map_or(Class::Edge, class),
        Some(_) => Class::Ord,
        None => Class::Edge,
    }
}

/// Whether something in `n` makes the fences around it tall.
fn has_tall(n: &Node) -> bool {
    n.children.iter().any(|c| matches!(c.name.as_str(), "m:f" | "m:m" | "m:eqArr" | "m:nary") || has_tall(c))
}

/// The class of what comes first in `nodes`.
fn first_class(nodes: &[Node]) -> Class {
    for n in nodes.iter().filter(|n| n.is_content()) {
        if n.name != "m:r" {
            return structure(n);
        }
        if let Some(c) = n.run_text().chars().find(|c| !c.is_whitespace()) {
            return if n.is_normal() { Class::Ord } else { class(c) };
        }
    }
    Class::Edge
}

pub(crate) struct MathCx<'a> {
    pub shaper: &'a mut Shaper,
    /// The upright math font and the size of the paragraph's text.
    pub family: &'static str,
    pub base: DrawStyle,
    /// Paragraph font size before the first run overrides `base.size` (used by OMML
    /// constructs like `m:groupChr` / `m:limUpp` / `m:limLow` when `m:ctrlPr` omits `w:sz`).
    pub para_size: f32,
    /// The colour of what doesn't have its own.
    ink: Rgb,
    /// An equation in a line of text (not `m:oMathPara`): its fractions are set smaller.
    pub inline: bool,
    /// Radicands and denominators use the lower superscript shift of cramped math style.
    cramped: bool,
    /// What comes before and after the part of a row being laid out.
    prev: Class,
    next: Class,
    /// Whether this is part of a displayed fraction, where another is as compact as in text but its
    /// letters are full size (measured in Word).
    nested: bool,
    /// The level of scripts being laid out: 0 at full size, 1 in a script, 2 further in.
    level: u8,
    /// The size of the outermost construct being laid out. Only letters of that size are the maths
    /// font's own for scripts and have scripts tucked in (measured in Word).
    own_size: Option<f32>,
    own: bool,
    /// What comes before and after the whole equation.
    ends: (Class, Class),
}

/// A line of Cambria Math above and below its baseline, in ems, whatever stands in for it.
const LINE: (f32, f32) = (0.95, 0.222);

/// The room above the ink of an equation's parts (Cambria Math's leading, as measured in Word).
const INK_TOP: f32 = 0.146;

/// How far the axis that operators and fences are centred on is above the baseline, in ems.
const AXIS: f32 = 0.288;

/// The gap to a bar over or under something, and the bar's thickness, in ems.
const BAR: (f32, f32) = (0.168, 0.065);

/// The heights Cambria Math's root sign comes in, in ems; taller ones are put together.
const ROOTS: &[f32] = &[0.963, 1.242, 2.231, 3.334, 4.458, 5.581];

/// How far a superscript is raised and a subscript lowered to have a gap between them, given how far
/// they'd be alone: each does half of what's missing, and what reaches down in the superscript then
/// stays well above the baseline (measured in Word).
fn part_scripts(up: f32, down: f32, sup_desc: f32, sub_asc: f32, size: f32) -> (f32, f32) {
    let missing = size * 0.144 - (up + down - sup_desc - sub_asc);
    if missing <= 0.0 {
        return (up, down);
    }
    ((up + missing / 2.0).max(sup_desc + size * 0.372), down + missing / 2.0)
}

/// One of the sizes a large operator comes in: how far its ink is above and below the baseline, and
/// where limits beside it start, in ems.
#[derive(Clone, Copy)]
struct OperatorSize {
    asc: f32,
    desc: f32,
    sub_x: f32,
    sup_x: f32,
}

/// The sizes of a large operator in Cambria Math: in text, a larger one, displayed, and what grows
/// further (measured in Word).
fn operator_sizes(chr: &str) -> Vec<OperatorSize> {
    let signs = match chr {
        "∫" | "∮" | "∱" | "∲" | "∳" => 0.0,
        "∬" | "∯" => 1.0,
        "∭" | "∰" => 2.0,
        _ => {
            let widths: &[f32] = match chr {
                "∑" => &[0.708, 1.134, 1.326, 2.088, 2.904],
                "∏" | "∐" => &[0.816, 1.014, 1.512, 2.154, 2.922],
                "⋁" | "⋀" => &[0.666, 0.912, 1.44],
                "⨀" | "⨁" | "⨂" => &[0.87, 1.32, 2.13],
                _ => &[0.774, 0.93, 1.398],
            };
            let ink = [(0.739, 0.167), (0.85, 0.275), (1.244, 0.668), (1.736, 1.154), (2.39, 1.808)];
            return widths.iter().zip(ink).map(|(&w, (asc, desc))| OperatorSize { asc, desc, sub_x: w, sup_x: w }).collect();
        }
    };
    // Each sign further of a double or triple integral makes it wider.
    let sizes = [
        (0.828, 0.25, 0.384, 0.588, 0.338),
        (0.965, 0.386, 0.39, 0.594, 0.358),
        (1.366, 0.79, 0.438, 0.81, 0.398),
        (1.9, 1.323, 0.498, 1.038, 0.498),
        (2.6, 2.02, 0.642, 1.308, 0.6),
        (3.126, 2.548, 0.612, 1.23, 0.6),
    ];
    sizes.iter().map(|&(asc, desc, sub_x, sup_x, more)| OperatorSize { asc, desc, sub_x: sub_x + signs * more, sup_x: sup_x + signs * more }).collect()
}

impl MathCx<'_> {
    fn text_ink(&mut self, text: &str, style: &DrawStyle) -> Option<BoundingBox> {
        let mut bounds: Option<BoundingBox> = None;
        for run in self.shaper.glyph_runs(text, style) {
            let Ok(font) = FontRef::from_index(run.font.data.as_ref(), run.font.index) else {
                continue;
            };
            let glyphs = font.glyph_metrics(Size::new(run.size), LocationRef::default());
            for (id, x, y, _, _) in run.glyphs {
                if let Some(mut ink) = glyphs.bounds(GlyphId::new(id)) {
                    if ink.x_min == ink.x_max && ink.y_min == ink.y_max {
                        continue;
                    }
                    ink.x_min = (ink.x_min + x) * style.scale_x;
                    ink.x_max = (ink.x_max + x) * style.scale_x;
                    ink.y_min += y;
                    ink.y_max += y;
                    if let Some(b) = &mut bounds {
                        b.x_min = b.x_min.min(ink.x_min);
                        b.x_max = b.x_max.max(ink.x_max);
                        b.y_min = b.y_min.min(ink.y_min);
                        b.y_max = b.y_max.max(ink.y_max);
                    } else {
                        bounds = Some(ink);
                    }
                }
            }
        }
        bounds
    }

    /// Ink above and below the baseline. The text line metrics include room for every glyph in
    /// the font, so they are unsuitable for placing marks or sizing fences around an expression.
    fn ink(&mut self, b: &MathBox) -> (f32, f32) {
        let mut asc = 0.0f32;
        let mut desc = 0.0f32;
        for (_, y, piece) in &b.parts {
            match piece {
                Piece::Text(text, style) => {
                    // A letter or digit is as tall as Word's, whatever font stands in for it.
                    let mut chars = text.chars();
                    if let (Some(c), None) = (chars.next(), chars.next())
                        && (c.is_alphanumeric() || c == '∞')
                        && let Some((above, below)) = math_scripts::ink(c, style.script)
                    {
                        asc = asc.max(above * style.size - y);
                        desc = desc.max(y + below * style.size);
                    } else if let Some(ink) = self.text_ink(text, style) {
                        asc = asc.max(ink.y_max - y);
                        desc = desc.max(y - ink.y_min);
                    }
                }
                Piece::Ink(_) => {}
                Piece::Fill(points) => {
                    for point in points {
                        asc = asc.max(-y - point[1]);
                        desc = desc.max(y + point[1]);
                    }
                }
                Piece::Rule(_, h) => {
                    asc = asc.max(-y);
                    desc = desc.max(y + h);
                }
                Piece::Line(points, width) => {
                    for point in points {
                        asc = asc.max(width / 2.0 - y - point[1]);
                        desc = desc.max(width / 2.0 + y + point[1]);
                    }
                }
            }
        }
        (asc, desc)
    }

    fn style(&mut self, size: f32, italic: bool, bold: bool) -> DrawStyle {
        let mut st = self.base.clone();
        st.family = self.family;
        st.metrics = None;
        st.size = size;
        st.line_size = size;
        st.script = if self.own { self.level } else { PLAIN };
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
        let (asc, desc) = (size * LINE.0, size * LINE.1);
        let mut b = MathBox { asc, desc, ..Default::default() };
        // Each glyph sits at Word's advance for it (Cambria Math's, not the stand-in's), so an
        // equation keeps Word's widths and spacing.
        let mut buf = [0u8; 4];
        for c in s.chars() {
            let t: &str = c.encode_utf8(&mut buf);
            let w = match crate::math_scripts::advance(c, st.script) {
                Some(em) => em * size,
                None => self.shaper.measure(t, &st),
            };
            b.parts.push((b.w, 0.0, Piece::Text(t.into(), st.clone())));
            b.w += w;
        }
        b.letter = s.starts_with(char::is_alphanumeric);
        let glyph = |c| Glyph { c, level: self.level, size };
        (b.first, b.last) = (s.chars().next().filter(|_| self.own).map(glyph), s.chars().last().filter(|_| self.own).map(glyph));
        if let Some((at, corr)) = s.chars().last().and_then(crate::math_accents::accent) {
            b.corr = corr * size;
            b.accent = (b.parts.len() == 1).then_some(at * size);
        }
        b
    }

    /// A run of math text. Its `w:rPr` sets its size and colour: the size is the run's at the
    /// equation's own level, so a script or fraction part of it scales the same way (Word's
    /// superscript of an 11 pt run is 8 pt).
    fn run_segment(&mut self, r: &Node, text: &str) -> MathBox {
        let level = self.level;
        let points = run_size(r).unwrap_or(self.para_size);
        let own = std::mem::replace(&mut self.own, self.own_size.is_none_or(|own| own == points));
        let size = math_scripts::size(points, level);
        let saved_color = r.child("w:rPr").and_then(|p| p.wval("w:color")).and_then(Rgb::from_hex).map(|c| std::mem::replace(&mut self.base.color, c));
        let mut out = self.run_text(r, text, size, level > 0);
        // A math run's own underline, strikethrough, highlight and shading are drawn over
        // its text as ordinary text's are (printed math-underline.docx: single and double
        // underline, strike, highlight and shading at 12 pt, underline at 24 pt).
        if let Some(p) = r.child("w:rPr") {
            let x = out.parts.iter().filter(|(_, _, piece)| matches!(piece, Piece::Text(..))).map(|(x, _, _)| *x).fold(f32::INFINITY, f32::min);
            if x.is_finite() && out.w > x {
                let w = out.w - x;
                let ink = self.base.color;
                let highlight = p.wval("w:highlight").and_then(|name| match quire_model::Highlight::from_name(name) {
                    quire_model::Highlight::Rgb(c) => Some(c),
                    quire_model::Highlight::None => None,
                }).or_else(|| p.child("w:shd").and_then(|shd| shd.attrs.iter().find(|(k, _)| k == "w:fill")).and_then(|(_, v)| Rgb::from_hex(v)));
                if let Some(c) = highlight {
                    out.parts.splice(0..0, [(0.0, 0.0, Piece::Ink(c)), (x, -size * 0.95, Piece::Rule(w, size * 1.23)), (0.0, 0.0, Piece::Ink(ink))]);
                }
                let mut rules: Vec<(f32, f32, Piece)> = Vec::new();
                if let Some(u) = p.child("w:u") {
                    let kind = u.attrs.iter().find(|(k, _)| k == "w:val").map_or(quire_model::Underline::Single, |(_, v)| quire_model::Underline::parse(v));
                    let colour = u.attrs.iter().find(|(k, _)| k == "w:color").and_then(|(_, v)| Rgb::from_hex(v)).unwrap_or(ink);
                    // The underline joins underlined text beside the equation at that
                    // text's place (printed math-underline-join.docx: math and Arial both
                    // underlined are one bar 1.2 pt below the baseline at 12 pt, where the
                    // math alone is 0.72 below and Arial alone 1.32; the bar is the
                    // width-weighted mean of the stretch, as printed underlines are).
                    // The base style's underline place is that mean's approximation here:
                    // a math run underlined on its own prints 0.48 pt higher in Word
                    // (math-underline-fonts.docx, beside Arial, Calibri and Times alike).
                    let scale = size / self.para_size.max(1.0);
                    let y = -self.base.underline_pos * scale;
                    match kind.drawn() {
                        quire_model::Underline::None | quire_model::Underline::Words => {}
                        quire_model::Underline::Double => {
                            rules.push((0.0, 0.0, Piece::Ink(colour)));
                            rules.push((x, size * 0.03, Piece::Rule(w, size * 0.03)));
                            rules.push((x, size * 0.14, Piece::Rule(w, size * 0.03)));
                        }
                        quire_model::Underline::Thick => {
                            rules.push((0.0, 0.0, Piece::Ink(colour)));
                            rules.push((x, y, Piece::Rule(w, size * 0.114)));
                        }
                        _ => {
                            rules.push((0.0, 0.0, Piece::Ink(colour)));
                            rules.push((x, y, Piece::Rule(w, (self.base.underline_thickness * scale).max(0.5))));
                        }
                    }
                }
                let struck = |name: &str| p.child(name).is_some_and(|e| !e.attrs.iter().any(|(k, v)| k == "w:val" && matches!(v.as_str(), "0" | "false" | "off")));
                if struck("w:strike") || struck("w:dstrike") {
                    // Printed math-underline.docx: strike top 3 pt above the baseline at
                    // 12 pt, 0.6 thick.
                    rules.push((0.0, 0.0, Piece::Ink(ink)));
                    rules.push((x, -size * 0.25, Piece::Rule(w, size * 0.05)));
                    if struck("w:dstrike") {
                        rules.push((x, -size * 0.25 - size * 0.1, Piece::Rule(w, size * 0.05)));
                    }
                }
                if !rules.is_empty() {
                    rules.push((0.0, 0.0, Piece::Ink(ink)));
                    out.parts.extend(rules);
                }
            }
        }
        self.own = own;
        if let Some(c) = saved_color {
            self.base.color = c;
        }
        out
    }

    /// A run of math text: variables in italic, operators spaced.
    fn run_text(&mut self, r: &Node, text: &str, size: f32, reduced: bool) -> MathBox {
        let rpr = r.child("m:rPr");
        let normal = r.is_normal();
        let sty = rpr.and_then(|p| p.val("m:sty")).unwrap_or(if normal { "p" } else { "i" });
        let plain = sty == "p" || sty == "b";
        let bold = sty == "b" || sty == "bi";
        let script = rpr.and_then(|p| p.val("m:scr"));
        if normal {
            if text.trim().is_empty() {
                return self.text(text, size, false, bold);
            }
            let gap = if reduced { 0.0 } else { space(self.prev, Class::Ord) * self.base.size };
            self.prev = Class::Ord;
            let mut out = MathBox::default();
            let b = self.text(text, size, false, bold);
            out.push_right(b, gap);
            return out;
        }
        let mut out = MathBox::default();
        let mut buf = String::new();
        let mut accent = None;
        // (The space before what's in the buffer.)
        let mut lead = 0.0;
        let mut flush = |cx: &mut MathCx, buf: &mut String, lead: &mut f32, out: &mut MathBox| {
            if !buf.is_empty() {
                let t = if plain && script != Some("double-struck") { buf.clone() } else { math_alphabet(buf, sty, script) };
                let b = cx.text(&t, size, false, bold);
                accent = b.accent;
                out.push_right(b, std::mem::take(lead));
                buf.clear();
            }
        };
        // A colon between spaces is a ratio.
        let text = text.replace(" : ", "∶");
        let chars: Vec<char> = text.chars().collect();
        let mut skip_space = false;
        for (i, &c) in chars.iter().enumerate() {
            if std::mem::take(&mut skip_space) { continue; }
            let next = || chars[i + 1..].iter().find(|c| !c.is_whitespace()).map_or(self.next, |&c| class(c));
            if c.is_whitespace() {
                // Word treats exactly two spaces after a comma as a 2em gap,
                // even across math runs. A single space is the comma's own.
                let follows_comma = self.prev == Class::Comma && (i == 0 || chars[i - 1] == ',') && next() != Class::Edge;
                if follows_comma && chars[i..].starts_with(&[' ', ' ']) && chars.get(i + 2) != Some(&' ') {
                    flush(self, &mut buf, &mut lead, &mut out);
                    out.w += 2.0 * size;
                    self.prev = Class::Edge;
                    skip_space = true;
                } else if !follows_comma || chars.get(i + 1).is_some_and(|c| c.is_whitespace()) {
                    flush(self, &mut buf, &mut lead, &mut out);
                    let b = self.text(&c.to_string(), size, false, bold);
                    out.push_right(b, 0.0);
                }
                continue;
            }
            let digit = |i: Option<usize>| i.and_then(|i| chars.get(i)).is_some_and(char::is_ascii_digit);
            let mut kind = class(c);
            // A point or comma in a number is part of it.
            if matches!(c, '.' | ',') && digit(Some(i + 1)) && (digit(i.checked_sub(1)) || c == '.' && self.prev != Class::Ord) {
                kind = Class::Ord;
            }
            let kind = resolve(self.prev, kind, next());
            let gap = if reduced { 0.0 } else { space(self.prev, kind) * self.base.size };
            let c = match c {
                '-' | '–' | '—' => '−',
                '*' => '∗',
                '\'' => '′',
                '…' if matches!(self.prev, Class::Binary | Class::Relation) => '⋯',
                c => c,
            };
            self.prev = kind;
            // Letters, digits and some signs aren't kept apart from the letter before them.
            let letter = kind == Class::Ord && (c.is_alphanumeric() || "%&#@′\"∂∇∞∅∠°$".contains(c));
            if letter {
                if gap > 0.0 {
                    flush(self, &mut buf, &mut lead, &mut out);
                    lead = gap;
                }
                buf.push(c);
            } else {
                flush(self, &mut buf, &mut lead, &mut out);
                let b = self.text(&c.to_string(), size, false, bold);
                out.push_right(b, gap);
            }
        }
        flush(self, &mut buf, &mut lead, &mut out);
        out.accent = text.chars().nth(1).is_none().then_some(accent).flatten();
        out
    }

    /// A structure in a row, with the space before it.
    fn structure(&mut self, n: &Node, size: f32, out: &mut MathBox) {
        let around = (self.prev, self.next);
        let b = self.node(n, size);
        let kind = if b.tall { Class::Inner } else { structure(n) };
        (self.prev, self.next) = around;
        let gap = if size < self.base.size { 0.0 } else { space(self.prev, kind) * self.base.size };
        self.prev = if b.after_root { Class::Inner } else { kind };
        out.push_right(b, gap);
    }

    /// Children laid side by side (an `m:e`, `m:num`, `m:oMath`, …).
    fn row(&mut self, n: &Node, size: f32) -> MathBox {
        let mut out = MathBox { asc: size * 0.7, desc: size * 0.2, ..Default::default() };
        let mut accent = None;
        let mut sum = false;
        let around = (std::mem::take(&mut self.prev), self.next);
        let ends = if n.name == "m:oMath" { self.ends } else { (Class::Edge, Class::Edge) };
        self.prev = ends.0;
        let color = std::mem::replace(&mut self.base.color, self.ink);
        for (i, c) in n.children.iter().enumerate().filter(|(_, c)| c.is_content()) {
            let alone = out.parts.is_empty();
            self.next = match first_class(&n.children[i + 1..]) {
                Class::Edge => ends.1,
                class => class,
            };
            if c.name == "m:r" {
                let b = self.run_segment(c, &c.run_text());
                accent = if alone { b.accent } else { None };
                out.push_right(b, 0.0);
            } else {
                let mut b = MathBox::default();
                self.structure(c, size, &mut b);
                accent = None;
                if alone && b.parts.len() == 1 {
                    accent = b.accent;
                }
                out.push_right(b, 0.0);
            }
            sum = c.name == "m:nary" && c.child("m:e").is_some_and(|e| !e.children.is_empty());
        }
        (self.prev, self.next) = around;
        self.base.color = color;
        out.accent = accent;
        out.after = if sum { size / 6.0 } else { 0.0 };
        out
    }

    /// The height above and below the baseline equation `n`, laid out as `b`, takes on its line:
    /// that of its text and otherwise of its ink, with room above but none below, and at least a
    /// line of the paragraph's size (measured in Word). `None` with parts that keep room without ink.
    fn extent(&mut self, n: &Node, b: &MathBox) -> Option<(f32, f32)> {
        fn blank(n: &Node) -> bool {
            let slot = matches!(n.name.as_str(), "m:e" | "m:sub" | "m:sup" | "m:num" | "m:den" | "m:lim" | "m:fName");
            n.name == "m:phant" || slot && n.all_text().trim().is_empty() || n.children.iter().any(blank)
        }
        fn parts<'n>(n: &'n Node, out: &mut Vec<&'n Node>) {
            for c in &n.children {
                if matches!(c.name.as_str(), "m:oMath" | "m:oMathPara") {
                    parts(c, out);
                } else if c.name.starts_with("m:") && !c.name.ends_with("Pr") {
                    out.push(c);
                }
            }
        }
        let mut items = Vec::new();
        parts(n, &mut items);
        if items.is_empty() || blank(n) {
            return None;
        }
        let (asc, desc) = self.ink(b);
        // (Of a construct, what's on the baseline in its own size, or in a line of text the
        // equation's.)
        let least = if self.inline { self.base.size } else { self.para_size };
        let on_line = b.parts.iter().filter_map(|(_, y, p)| if let Piece::Text(_, st) = p { (*y == 0.0 && st.script != PLAIN).then_some(st.size) } else { None }).fold(least, f32::max);
        let mut out = (asc + on_line * INK_TOP, desc);
        for c in items {
            let size = match c.name.as_str() {
                "m:m" | "m:eqArr" => {
                    // (These have a line's height of their own.)
                    let own = self.node(c, self.base.size);
                    out = (out.0.max(own.asc), out.1.max(own.desc));
                    continue;
                }
                "m:r" => run_size(c).unwrap_or(self.para_size),
                _ => on_line,
            };
            out = (out.0.max(size * LINE.0), out.1.max(size * LINE.1));
        }
        Some(out)
    }

    fn sub(&mut self, n: &Node, name: &str, size: f32) -> MathBox {
        let level = std::mem::replace(&mut self.level, math_scripts::level(size, self.base.size));
        let mut b = n.child(name).map(|c| self.row(c, size)).unwrap_or_default();
        self.level = level;
        (b.w, b.letter, b.after) = (b.w + b.corr, false, 0.0);
        b
    }

    /// Like [`Self::sub`], for what something else goes around: the room after it is its own.
    fn inside(&mut self, n: &Node, name: &str, size: f32) -> MathBox {
        MathBox { corr: 0.0, ..self.sub(n, name, size) }
    }

    fn cramped_sub(&mut self, n: &Node, name: &str, size: f32) -> MathBox {
        let saved = std::mem::replace(&mut self.cramped, true);
        let b = self.sub(n, name, size);
        self.cramped = saved;
        b
    }

    /// Structural size of an OMML construct: `<pr_name><m:ctrlPr><w:rPr><w:sz>` if present,
    /// otherwise the paragraph's font size (`para_size`), scaled by the current script level.
    fn ctrl_size(&self, n: &Node, pr_name: &str, size: f32) -> f32 {
        let points = n.child(pr_name).and_then(|p| p.child("m:ctrlPr")).and_then(run_size).unwrap_or(self.para_size);
        math_scripts::size(points, math_scripts::level(size, self.base.size))
    }

    fn scripts(&mut self, n: &Node, size: f32, script_size: f32) -> MathBox {
        let pr_name = match n.name.as_str() {
            "m:sSub" => "m:sSubPr",
            "m:sSup" => "m:sSupPr",
            "m:sSubSup" => "m:sSubSupPr",
            _ => "m:sPrePr",
        };
        let csz = self.ctrl_size(n, pr_name, size);
        let mut base = self.sub(n, "m:e", size);
        let sup = self.sub(n, "m:sup", script_size);
        let sub = self.cramped_sub(n, "m:sub", script_size);
        let prescript = n.name == "m:sPre";
        let (sup_asc, sup_desc) = self.ink(&sup);
        let (sub_asc, sub_desc) = self.ink(&sub);

        // The font's MATH script constants describe shifts from the math baseline and
        // clearance from the ink. A built-up nucleus also needs clearance from its ink.
        let mut up = csz * if self.cramped { 0.30 } else { 0.366 };
        let mut down = csz * 0.204;
        let tall_fence = n.child("m:e").is_some_and(|e| e.child("m:d").is_some()) && self.ink(&base).0 > csz * 0.95;
        if tall_fence || n.child("m:e").is_some_and(|e| {
            e.children.iter().any(|c| matches!(c.name.as_str(), "m:f" | "m:rad" | "m:m" | "m:eqArr") || run_size(c).is_some_and(|s| s * size > csz * self.base.size + 0.01))
        }) {
            let (asc, desc) = self.ink(&base);
            up = up.max(asc - csz * 0.225);
            down = down.max(desc + csz * 0.156);
        }
        up = up.max(sup_desc + csz * 0.117);
        down = down.max(sub_asc - csz * 0.371);
        if !sup.parts.is_empty() && !sub.parts.is_empty() {
            (up, down) = part_scripts(up, down, sup_desc, sub_asc, csz);
        }

        let script_w = if prescript { sup.w.max(sub.w) } else { sup.w.max(sub.w - base.corr) };
        let space = csz * 0.042;
        // Scripts are tucked in at the base's corners by the less of what they can be at the top and
        // bottom of where both are.
        let (base_asc, base_desc) = self.ink(&base);
        let sup_kern = [up - sup_desc, base_asc].map(|h| kern(base.last, Corner::TopRight, h) + kern(sup.first, Corner::BottomLeft, h - up));
        let sub_kern = [sub_asc - down, -base_desc].map(|h| kern(base.last, Corner::BottomRight, h) + kern(sub.first, Corner::TopLeft, h + down));
        let (sup_x, sub_x) = if prescript {
            // Prescripts end just before their base; align both on their right edge.
            let dx = script_w + space;
            base.parts.iter_mut().for_each(|(x, _, _)| *x += dx);
            (dx - sup.w, dx - sub.w)
        } else {
            (base.w + sup_kern[0].max(sup_kern[1]), base.w - base.corr + sub_kern[0].max(sub_kern[1]))
        };
        let right = if prescript { base.w + script_w } else { (sup_x + sup.w).max(sub_x + sub.w) };
        if !sup.parts.is_empty() {
            base.asc = base.asc.max(up + sup_asc + csz * INK_TOP);
            base.add(sup, sup_x, -up);
        }
        if !sub.parts.is_empty() {
            base.desc = base.desc.max(down + sub_desc);
            base.add(sub, sub_x, down);
        }
        base.w = right + space;
        (base.corr, base.last) = (0.0, None);
        if prescript {
            base.first = None;
        }
        base
    }

    fn radical(&mut self, e: MathBox, deg: MathBox, size: f32, reduced: bool) -> MathBox {
        let (asc, desc) = self.ink(&e);
        let rule = size * BAR.1;
        // (Less of a gap in text and in fractions.) A descender doesn't fit in the smallest sign at full size. The room a sign
        // leaves goes half below, but at most 0.11 em when displayed, and the rest above (measured in Word).
        let mut gap = size * if self.inline || self.nested { 0.081 } else { 0.168 };
        let need = asc + desc + gap + rule;
        let signs = if desc > size * 0.1 && !reduced { &ROOTS[1..] } else { ROOTS };
        let sign_h = signs.iter().map(|h| h * size).find(|&h| h >= need - if reduced { size * 0.04 } else { 0.0 }).unwrap_or(need);
        let spare = (sign_h - need).max(0.0);
        gap += if self.inline { spare / 2.0 } else { (spare / 2.0).max(spare - size * 0.11) };
        let top = -asc - gap - rule;
        let desc = top + sign_h;
        let mut st = self.style(size, false, false);
        let sign = "√";
        let Some(mut ink) = self.text_ink(sign, &st) else {
            return e;
        };
        let height = desc - top;
        let natural = ink.y_max - ink.y_min;
        let mut sign_w = crate::math_metrics::advance('√').unwrap_or(0.66) * size;
        if natural > 0.0 {
            // As tall as Word's; a grown sign keeps a narrow shoulder even around a tall radicand.
            st = self.style(size * height / natural, false, false);
            if height > size * ROOTS[0] + 0.01 {
                sign_w = sign_w.max(size * 0.75);
            }
            st.scale_x = (sign_w / self.shaper.measure(sign, &st)).min(1.0);
            if let Some(scaled) = self.text_ink(sign, &st) {
                ink = scaled;
            }
        }
        let bottom_fit = desc + ink.y_min;
        let sign_y = 0.0f32.clamp(bottom_fit, (top + ink.y_max).max(bottom_fit));
        let rule_y = sign_y - ink.y_max;
        let lead = (deg.w - sign_w * 0.35).max(0.0);
        let end = lead + sign_w + e.w;
        let rule_x = lead + (ink.x_max - rule).min(sign_w);
        let mut b = MathBox {
            w: end,
            asc: (size * LINE.0).max(-rule_y + rule + size * INK_TOP),
            desc: (size * LINE.1).max(sign_y - ink.y_min),
            ..Default::default()
        };
        b.parts.push((lead, sign_y, Piece::Text(sign.into(), st)));
        b.parts.push((rule_x, rule_y, Piece::Rule(end - rule_x, rule)));
        if !reduced || self.inline {
            b.keep(rule_y - rule, rule);
        }
        if !deg.parts.is_empty() {
            let (_, d) = self.ink(&deg);
            let y = sign_y - (ink.y_max - ink.y_min) * 0.65 - ink.y_min - d;
            b.asc = b.asc.max(-y + deg.asc);
            b.add(deg, size * 0.066, y);
        }
        b.add(e, lead + sign_w, 0.0);
        b
    }

    /// Lays out `n`, whose signs and lines have the colour of its `m:ctrlPr` (measured in Word).
    fn node(&mut self, n: &Node, size: f32) -> MathBox {
        let level = std::mem::replace(&mut self.level, math_scripts::level(size, self.base.size));
        let b = if n.name == "m:r" || !n.is_content() { self.construct(n, size) } else { self.coloured(n, size) };
        self.level = level;
        b
    }

    /// A construct, whose signs and lines have its own colour.
    fn coloured(&mut self, n: &Node, size: f32) -> MathBox {
        let pr = n.children.iter().find(|c| c.name.strip_prefix(&*n.name) == Some("Pr"));
        let color = pr.and_then(|p| p.child("m:ctrlPr")?.child("w:rPr")?.wval("w:color")).and_then(Rgb::from_hex).unwrap_or(self.ink);
        let around = std::mem::replace(&mut self.base.color, color);
        let own_size = self.own_size;
        if !matches!(n.name.as_str(), "m:oMathPara" | "m:oMath") {
            self.own_size.get_or_insert(pr.and_then(|p| p.child("m:ctrlPr")).and_then(run_size).unwrap_or(self.para_size));
        }
        let b = self.construct(n, size).inked(color);
        self.own_size = own_size;
        self.base.color = around;
        b
    }

    fn construct(&mut self, n: &Node, size: f32) -> MathBox {
        let axis = size * 0.286;
        let script = math_scripts::size(self.base.size, if size < self.base.size { 2 } else { 1 });
        match n.name.as_str() {
            "m:r" => self.run_segment(n, &n.run_text()),
            "m:f" => {
                let kind = n.child("m:fPr").and_then(|p| p.val("m:type")).unwrap_or("bar");
                let csz = self.ctrl_size(n, "m:fPr", size);
                let f_axis = csz * 0.286;
                // Display fractions use full-size arguments. Inline fractions step down
                // to script size, as do fractions that are already in a script.
                let display = !self.inline && size >= self.base.size;
                // A nested stack steps down to script size even in a display; a barred fraction keeps full-size arguments.
                let fs = if (display && !(self.nested && kind == "noBar")) || matches!(kind, "lin" | "skw") { size } else { script };
                // (A linear one is no smaller for what's in it.)
                let nested = self.nested;
                self.nested |= kind != "lin";
                let num = self.sub(n, "m:num", fs);
                let den = self.cramped_sub(n, "m:den", fs);
                self.nested = nested;
                let display = display && !nested;
                if kind == "lin" {
                    let mut b = MathBox { corr: 0.0, ..num };
                    // (A fraction slash, drawn as the like one of the font in its place.)
                    let slash = self.text("/", csz, false, false);
                    let room = csz * 0.56 - slash.w;
                    b.push_right(slash, room / 2.0);
                    b.push_right(den, room / 2.0);
                    b.corr = 0.0;
                    return b;
                }
                if kind == "skw" {
                    // Up and down from a slash, the ink 0.065 em apart, around half the axis's height (measured in Word).
                    let ((num_asc, num_desc), (den_asc, den_desc)) = (self.ink(&num), self.ink(&den));
                    let rise = num_desc + den_asc + csz * 0.065;
                    let den_y = (num_asc + rise - den_desc) / 2.0 - f_axis / 2.0;
                    let slash = self.text("⁄", csz, false, false);
                    let (up, down) = self.ink(&slash);
                    let gap = csz * 0.414;
                    let mut b = MathBox { w: num.w + gap + den.w, asc: rise - den_y + num_asc, desc: den_y + den_desc, ..Default::default() };
                    let (num_w, slash_w) = (num.w, slash.w);
                    b.add(num, 0.0, den_y - rise);
                    b.add(slash, num_w + (gap - slash_w) / 2.0, (up - down) / 2.0 - f_axis / 2.0);
                    b.add(den, num_w + gap, den_y);
                    return b;
                }
                let bar = csz * 0.065;
                let gap = csz * if display { 0.127 } else { 0.065 };
                let w = num.w.max(den.w);
                let mut b = MathBox { w, ..Default::default() };
                let (num_asc, num_desc) = self.ink(&num);
                let (den_asc, den_desc) = self.ink(&den);
                let stack = kind == "noBar";
                let num_shift = csz * if display { 0.757 } else if stack { 0.459 } else { 0.586 };
                let den_shift = csz * if display { 0.669 } else if stack { 0.376 } else { 0.503 };
                let num_y = -num_shift.max(f_axis + bar / 2.0 + gap + num_desc);
                let den_y = den_shift.max(-f_axis + bar / 2.0 + gap + den_asc);
                b.asc = -num_y + num_asc + csz * 0.17;
                b.desc = den_y + den_desc;
                let (nw, dw) = (num.w, den.w);
                b.add(num, (w - nw) / 2.0, num_y);
                b.add(den, (w - dw) / 2.0, den_y);
                if kind != "noBar" {
                    b.parts.push((0.0, -f_axis - bar / 2.0, Piece::Rule(w, bar)));
                }
                b
            }
            "m:sSup" | "m:sSub" | "m:sSubSup" | "m:sPre" => self.scripts(n, size, script),
            "m:rad" => {
                let hide = n.child("m:radPr").and_then(|p| p.val("m:degHide")).is_some_and(|v| v == "1" || v == "on" || v == "true");
                let csz = self.ctrl_size(n, "m:radPr", size);
                let deg = if hide { MathBox::default() } else { self.sub(n, "m:deg", math_scripts::size(self.base.size, 2)) };
                let e = self.cramped_sub(n, "m:e", size);
                let mut b = self.radical(e, deg, csz, size < self.base.size);
                b.after_root = n.child("m:e").is_some_and(|e| e.children.iter().any(|c| c.name == "m:f"));
                b
            }
            "m:nary" => {
                let pr = n.child("m:naryPr");
                let chr = pr.and_then(|p| p.val("m:chr")).unwrap_or("∫").to_owned();
                let integral = matches!(chr.as_str(), "∫" | "∬" | "∭" | "∮" | "∯" | "∰");
                // In a line of text, a fraction or a script Word sets a small operator with its limits
                // beside it, whatever `m:limLoc` says.
                let compact = self.inline || self.nested || size < self.base.size;
                let lim_loc = if compact { "subSup" } else { pr.and_then(|p| p.val("m:limLoc")).unwrap_or(if integral { "subSup" } else { "undOvr" }) };
                let hide_sub = pr.and_then(|p| p.val("m:subHide")).is_some_and(|v| v == "1" || v == "on");
                let hide_sup = pr.and_then(|p| p.val("m:supHide")).is_some_and(|v| v == "1" || v == "on");
                let grow = pr.and_then(|p| p.val("m:grow")).is_some_and(|v| matches!(v, "1" | "on" | "true"));
                let sub = if hide_sub { MathBox::default() } else { self.sub(n, "m:sub", script) };
                let sup = if hide_sup { MathBox::default() } else { self.sub(n, "m:sup", script) };
                let e = self.sub(n, "m:e", size);
                let sizes = operator_sizes(&chr);
                // It's as large as what it stands before asks for, if it grows: the first of the
                // sizes its font has that covers it, to a tenth, around the axis (measured in Word).
                let (e_asc, e_desc) = self.ink(&e);
                let need = if grow { (e_asc / size - AXIS).max(e_desc / size + AXIS) * 2.0 * 0.901 } else { 0.0 };
                let least = if compact { 0 } else { 2 };
                let last = sizes.len() - 1;
                let step = (least..last).find(|&i| sizes[i].asc + sizes[i].desc >= need).unwrap_or(last);
                let OperatorSize { asc: op_asc, desc: op_desc, sub_x, sup_x } = sizes[step];
                let (op_asc, op_desc) = (op_asc * size, op_desc * size);
                let (sub_x, sup_x) = (sub_x * size, sup_x * size);
                let mut st = self.style(size, false, false);
                let natural = self.text_ink(&chr, &st).map_or(size, |ink| (ink.y_max - ink.y_min).max(1.0));
                if step > 0 || chr == "∫" {
                    st = self.style(size * (op_asc + op_desc) / natural, false, false);
                }
                let raw_w = self.shaper.measure(&chr, &st).max(1.0);
                st.scale_x = (sup_x / raw_w).min(1.0);
                let oy = self.text_ink(&chr, &st).map_or(0.0, |ink| (ink.y_min + ink.y_max) * 0.5 - (op_asc - op_desc) * 0.5);
                let mut op = MathBox { w: sup_x, asc: op_asc, desc: op_desc, ..Default::default() };
                op.parts.push((0.0, 0.0, Piece::Text(chr.as_str().into(), st)));
                let empty_operand = !self.inline && e.w == 0.0 && (compact || lim_loc == "undOvr");
                let mut b = MathBox::default();
                if lim_loc == "undOvr" {
                    let (sup_asc, sup_desc) = self.ink(&sup);
                    let (sub_asc, sub_desc) = self.ink(&sub);
                    let w = op.w.max(sub.w).max(sup.w);
                    let (ow, sw, uw) = (op.w, sub.w, sup.w);
                    b.w = w;
                    let sup_y = -(op_asc + size * 0.232 + sup_desc);
                    let sub_y = op_desc + (size * 0.62).max(sub_asc + size * 0.08);
                    b.asc = if sup.w > 0.0 {
                        -sup_y + sup_asc + size * 0.12
                    } else {
                        op_asc + size * 0.15
                    };
                    b.desc = if sub.w > 0.0 {
                        sub_y + sub_desc
                    } else {
                        op_desc
                    };
                    if empty_operand {
                        // Word at 12 pt: hiding the empty upper slot moves the baseline
                        // from 26.18 to 16.70 pt below the line top.
                        if sup.w == 0.0 && !hide_sup {
                            b.asc += size * 9.48 / 12.0;
                        }
                        if sub.w == 0.0 && !hide_sub {
                            b.desc += size * 9.48 / 12.0;
                        }
                    }
                    b.add(op, (w - ow) / 2.0, oy);
                    if !sup.parts.is_empty() {
                        b.add(sup, (w - uw) / 2.0, sup_y);
                    }
                    if !sub.parts.is_empty() {
                        b.add(sub, (w - sw) / 2.0, sub_y);
                    }
                } else {
                    // Limits beside it hang from its top and bottom, a small sum's from its line.
                    let (sup_asc, sup_desc) = self.ink(&sup);
                    let (sub_asc, sub_desc) = self.ink(&sub);
                    let slot = |b: &MathBox, hidden: bool, room: f32| match b.w > 0.0 {
                        true => b.w,
                        false if hidden || self.inline => 0.0,
                        false => size * room,
                    };
                    let (up, down) = if step == 0 && !integral { part_scripts(size * 0.366, size * 0.204, sup_desc, sub_asc, size) } else { (op_asc - size * 0.23, op_desc + size * 0.16) };
                    b.w = op.w.max(sup_x + slot(&sup, hide_sup, 0.63)).max(sub_x + slot(&sub, hide_sub, 0.55));
                    let sup_asc = if sup.w > 0.0 { sup_asc } else { size * 0.5 };
                    b.asc = (size * LINE.0).max(op_asc + size * INK_TOP).max(if hide_sup { 0.0 } else { up + sup_asc + size * INK_TOP });
                    b.desc = (size * LINE.1).max(op_desc).max(if hide_sub { 0.0 } else { down + sub_desc });
                    b.add(op, 0.0, oy);
                    b.add(sup, sup_x, -up);
                    b.add(sub, sub_x, down);
                }
                // The sum and empty operand together span 28.94 pt at 12 pt.
                let e_gap = if empty_operand {
                    size * (28.94 - 15.9) / 12.0
                } else if !compact && lim_loc == "subSup" && !(hide_sup && hide_sub) {
                    size * 0.01
                } else {
                    size / 6.0
                };
                let corr = e.corr;
                b.push_right(e, e_gap);
                // (What follows it decides whether its last letter's correction counts.)
                (b.w, b.corr) = (b.w - corr, corr);
                b
            }
            "m:d" => {
                let pr = n.child("m:dPr");
                let beg = pr.and_then(|p| p.val("m:begChr")).unwrap_or("(").to_owned();
                let end = pr.and_then(|p| p.val("m:endChr")).unwrap_or(")").to_owned();
                let sep = pr.and_then(|p| p.val("m:sepChr")).unwrap_or("|").to_owned();
                let mut inner = MathBox { asc: size * 0.7, desc: size * 0.2, ..Default::default() };
                let args: Vec<&Node> = n.children.iter().filter(|c| c.name == "m:e").collect();
                let kind = sep.chars().next().map_or(Class::Edge, class);
                let mut seps = Vec::new();
                // Several arguments have their fractions as compact as within another, and are as
                // far from the signs between them as in a row (measured in Word).
                let nested = self.nested;
                self.nested |= args.len() > 1;
                for (i, e) in args.iter().enumerate() {
                    if i > 0 {
                        inner.w += std::mem::take(&mut inner.corr) + space(last_class(&args[i - 1].children), kind) * size;
                        seps.push(inner.w);
                        inner.w += match fence(&sep, 0.0).1 {
                            Some(w) => w * size,
                            None if sep.is_empty() => 0.0,
                            None => self.text(&sep, size, false, false).w,
                        } + space(kind, first_class(&e.children)) * size;
                    }
                    let mut b = self.row(e, size);
                    if e.children.is_empty() {
                        // The box to fill in keeps its room though it isn't printed (measured in Word).
                        b.w = size * 0.92;
                    }
                    inner.push_right(b, 0.0);
                }
                self.nested = nested;
                // Fence height follows the enclosed ink around the math axis, independently
                // of the extra ascent and descent the equation reserves on the paragraph line.
                let (ink_asc, ink_desc) = self.ink(&inner);
                let size = self.ctrl_size(n, "m:dPr", size);
                let axis = size * 0.286;
                // (They needn't reach all of it: all but 0.39 em or 0.82 of it does; measured in Word.)
                let reach = (ink_asc - axis).max(ink_desc + axis) * 2.0 / size;
                let need = (reach - 0.39).max(reach * 0.82);
                let line_ascent = inner.asc.min(ink_asc + size * INK_TOP);
                let grow = !pr.and_then(|p| p.val("m:grow")).is_some_and(|v| matches!(v, "0" | "off" | "false"));
                let mut b = MathBox::default();
                let delim = |cx: &mut MathCx, c: &str, b: &mut MathBox| {
                    if c.is_empty() {
                        return;
                    }
                    let c = match c {
                        "\u{3008}" => "⟨",
                        "\u{3009}" => "⟩",
                        c => c,
                    };
                    let (h, w) = fence(c, need);
                    let half = h * size / 2.0;
                    if grow && h > 1.1
                        && let Some(w) = w
                        && let Some(outlines) = math_fences::outlines(c, h, w)
                    {
                        for mut points in outlines {
                            points.iter_mut().for_each(|p| *p = [p[0] * size, p[1] * size - axis]);
                            b.parts.push((b.w, 0.0, Piece::Fill(points)));
                        }
                        b.w += w * size;
                        b.asc = b.asc.max(axis + half + size * INK_TOP).max(line_ascent);
                        b.desc = b.desc.max(half - axis);
                        return;
                    }
                    let grown = grow && half > size * 0.55;
                    let mut d = cx.text(c, size, false, false);
                    if grown {
                        let (asc, desc) = cx.ink(&d);
                        d = cx.text(c, size * 2.0 * half / (asc + desc).max(size * 0.5), false, false);
                    }
                    let dy = match &d.parts[0].2 {
                        Piece::Text(text, style) => cx.text_ink(text, style)
                            .map_or(0.0, |ink| (ink.y_min + ink.y_max) / 2.0 - axis),
                        _ => 0.0,
                    };
                    let (asc, desc) = if grown { (d.asc - dy, d.desc + dy) } else { (size * LINE.0, size * LINE.1) };
                    let (h, w) = fence(c, if grow { need } else { 0.0 });
                    // It stands where Word's does in its room.
                    let middle = match (w.and_then(|w| math_fences::outlines(c, h, w)), &d.parts[0].2) {
                        (Some(outlines), Piece::Text(text, style)) => {
                            let xs = || outlines.iter().flatten().map(|p| p[0]);
                            let (left, right) = (xs().fold(f32::MAX, f32::min), xs().fold(0.0, f32::max));
                            cx.text_ink(text, style).map(|ink| (left + right) / 2.0 * size - (ink.x_min + ink.x_max) / 2.0)
                        }
                        _ => None,
                    };
                    let w = w.map_or(d.w, |w| w * size);
                    let x = b.w + middle.unwrap_or((w - d.w) / 2.0);
                    b.w += w;
                    b.asc = b.asc.max(asc);
                    b.desc = b.desc.max(desc);
                    b.add(d, x, dy);
                };
                delim(self, &beg, &mut b);
                for x in seps {
                    let mut s = MathBox::default();
                    if fences(&sep).is_some() {
                        delim(self, &sep, &mut s);
                    } else if !sep.is_empty() {
                        s = self.text(&sep, size, false, false);
                    }
                    (inner.asc, inner.desc) = (inner.asc.max(s.asc), inner.desc.max(s.desc));
                    inner.add(s, x, 0.0);
                }
                let corr = inner.corr;
                b.push_right(inner, 0.0);
                (b.w, b.corr) = (b.w + corr, 0.0);
                delim(self, &end, &mut b);
                b.tall = grow && fence(if beg.is_empty() { &end } else { &beg }, need).0 > 1.3;
                b
            }
            "m:func" => {
                let mut b = MathBox::default();
                if let Some(f) = n.child("m:fName") {
                    // Function names are upright.
                    let name = f.all_text();
                    let color = f.children.iter().find_map(|r| Rgb::from_hex(r.child("w:rPr")?.wval("w:color")?)).unwrap_or(self.ink);
                    let around = std::mem::replace(&mut self.base.color, color);
                    let fb = if f.children.iter().all(|c| c.name == "m:r") { self.text(&name, size, false, false) } else { self.row(f, size) };
                    self.base.color = around;
                    b.push_right(fb, 0.0);
                }
                let e = self.inside(n, "m:e", size);
                b.push_right(e, size * 0.17);
                b
            }
            "m:acc" => {
                let chr = n.child("m:accPr").and_then(|p| p.val("m:chr")).unwrap_or("\u{302}").to_owned();
                let e = self.sub(n, "m:e", size);
                self.accent(e, &chr, size)
            }
            "m:bar" => {
                let top = n.child("m:barPr").and_then(|p| p.val("m:pos")).is_some_and(|v| v == "top");
                let mut b = self.inside(n, "m:e", size);
                let (asc, desc) = self.ink(&b);
                let (gap, lw) = (size * BAR.0, size * BAR.1);
                if top {
                    b.parts.push((0.0, -asc - gap - lw, Piece::Rule(b.w, lw)));
                    b.keep(-asc - gap - lw * 2.0, lw);
                    b.asc = b.asc.max(asc + gap + lw * 2.0);
                } else {
                    b.parts.push((0.0, desc + gap, Piece::Rule(b.w, lw)));
                    b.keep(desc + gap + lw, lw);
                    b.desc = b.desc.max(desc + gap + lw * 2.0);
                }
                b
            }
            "m:limLow" | "m:limUpp" => {
                let pr_name = if n.name == "m:limLow" { "m:limLowPr" } else { "m:limUppPr" };
                let csz = self.ctrl_size(n, pr_name, size);
                let e = self.sub(n, "m:e", size);
                let lim = self.sub(n, "m:lim", script);
                let (e_asc, e_desc) = self.ink(&e);
                let (lim_asc, lim_desc) = self.ink(&lim);
                let w = e.w.max(lim.w);
                let (ew, lw) = (e.w, lim.w);
                let mut b = MathBox { w, asc: e.asc, desc: e.desc, ..Default::default() };
                if n.name == "m:limLow" {
                    let y = e_desc + (csz * 0.605).max(lim_asc + csz * 0.08);
                    b.desc = b.desc.max(y + lim_desc);
                    b.add(lim, (w - lw) / 2.0, y);
                } else {
                    let y = -(e_asc + csz * 0.232 + lim_desc);
                    b.asc = b.asc.max(-y + lim_asc + csz * 0.16);
                    b.add(lim, (w - lw) / 2.0, y);
                }
                b.add(e, (w - ew) / 2.0, 0.0);
                b
            }
            "m:groupChr" => self.group_chr(n, size, script, axis),
            "m:m" => {
                let csz = self.ctrl_size(n, "m:mPr", size);
                let rows: Vec<Vec<MathBox>> = n.children.iter().filter(|c| c.name == "m:mr").map(|r| r.children.iter().filter(|c| c.name == "m:e").map(|e| {
                    let b = self.row(e, size);
                    MathBox { w: b.w + b.corr, corr: 0.0, ..b }
                }).collect()).collect();
                self.grid(rows, csz)
            }
            "m:eqArr" => {
                let csz = self.ctrl_size(n, "m:eqArrPr", size);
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
                    self.grid_aligned(rows, csz)
                } else {
                    self.grid(rows, csz)
                }
            }
            "m:box" => self.inside(n, "m:e", size),
            "m:borderBox" => {
                let pr = n.child("m:borderBoxPr");
                let flag = |k: &str| pr.and_then(|p| p.val(k)).is_some_and(|v| v == "1" || v == "on" || v == "true");
                let e = self.inside(n, "m:e", size);
                let lw = (size * BAR.1).max(0.5);
                // (A side without a line has no room for one. The lines are inside the box, whose
                // upright ones go as far as the others; measured in Word.)
                let pad = |hidden: &str| if flag(hidden) { 0.0 } else { size * 0.235 };
                let (left, right) = (pad("m:hideLeft"), pad("m:hideRight"));
                let (asc, desc) = self.ink(&e);
                let room = |hidden: &str| if flag(hidden) { 0.0 } else { size * (BAR.0 - 0.015) + lw };
                let (asc, desc) = (asc + room("m:hideTop"), desc + room("m:hideBot"));
                let w = e.w + left + right;
                let mut b = MathBox { w, asc: e.asc.max(asc + size * INK_TOP), desc: e.desc.max(desc), ..Default::default() };
                b.add(e, left, 0.0);
                let mut rule = |hidden: bool, x: f32, y: f32, w: f32, h: f32| if !hidden {
                    b.parts.push((x, y, Piece::Rule(w, h)));
                };
                rule(flag("m:hideTop"), 0.0, -asc, w, lw);
                rule(flag("m:hideBot"), 0.0, desc - lw, w, lw);
                rule(flag("m:hideLeft"), 0.0, -asc, lw, asc + desc);
                rule(flag("m:hideRight"), w - lw, -asc, lw, asc + desc);
                rule(!flag("m:strikeH"), 0.0, (desc - asc - lw) / 2.0, w, lw);
                rule(!flag("m:strikeV"), (w - lw) / 2.0, -asc, lw, asc + desc);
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
                    ..Default::default()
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

    /// `b` under accent `chr`: over its letter's accent point or its middle, raised by what it is
    /// taller than 0.475 em, and as wide as the font's widest form that fits (measured in Word).
    fn accent(&mut self, mut b: MathBox, chr: &str, size: f32) -> MathBox {
        // Letters lose their dot.
        for (_, _, piece) in &mut b.parts {
            if let Piece::Text(text, _) = piece
                && let Some(dotless) = match &**text {
                    "i" => Some("ı"),
                    "j" => Some("ȷ"),
                    "𝑖" => Some("𝚤"),
                    "𝑗" => Some("𝚥"),
                    _ => None,
                }
            {
                *text = dotless.into();
            }
        }
        let (asc, _) = self.ink(&b);
        let raise = (asc - size * 0.475).max(0.0);
        let at = b.accent.unwrap_or(b.w / 2.0);
        (b.accent, b.corr, b.letter) = (Some(at), 0.0, false);
        let half = at.min(b.w - at).max(0.0);
        let fits = |w: f32| size * w <= half * 2.0;
        // Its ink: how far up it begins, its height, its widths and how far off the point it is.
        let (low, high, widths, off): (f32, f32, &[f32], f32) = match chr {
            "\u{301}" => (0.522, 0.182, &[0.187], 0.0),
            "\u{300}" => (0.522, 0.182, &[0.187], -0.004),
            "\u{302}" => (0.522, 0.182, &[0.28, 0.406, 0.555, 0.945, 1.806], -0.012),
            "\u{30C}" => (0.529, 0.182, &[0.28, 0.406, 0.555, 0.945, 1.806], -0.012),
            "\u{306}" => (0.529, 0.145, &[0.295, 0.391, 0.555, 0.945, 1.807], -0.012),
            "\u{303}" => (0.551, 0.116, &[0.323, 0.391, 0.567, 0.942, 1.804], -0.012),
            "\u{30A}" => (0.523, 0.196, &[0.221], -0.014),
            "\u{307}" => (0.564, 0.115, &[0.109], -0.015),
            "\u{308}" => (0.564, 0.115, &[0.313], -0.015),
            "\u{20DB}" => (0.588, 0.116, &[0.517], -0.01),
            "\u{304}" => (0.58, 0.061, &[0.258], -0.014),
            "\u{305}" => (0.584, 0.052, &[0.362, 0.43, 0.567], -0.012),
            "\u{33F}" => (0.569, 0.173, &[0.362, 0.43, 0.567], -0.012),
            "\u{20D6}" | "\u{20D7}" | "\u{20D0}" | "\u{20D1}" => (0.547, 0.24, &[0.368], if matches!(chr, "\u{20D6}" | "\u{20D0}") { -0.03 } else { 0.005 }),
            "\u{20E1}" => (0.547, 0.24, &[0.62], -0.014),
            "⏞" | "⏜" | "⎴" | "⏟" | "⏝" | "⎵" => (0.522, 0.312, &[0.617, 0.994, 1.465], -0.01),
            // Others are ordinary letters set over it on its line.
            _ => {
                let mark = self.text(chr, size, false, false);
                let x = at - mark.w / 2.0;
                b.asc = b.asc.max(raise + mark.asc);
                b.add(mark, x, -raise);
                return b;
            }
        };
        let w = size * widths.iter().rev().copied().find(|w| fits(w + 0.013)).unwrap_or(widths[0]);
        // Lines, arrows and braces are put together at any width beyond.
        let whole = match chr {
            "\u{305}" | "\u{33F}" => fits(0.95),
            "\u{20D6}" | "\u{20D7}" | "\u{20D0}" | "\u{20D1}" => fits(0.5),
            "\u{20E1}" => fits(0.75),
            "⏞" | "⏜" | "⎴" | "⏟" | "⏝" | "⎵" => fits(2.0),
            _ => false,
        };
        let (x, w) = if whole { (at - half, half * 2.0) } else { (at + size * off - w / 2.0, w) };
        let (top, height) = (-raise - size * (low + high), size * high);
        let line = size * 0.046;
        let mut stroke = |points: &[[f32; 2]]| b.parts.push((x, top, Piece::Line(points.to_vec(), line)));
        match chr {
            "\u{304}" | "\u{305}" => b.parts.push((x, top, Piece::Rule(w, height))),
            "\u{33F}" => {
                b.parts.push((x, top, Piece::Rule(w, size * 0.052)));
                b.parts.push((x, top + height - size * 0.052, Piece::Rule(w, size * 0.052)));
            }
            "\u{20D6}" | "\u{20D7}" | "\u{20D0}" | "\u{20D1}" | "\u{20E1}" => {
                let (mid, end, wing) = (height / 2.0, line * 0.7, [size * 0.125, line * 0.35]);
                stroke(&[[0.0, mid], [w, mid]]);
                if chr != "\u{20D6}" && chr != "\u{20D0}" {
                    let below = if chr == "\u{20D1}" { [w - end, mid] } else { [w - wing[0], height - wing[1]] };
                    stroke(&[[w - wing[0], wing[1]], [w - end, mid], below]);
                }
                if chr != "\u{20D7}" && chr != "\u{20D1}" {
                    let below = if chr == "\u{20D0}" { [end, mid] } else { [wing[0], height - wing[1]] };
                    stroke(&[[wing[0], wing[1]], [end, mid], below]);
                }
            }
            "⏞" | "⏜" | "⎴" | "⏟" | "⏝" | "⎵" => {
                if let Some((g, _)) = stretchy_group_chr(chr, w, size, true) {
                    let dx = (w - g.w) / 2.0;
                    b.add(g, x + dx, top);
                }
            }
            // The stand-in's mark, put where Word's is and as wide.
            _ => {
                let mut st = self.style(size, false, false);
                if let Some(ink) = self.text_ink(chr, &st) {
                    st.scale_x *= w / (ink.x_max - ink.x_min).max(size * 0.01);
                    let left = ink.x_min * st.scale_x;
                    b.parts.push((x - left, ink.y_min - raise - size * low, Piece::Text(chr.into(), st)));
                }
            }
        }
        b.keep(top, height);
        b.asc = b.asc.max(-top);
        b
    }

    /// Horizontal grouping character (`m:groupChr`: overbrace, underbrace, brackets, arrows).
    ///
    /// `m:pos` defaults to `"bot"` and `m:vertJc` defaults to `"top"`. When `pos != vertJc`
    /// (the standard overbrace/underbrace), `m:e` sits on the main baseline at full size and the
    /// character stretches across it above/below with a 0.08 em gap. When `pos == vertJc`, the
    /// character sits on the main line and `m:e` is set at script size on the opposite side.
    fn group_chr(&mut self, n: &Node, size: f32, script: f32, axis: f32) -> MathBox {
        let pr = n.child("m:groupChrPr");
        let chr = pr.and_then(|p| p.val("m:chr")).unwrap_or("⏟").to_owned();
        let pos_top = pr.and_then(|p| p.val("m:pos")).is_some_and(|v| v == "top");
        let vjc_top = !pr.and_then(|p| p.val("m:vertJc")).is_some_and(|v| v == "bot");
        let chr_size = self.ctrl_size(n, "m:groupChrPr", size);
        let chr_on_line = pos_top == vjc_top;
        let e = self.sub(n, "m:e", if chr_on_line { script } else { size });
        let (e_asc, e_desc) = self.ink(&e);
        let gap = chr_size * 0.08;

        // Build the grouping character box with its top ink at y = 0 and bottom ink at y = h.
        let (g, g_h, centered_on_axis) = if let Some((gb, is_arrow)) = stretchy_group_chr(&chr, e.w, chr_size, pos_top) {
            let h = gb.desc;
            (gb, h, is_arrow)
        } else {
            let raw = self.text(&chr, chr_size, false, false);
            let (ga, gd) = self.ink(&raw);
            let h = (ga + gd).max(chr_size * 0.25);
            let mut gb = MathBox { w: raw.w, asc: 0.0, desc: h, ..Default::default() };
            gb.add(raw, 0.0, ga);
            (gb, h, false)
        };

        let w = e.w.max(g.w);
        let (ew, gw) = (e.w, g.w);
        let mut b = MathBox { w, asc: e.asc.max(size * 0.7), desc: e.desc.max(size * 0.2), ..Default::default() };
        if chr_on_line {
            let chr_top = if centered_on_axis {
                -axis - g_h * 0.5
            } else if pos_top {
                -chr_size * 0.52 - g_h
            } else {
                chr_size * 0.20
            };
            let e_y = if pos_top {
                (chr_size * 0.60).max(chr_top + g_h + gap + e_asc)
            } else {
                -(chr_size * 0.76).max(-chr_top + gap + e_desc)
            };
            b.asc = b.asc.max(-chr_top + chr_size * 0.11).max(-e_y + e_asc + chr_size * 0.11);
            b.desc = b.desc.max(chr_top + g_h + chr_size * 0.05).max(e_y + e_desc);
            b.add(g, (w - gw) / 2.0, chr_top);
            b.add(e, (w - ew) / 2.0, e_y);
        } else if pos_top {
            let chr_top = -(e_asc + gap + g_h);
            b.asc = b.asc.max(-chr_top + chr_size * 0.11);
            b.add(g, (w - gw) / 2.0, chr_top);
            b.add(e, (w - ew) / 2.0, 0.0);
        } else {
            let chr_top = (e_desc + gap).max(chr_size * 0.17);
            b.desc = b.desc.max(chr_top + g_h + chr_size * 0.05);
            b.add(g, (w - gw) / 2.0, chr_top);
            b.add(e, (w - ew) / 2.0, 0.0);
        }
        b
    }

    /// The baselines of rows of cells, from the first's, and the room above the first and below the
    /// last.
    fn row_bases(&mut self, rows: &[Vec<MathBox>], size: f32) -> (Vec<f32>, f32, f32) {
        let inks: Vec<(f32, f32)> = rows
            .iter()
            .map(|row| {
                let mut ia = 0.0f32;
                let mut id = 0.0f32;
                for c in row {
                    let (a, d) = self.ink(c);
                    ia = ia.max(a);
                    id = id.max(d);
                }
                (ia, id)
            })
            .collect();
        // Consecutive baselines sit at least 1.167 em apart (12.84 pt at 11 pt, 14.00 pt at 12 pt,
        // 16.34 pt at 14 pt, 23.34 pt at 20 pt, measured in Word) and clear adjacent rows' ink by
        // 0.33 em.
        let mut bases = Vec::with_capacity(rows.len());
        let mut cur = 0.0f32;
        for i in 0..rows.len() {
            if i > 0 {
                cur += (size * 1.167).max(inks[i - 1].1 + inks[i].0 + size * 0.33);
            }
            bases.push(cur);
        }
        let first_top = inks.first().map_or(0.0, |i| i.0) + size * INK_TOP;
        let last_bot = inks.last().map_or(0.0, |i| i.1);
        (bases, first_top, last_bot)
    }

    /// Rows of cells (matrices, equation arrays), centred on the math axis.
    fn grid(&mut self, rows: Vec<Vec<MathBox>>, size: f32) -> MathBox {
        let ncols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let mut col_w = vec![0.0f32; ncols];
        for r in &rows {
            for (i, c) in r.iter().enumerate() {
                col_w[i] = col_w[i].max(c.w);
            }
        }
        // Matrix columns sit an em apart (measured in Word from 8 to 28 pt).
        let col_gap = size;
        let (bases, mut first_top, mut last_bot) = self.row_bases(&rows, size);
        let span = bases.last().copied().unwrap_or(0.0);
        let y0 = centred(first_top, span, last_bot, size);
        let w = col_w.iter().sum::<f32>() + col_gap * ncols.saturating_sub(1) as f32;
        let mut b = MathBox { w, asc: -y0 + first_top, desc: y0 + span + last_bot, ..Default::default() };
        if rows.len() == 1 {
            // Single-row matrix/eqArr sits on the paragraph baseline without vertical shift, in the
            // middle of the line it's at least as tall as (measured in Word).
            let extra = (size * (LINE.0 + LINE.1) - first_top - last_bot).max(0.0) / 2.0;
            first_top += extra;
            last_bot += extra;
            (b.asc, b.desc) = (first_top, last_bot);
            let mut x = 0.0;
            for (i, c) in rows.into_iter().next().unwrap().into_iter().enumerate() {
                let dx = (col_w[i] - c.w) / 2.0;
                b.add(c, x + dx, 0.0);
                x += col_w[i] + col_gap;
            }
            return b;
        }
        for (r, base) in rows.into_iter().zip(bases) {
            let mut x = 0.0;
            for (i, c) in r.into_iter().enumerate() {
                let dx = (col_w[i] - c.w) / 2.0;
                b.add(c, x + dx, y0 + base);
                x += col_w[i] + col_gap;
            }
        }
        b
    }

    /// Splits an `m:eqArr` row at `&` alignment markers in its runs into alignment columns.
    fn eq_arr_row(&mut self, e: &Node, size: f32) -> Vec<MathBox> {
        let mut cols = vec![MathBox::default()];
        let around = (std::mem::take(&mut self.prev), self.next);
        let color = std::mem::replace(&mut self.base.color, self.ink);
        for (k, c) in e.children.iter().enumerate().filter(|(_, c)| c.is_content()) {
            let after = first_class(&e.children[k + 1..]);
            if c.name == "m:r" {
                let text = c.run_text();
                let segments: Vec<&str> = text.split('&').collect();
                for (i, segment) in segments.iter().enumerate() {
                    if i > 0 {
                        cols.push(MathBox::default());
                    }
                    if !segment.is_empty() {
                        self.next = segments[i + 1..].iter().flat_map(|s| s.chars()).find(|c| !c.is_whitespace()).map_or(after, class);
                        let b = self.run_segment(c, segment);
                        cols.last_mut().unwrap().push_right(b, 0.0);
                    }
                }
            } else {
                self.next = after;
                let mut b = MathBox::default();
                self.structure(c, size, &mut b);
                cols.last_mut().unwrap().push_right(b, 0.0);
            }
        }
        (self.prev, self.next) = around;
        self.base.color = color;
        for b in &mut cols {
            b.w += std::mem::take(&mut b.corr);
        }
        cols
    }

    /// Equation array with `&` alignment points: even columns right-aligned, odd columns left-aligned.
    /// Rows without one are centred (measured in Word).
    fn grid_aligned(&mut self, rows: Vec<Vec<MathBox>>, size: f32) -> MathBox {
        let ncols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let mut col_w = vec![0.0f32; ncols];
        for r in rows.iter().filter(|r| r.len() > 1) {
            for (i, c) in r.iter().enumerate() {
                col_w[i] = col_w[i].max(c.w);
            }
        }
        let (bases, first_top, last_bot) = self.row_bases(&rows, size);
        let span = bases.last().copied().unwrap_or(0.0);
        let y0 = centred(first_top, span, last_bot, size);
        let aligned = col_w.iter().sum::<f32>();
        let w = rows.iter().filter(|r| r.len() == 1).map(|r| r[0].w).fold(aligned, f32::max);
        let mut b = MathBox { w, asc: first_top - y0, desc: y0 + span + last_bot, ..Default::default() };
        for (r, base) in rows.into_iter().zip(bases) {
            let base = y0 + base;
            let mut x = (w - if r.len() == 1 { r[0].w } else { aligned }) / 2.0;
            let alone = r.len() == 1;
            for (i, c) in r.into_iter().enumerate() {
                let dx = if i % 2 == 0 && !alone { col_w[i] - c.w } else { 0.0 };
                b.add(c, x + dx, base);
                x += col_w[i];
            }
        }
        b
    }
}

/// The first baseline of rows whose ink is centred on the math axis (measured in Word): `top` and
/// `bottom` are the room above the first row and below the last (see [`MathCx::row_bases`]).
fn centred(top: f32, span: f32, bottom: f32, size: f32) -> f32 {
    let ink = top - size * INK_TOP;
    ink - (ink + span + bottom) / 2.0 - size * 0.286
}

/// Appends points along a quadratic Bezier curve (skipping `t = 0` when continuing a path).
fn push_quad(pts: &mut Vec<[f32; 2]>, p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], steps: usize) {
    let start = usize::from(!pts.is_empty());
    for i in start..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        pts.push([
            u * u * p0[0] + 2.0 * u * t * p1[0] + t * t * p2[0],
            u * u * p0[1] + 2.0 * u * t * p1[1] + t * t * p2[1],
        ]);
    }
}

/// Crisp vector horizontal grouping characters for `m:groupChr` (`⏞ ⏟ ⎴ ⎵ ⏜ ⏝ ⏠ ⏡ → ← ↔ ⇒ ⇐ ⇔`).
/// Returns `(box, is_arrow)` with top ink at `y = 0` and bottom ink at `y = box.desc`.
fn stretchy_group_chr(ch: &str, target_w: f32, size: f32, top: bool) -> Option<(MathBox, bool)> {
    let lw = (size * 0.055).max(0.6);
    let half = lw * 0.5;
    let is_arrow = matches!(ch, "→" | "←" | "↔" | "⇒" | "⇐" | "⇔");
    let min_w = size * if is_arrow { 0.72 } else { 0.60 };
    let w = target_w.max(min_w);
    let x0 = half;
    let x1 = (w - half).max(x0 + 1.0);
    let xm = (x0 + x1) * 0.5;
    let mut parts = Vec::new();
    let h = match ch {
        "⏞" | "⏟" | "︷" | "︸" => {
            let h = size * 0.31;
            let y_tip = half;
            let y_end = h - half;
            let y_arm = y_tip + (y_end - y_tip) * 0.44;
            let r = (h * 0.72).min((x1 - x0) * 0.24);
            let mut pts = Vec::with_capacity(20);
            push_quad(&mut pts, [x0, y_end], [x0 + r * 0.15, y_arm], [x0 + r, y_arm], 4);
            push_quad(&mut pts, [xm - r, y_arm], [xm - r * 0.15, y_arm], [xm, y_tip], 4);
            push_quad(&mut pts, [xm, y_tip], [xm + r * 0.15, y_arm], [xm + r, y_arm], 4);
            push_quad(&mut pts, [x1 - r, y_arm], [x1 - r * 0.15, y_arm], [x1, y_end], 4);
            if !top {
                for p in &mut pts {
                    p[1] = h - p[1];
                }
            }
            parts.push((0.0, 0.0, Piece::Line(pts, lw)));
            h
        }
        "⎴" | "⎵" => {
            let h = size * 0.20;
            let (y_arm, y_end) = if top { (half, h - half) } else { (h - half, half) };
            parts.push((0.0, 0.0, Piece::Line(vec![[x0, y_end], [x0, y_arm], [x1, y_arm], [x1, y_end]], lw)));
            h
        }
        "⏜" | "⏝" | "︵" | "︶" => {
            let h = size * 0.22;
            let (y_arm, y_end) = if top { (half, h - half) } else { (h - half, half) };
            let r = (h * 1.4).min((x1 - x0) * 0.45);
            let mut pts = Vec::with_capacity(12);
            push_quad(&mut pts, [x0, y_end], [x0 + r * 0.25, y_arm], [x0 + r, y_arm], 4);
            push_quad(&mut pts, [x1 - r, y_arm], [x1 - r * 0.25, y_arm], [x1, y_end], 4);
            parts.push((0.0, 0.0, Piece::Line(pts, lw)));
            h
        }
        "⏠" | "⏡" | "︹" | "︺" => {
            let h = size * 0.22;
            let (y_arm, y_end) = if top { (half, h - half) } else { (h - half, half) };
            let r = (h * 0.9).min((x1 - x0) * 0.30);
            parts.push((0.0, 0.0, Piece::Line(vec![[x0, y_end], [x0 + r, y_arm], [x1 - r, y_arm], [x1, y_end]], lw)));
            h
        }
        "→" | "←" | "↔" => {
            let h = size * 0.38;
            let ym = h * 0.5;
            let head = (size * 0.28).min((x1 - x0) * 0.4);
            let left_head = matches!(ch, "←" | "↔");
            let right_head = matches!(ch, "→" | "↔");
            parts.push((0.0, 0.0, Piece::Line(vec![[x0, ym], [x1, ym]], lw)));
            if right_head {
                parts.push((0.0, 0.0, Piece::Line(vec![[x1 - head, half], [x1, ym], [x1 - head, h - half]], lw)));
            }
            if left_head {
                parts.push((0.0, 0.0, Piece::Line(vec![[x0 + head, half], [x0, ym], [x0 + head, h - half]], lw)));
            }
            h
        }
        "⇒" | "⇐" | "⇔" => {
            let h = size * 0.50;
            let ym = h * 0.5;
            let sep = size * 0.08;
            let head = (size * 0.32).min((x1 - x0) * 0.4);
            let left_head = matches!(ch, "⇐" | "⇔");
            let right_head = matches!(ch, "⇒" | "⇔");
            let sx0 = if left_head { x0 + head * 0.45 } else { x0 };
            let sx1 = if right_head { x1 - head * 0.45 } else { x1 };
            parts.push((0.0, 0.0, Piece::Line(vec![[sx0, ym - sep], [sx1, ym - sep]], lw)));
            parts.push((0.0, 0.0, Piece::Line(vec![[sx0, ym + sep], [sx1, ym + sep]], lw)));
            if right_head {
                parts.push((0.0, 0.0, Piece::Line(vec![[x1 - head, half], [x1, ym], [x1 - head, h - half]], lw)));
            }
            if left_head {
                parts.push((0.0, 0.0, Piece::Line(vec![[x0 + head, half], [x0, ym], [x0 + head, h - half]], lw)));
            }
            h
        }
        _ => return None,
    };
    Some((MathBox { w, asc: 0.0, desc: h, parts, display_align: None, ..Default::default() }, is_arrow))
}

/// The heights and widths Cambria Math's fence `ch` comes in, in ems.
fn fences(ch: &str) -> Option<&'static [(f32, f32)]> {
    Some(match ch {
        "(" | ")" => &[(0.927, 0.415), (1.208, 0.449), (1.65, 0.49), (1.976, 0.494), (2.55, 0.574), (2.956, 0.609), (3.717, 0.682), (4.336, 0.733)],
        "[" | "]" => &[(0.932, 0.35), (1.208, 0.356), (1.641, 0.365), (1.99, 0.379), (2.524, 0.384), (2.966, 0.399), (3.668, 0.408), (4.275, 0.421)],
        "{" | "}" => &[(0.932, 0.387), (1.203, 0.387), (1.639, 0.424), (1.994, 0.387), (2.531, 0.498), (2.971, 0.396), (3.685, 0.595), (4.297, 0.646)],
        "|" => &[(0.909, 0.316), (1.208, 0.316), (1.641, 0.321), (1.99, 0.323), (2.524, 0.329), (2.966, 0.332), (3.668, 0.34), (4.275, 0.346)],
        "‖" | "||" => &[(0.909, 0.528), (1.208, 0.528), (1.641, 0.636), (1.99, 0.552), (2.524, 0.6), (2.966, 0.576), (3.668, 0.624), (4.275, 0.66)],
        "⟨" | "⟩" => &[(0.914, 0.359), (1.197, 0.359), (1.933, 0.359), (2.905, 0.385), (4.209, 0.42)],
        "⌊" | "⌋" | "⌈" | "⌉" => &[(0.909, 0.35), (1.208, 0.356), (1.641, 0.365), (1.99, 0.379), (2.524, 0.384), (2.966, 0.421), (3.667, 0.408), (4.275, 0.421)],
        _ => return None,
    })
}

/// The height (ems) fence `ch` is drawn in to be at least `need` high, and its width.
fn fence(ch: &str, need: f32) -> (f32, Option<f32>) {
    let Some(sizes) = fences(ch) else { return (fence("[", need).0, None) };
    if let Some(&(height, width)) = sizes.iter().find(|s| s.0 >= need) {
        return (height, Some(width));
    }
    // Taller ones are put together, at least from their ends (measured in Word).
    let (least, width) = match ch {
        "(" | ")" => (5.547, 0.758),
        "{" | "}" => (5.208, 0.685),
        "‖" | "||" => (0.0, 0.66),
        "⟨" | "⟩" => return (sizes[sizes.len() - 1].0, Some(sizes[sizes.len() - 1].1)),
        _ => (0.0, sizes[0].1),
    };
    (need.max(least), Some(width))
}

/// The first math run, including one that inherits its size.
fn first_run(n: &Node) -> Option<&Node> {
    if n.name == "m:r" { Some(n) } else { n.children.iter().find_map(first_run) }
}

fn run_size(run: &Node) -> Option<f32> {
    let half_points = run.child("w:rPr")?.wval("w:sz")?.parse::<u16>().ok()?;
    (half_points > 0).then_some(f32::from(half_points) / 2.0)
}

/// Lays out an `m:oMath`/`m:oMathPara` element's XML at the text style `base`: displayed on a
/// line of its own, or in a line of text.
///
/// Displayed equations right after another are spaced as one (measured in Word): `around` are those
/// before and after it.
pub(crate) fn layout(shaper: &mut Shaper, xml: &str, base: &DrawStyle, displayed: bool, around: [Option<&str>; 2]) -> Option<MathBox> {
    let root = parse(xml)?;
    let [before, after] = around.map(|xml| xml.and_then(parse).filter(|n| n.name == "m:oMath" && root.name == "m:oMath"));
    let before = before.map_or(Class::Edge, |n| match n.children.iter().rfind(|c| c.is_content()) {
        // (A sum keeps its own room after it.)
        Some(c) if c.name == "m:nary" => Class::Edge,
        Some(c) if c.name == "m:d" && has_tall(c) => Class::Inner,
        _ => match last_class(&n.children) {
            Class::Sign => Class::Binary,
            class => class,
        },
    });
    let ends = (before, after.map_or(Class::Edge, |n| first_class(&n.children)));
    let family = shaper.fonts.resolve("Cambria Math");
    // Operator gaps throughout the equation use the first run’s size, even when it
    // inherits the paragraph size and later runs set their own (measured in Word).
    let para_size = base.size;
    let mut base = base.clone();
    if let Some(size) = first_run(&root).and_then(run_size) {
        base.size = size;
        base.line_size = size;
    }
    let size = base.size;
    let mut cx = MathCx { shaper, family, base: base.clone(), para_size, ink: base.color, inline: !displayed, cramped: false, prev: Class::Edge, next: Class::Edge, nested: false, level: 0, own_size: None, own: true, ends };
    let mut b = cx.node(&root, size);
    if let Some(extent) = cx.extent(&root, &b) {
        (b.asc, b.desc) = extent;
    }
    b.parts.retain(|(_, _, p)| !matches!(p, Piece::Rule(w, _) if *w == 0.0));
    let mut ink = b.parts.iter().find_map(|(_, _, p)| if let Piece::Text(_, st) = p { Some(st.color) } else { None }).unwrap_or(Rgb::BLACK);
    b.parts.retain(|(_, _, p)| !matches!(p, Piece::Ink(c) if std::mem::replace(&mut ink, *c) == *c));
    b.after += b.corr;
    if !displayed {
        b.w += b.corr;
    }
    if displayed {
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
        assert_eq!(math_alphabet("ςω∂ϖΓΩ", "i", None), "𝜍𝜔𝜕𝜛𝛤𝛺");
        assert_eq!(math_alphabet("ω5Ω", "bi", None), "𝝎𝟓𝜴");
        assert_eq!(math_alphabet("xR", "bi", None), "𝒙𝑹");
    }

    #[test]
    fn maps_omml_double_struck_with_unicode_holes() {
        assert_eq!(math_alphabet("RABCZ", "bi", Some("double-struck")), "ℝ𝔸𝔹ℂℤ");
    }
}

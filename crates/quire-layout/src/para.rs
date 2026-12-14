//! Breaking a shaped paragraph into lines at a column width: tab stops, indents, list labels,
//! alignment and justification, and Word's line-height rules.

use std::ops::Range;
use std::sync::Arc;

use quire_model::*;

use crate::shape::{Kind, ObjBox, Shaped};

/// Paragraph properties resolved to points.
#[derive(Clone, Debug, PartialEq)]
pub struct ParaGeom {
    pub align: Align,
    pub left: f32,
    pub right: f32,
    /// First-line indent (negative = hanging).
    pub first: f32,
    pub before: f32,
    pub after: f32,
    pub line: LineSpacing,
    pub contextual: bool,
    pub keep_next: bool,
    pub keep_lines: bool,
    pub page_break_before: bool,
    pub widow_control: bool,
    pub tabs: Arc<[TabStop]>,
    pub default_tab: f32,
    pub borders: Borders,
    pub shading: Option<Rgb>,
    pub style: Option<Arc<str>>,
    pub outline_level: Option<u8>,
}

impl ParaGeom {
    pub fn from_props(p: &ParaProps, default_tab: units::Twips) -> ParaGeom {
        use units::twips_to_pt as pt;
        ParaGeom {
            align: p.align.unwrap_or_default(),
            left: pt(p.indent_left.unwrap_or(0)),
            right: pt(p.indent_right.unwrap_or(0)),
            first: pt(p.indent_first.unwrap_or(0)),
            before: if p.before_auto == Some(true) { 14.0 } else { pt(p.space_before.unwrap_or(0)) },
            after: if p.after_auto == Some(true) { 14.0 } else { pt(p.space_after.unwrap_or(0)) },
            line: p.line.unwrap_or(LineSpacing::Multiple(1.0)),
            contextual: p.contextual_spacing.unwrap_or(false),
            keep_next: p.keep_next.unwrap_or(false),
            keep_lines: p.keep_lines.unwrap_or(false),
            page_break_before: p.page_break_before.unwrap_or(false),
            widow_control: p.widow_control.unwrap_or(true),
            tabs: p.tabs.clone().unwrap_or_else(|| Arc::from([])),
            default_tab: pt(if default_tab > 0 { default_tab } else { 720 }),
            borders: p.borders.unwrap_or_default(),
            shading: p.shading,
            style: p.style.clone(),
            outline_level: p.outline_level,
        }
    }
}

/// A list label to draw at the start of the first line.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: Arc<str>,
    pub style: crate::shape::DrawStyle,
    pub width: f32,
    pub align: Align,
    pub suffix: numbering::Suffix,
    /// Word ascent/descent of the label font.
    pub ascent: f32,
    pub descent: f32,
}

#[derive(Clone, Debug)]
pub struct LineBox {
    pub clusters: Range<u32>,
    /// Byte range of the paragraph this line covers.
    pub bytes: Range<u32>,
    /// Top of the line relative to the paragraph's first line top.
    pub top: f32,
    pub height: f32,
    /// Baseline offset from the line top.
    pub baseline: f32,
    pub ascent: f32,
    pub descent: f32,
    /// x of the line's first content (after indent/label), relative to the column.
    pub left: f32,
    /// x after the last non-space content.
    pub right: f32,
    pub page_break_after: bool,
    pub column_break_after: bool,
}

/// A run of same-styled clusters drawn as one text element.
#[derive(Clone, Debug)]
pub struct Frag {
    pub line: u32,
    pub bytes: Range<u32>,
    pub x: f32,
    pub w: f32,
    pub style: u16,
}

/// An object placed on a line.
#[derive(Clone, Debug)]
pub struct ObjPlace {
    pub line: u32,
    pub index: u16,
    pub x: f32,
    pub w: f32,
}

#[derive(Debug)]
pub struct ParaLayout {
    pub shaped: Arc<Shaped>,
    pub geom: ParaGeom,
    /// Column width this was broken at.
    pub width: f32,
    /// x of each cluster relative to the column's left edge.
    pub xs: Vec<f32>,
    /// Advance of each cluster as placed (tabs and justified spaces stretched).
    pub advs: Vec<f32>,
    pub lines: Vec<LineBox>,
    pub frags: Vec<Frag>,
    pub objs: Vec<ObjPlace>,
    pub label: Option<(Label, f32)>,
    /// Total height of the lines (no paragraph spacing).
    pub height: f32,
}

impl ParaLayout {
    /// Line index containing byte `off` (the next line's start belongs to the next line).
    pub fn line_of(&self, off: usize) -> usize {
        let off = off as u32;
        for (i, l) in self.lines.iter().enumerate() {
            if off < l.bytes.end || i + 1 == self.lines.len() {
                // A soft wrap's end belongs to the next line, a hard break's to this one.
                if off == l.bytes.end && i + 1 < self.lines.len() {
                    continue;
                }
                if off >= l.bytes.start {
                    return i;
                }
            }
        }
        self.lines.len().saturating_sub(1)
    }

    /// Caret x (column-relative) for byte `off` on line `li`.
    pub fn caret_x(&self, li: usize, off: usize) -> f32 {
        let Some(l) = self.lines.get(li) else { return self.geom.left };
        let off = off as u32;
        let cl = &self.shaped.clusters;
        for c in l.clusters.clone() {
            let k = &cl[c as usize];
            if off <= k.start {
                return self.xs[c as usize];
            }
            if off < k.end {
                // Inside a ligature: interpolate.
                let t = (off - k.start) as f32 / (k.end - k.start) as f32;
                return self.xs[c as usize] + self.advs[c as usize] * t;
            }
        }
        // After the last cluster (skip a trailing break).
        let mut x = l.left;
        for c in l.clusters.clone() {
            let k = &cl[c as usize];
            if matches!(k.kind, Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak) {
                return self.xs[c as usize];
            }
            x = self.xs[c as usize] + self.advs[c as usize];
        }
        x
    }

    /// Byte offset nearest column-relative `x` on line `li`.
    pub fn hit(&self, li: usize, x: f32) -> usize {
        let Some(l) = self.lines.get(li) else { return 0 };
        let cl = &self.shaped.clusters;
        let mut last = l.bytes.start as usize;
        for c in l.clusters.clone() {
            let k = &cl[c as usize];
            if matches!(k.kind, Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak) {
                return k.start as usize;
            }
            let x0 = self.xs[c as usize];
            let a = self.advs[c as usize];
            if x < x0 + a / 2.0 {
                return k.start as usize;
            }
            last = k.end as usize;
        }
        // At a soft wrap, the caret stays before the trailing space run's end.
        if li + 1 < self.lines.len() && last == l.bytes.end as usize {
            // Put the caret before the wrap point's trailing space so it stays on this line.
            let trailing = l.clusters.clone().rev().take_while(|&c| cl[c as usize].kind == Kind::Space).count();
            if trailing > 0 {
                return cl[(l.clusters.end as usize) - trailing].start as usize;
            }
        }
        last
    }
}

const EPS: f32 = 0.01;

/// A floating object text wraps around: its box relative to the paragraph's top and the column's
/// left edge. A band covering the whole width pushes lines below it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

/// The narrowest a wrapped line may get before it moves below the object instead.
const MIN_WRAP: f32 = 54.0;

/// For a line at `top` about `h` tall: extra space above it (to clear objects) and the span
/// `(left, right)` it may use.
fn line_span(bands: &[Band], top: f32, h: f32, lo: f32, hi: f32) -> (f32, f32, f32) {
    let mut gap = 0.0f32;
    for _ in 0..16 {
        let t = top + gap;
        let over: Vec<&Band> = bands.iter().filter(|b| b.top < t + h - EPS && b.bottom > t + EPS && b.right > lo && b.left < hi).collect();
        if over.is_empty() {
            return (gap, lo, hi);
        }
        let mut segs = vec![(lo, hi)];
        for b in &over {
            segs = segs
                .into_iter()
                .flat_map(|(a, c)| {
                    let mut v = Vec::new();
                    if b.left > a {
                        v.push((a, b.left.min(c)));
                    }
                    if b.right < c {
                        v.push((b.right.max(a), c));
                    }
                    v
                })
                .filter(|(a, c)| c > a)
                .collect();
        }
        if let Some(&(a, c)) = segs.iter().max_by(|x, y| (x.1 - x.0).total_cmp(&(y.1 - y.0)))
            && c - a >= MIN_WRAP.min(hi - lo)
        {
            return (gap, a, c);
        }
        // Too narrow: drop below the object that ends first.
        let next = over.iter().map(|b| b.bottom).fold(f32::MAX, f32::min);
        gap = (next - top).max(gap + 1.0);
    }
    (gap, lo, hi)
}

/// Breaks `shaped` into lines `width` points wide, wrapping around `bands`.
pub fn break_lines(shaped: Arc<Shaped>, geom: ParaGeom, width: f32, label: Option<Label>, bands: &[Band]) -> ParaLayout {
    let cl = &shaped.clusters;
    let n = cl.len();
    let mut xs = vec![0.0f32; n];
    let mut advs: Vec<f32> = cl.iter().map(|c| c.adv).collect();
    let mut lines: Vec<LineBox> = Vec::new();
    let full_right = (width - geom.right).max(geom.left + 1.0);
    let mut label_place = None;

    let mut i = 0usize;
    let mut first = true;
    let mut top = 0.0f32;
    let mut last_h = shaped.mark_ascent + shaped.mark_descent;
    loop {
        // Wrapping: this line's usable span, and space to skip to clear objects.
        let lo = geom.left.min(geom.left + geom.first);
        let (gap, span_l, right_edge) = if bands.is_empty() { (0.0, lo, full_right) } else { line_span(bands, top, last_h, lo, full_right) };
        let indent = if first { geom.left + geom.first } else { geom.left };
        // Lines pushed right by an object start at its edge (plus a positive first-line indent).
        let mut x = if span_l <= lo + EPS { indent } else { indent.max(span_l + if first { geom.first.max(0.0) } else { 0.0 }) };
        let mut lbl_asc = 0.0f32;
        let mut lbl_desc = 0.0f32;
        if first && let Some(lb) = &label {
            // The label sits at the first-line position; text follows its suffix.
            let lx = match lb.align {
                Align::Right => x - lb.width,
                Align::Center => x - lb.width / 2.0,
                _ => x,
            };
            label_place = Some((lb.clone(), lx));
            x = lx + lb.width;
            match lb.suffix {
                numbering::Suffix::Tab => {
                    x = next_tab(&geom, x, Some(geom.left), right_edge).0;
                }
                numbering::Suffix::Space => x += lb.style.size * 0.28,
                numbering::Suffix::Nothing => {}
            }
            lbl_asc = lb.ascent;
            lbl_desc = lb.descent;
        }
        let start_x = x;
        let line_start = i;
        let mut last_break: Option<usize> = None;
        let mut end = n;
        let mut mandatory = false;
        let mut j = i;
        while j < n {
            let c = &cl[j];
            if j > i && c.break_before {
                last_break = Some(j);
            }
            match c.kind {
                Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak => {
                    xs[j] = x;
                    advs[j] = 0.0;
                    end = j + 1;
                    mandatory = true;
                    break;
                }
                Kind::Tab => {
                    let (stop, align) = next_tab(&geom, x, (first && label.is_none() && geom.first < 0.0).then_some(geom.left), right_edge);
                    let seg = segment_width(&shaped, j + 1, align);
                    let target = match align {
                        TabAlign::Right => stop - seg,
                        TabAlign::Center => stop - seg / 2.0,
                        TabAlign::Decimal => stop - seg,
                        _ => stop,
                    };
                    let adv = (target - x).max(0.0);
                    xs[j] = x;
                    advs[j] = adv;
                    x += adv;
                    // A line may always break after a tab.
                    if j + 1 < n {
                        last_break = Some(j + 1).filter(|_| x > right_edge + EPS).or(last_break);
                    }
                    j += 1;
                    continue;
                }
                Kind::Space => {
                    xs[j] = x;
                    x += advs[j];
                    j += 1;
                    continue;
                }
                _ => {}
            }
            let adv = advs[j];
            if x + adv > right_edge + EPS && j > i {
                end = match last_break {
                    Some(b) if b > i => b,
                    _ => j,
                };
                break;
            }
            xs[j] = x;
            x += adv;
            j += 1;
        }
        if j >= n && !mandatory {
            end = n;
        }
        // Positions of clusters past a rewound break get recomputed on the next line.
        let range = line_start..end.max(line_start);
        // Content right edge (excluding trailing spaces and breaks).
        let mut content_end = range.end;
        while content_end > range.start
            && matches!(cl[content_end - 1].kind, Kind::Space | Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak)
        {
            content_end -= 1;
        }
        let right = if content_end > range.start { xs[content_end - 1] + advs[content_end - 1] } else { start_x };
        let is_last = range.end >= n;
        // Alignment.
        let free = right_edge - right;
        let shift = match geom.align {
            Align::Center => free / 2.0,
            Align::Right => free,
            _ => 0.0,
        };
        let mut right = right;
        if geom.align == Align::Justify && !is_last && !mandatory && free > 0.0 {
            // Spaces after the last tab stretch; spaces before it stay put.
            let after_tab = (range.start..content_end).rev().find(|&k| cl[k].kind == Kind::Tab).map_or(range.start, |k| k + 1);
            let spaces = (after_tab..content_end).filter(|&k| cl[k].kind == Kind::Space).count();
            if spaces > 0 {
                let per = free / spaces as f32;
                let mut add = 0.0;
                for k in after_tab..range.end {
                    xs[k] += add;
                    if cl[k].kind == Kind::Space && k < content_end {
                        advs[k] += per;
                        add += per;
                    }
                }
                right += free;
            }
        } else if shift != 0.0 {
            for k in range.clone() {
                xs[k] += shift;
            }
            right += shift;
        }
        if shift != 0.0
            && let Some((_, lx)) = label_place.as_mut().filter(|_| first)
        {
            *lx += shift;
        }
        // Height.
        let mut asc = lbl_asc;
        let mut desc = lbl_desc;
        for k in range.clone() {
            let c = &cl[k];
            if shaped.styles[c.style as usize].hidden {
                continue;
            }
            if let Kind::Object(o) = c.kind
                && let Some(ObjBox::Image { h, floating: false, .. } | ObjBox::Shape { h, floating: false, .. }) = shaped.objects.get(o as usize)
            {
                asc = asc.max(*h);
                continue;
            }
            asc = asc.max(c.ascent);
            desc = desc.max(c.descent);
        }
        if asc == 0.0 && desc == 0.0 {
            asc = shaped.mark_ascent;
            desc = shaped.mark_descent;
        }
        let (height, baseline) = line_height(&geom, asc, desc);
        last_h = height;
        let (height, baseline) = (height + gap, baseline + gap);
        let page_break_after = mandatory && cl[range.end - 1].kind == Kind::PageBreak;
        let column_break_after = mandatory && cl[range.end - 1].kind == Kind::ColumnBreak;
        let bytes_start = if range.start < n { cl[range.start].start } else { shaped.text.len() as u32 };
        let bytes_end = if range.end > 0 && range.end <= n && range.end > range.start {
            cl[range.end - 1].end
        } else {
            bytes_start
        };
        lines.push(LineBox {
            clusters: range.start as u32..range.end as u32,
            bytes: bytes_start..bytes_end,
            top,
            height,
            baseline,
            ascent: asc,
            descent: desc,
            left: if range.is_empty() { start_x + shift } else { xs[range.start] },
            right,
            page_break_after,
            column_break_after,
        });
        top += height;
        first = false;
        i = range.end.max(line_start + usize::from(range.is_empty() && line_start < n));
        if i >= n {
            // A paragraph ending in a hard line break gets one more (empty) line.
            if mandatory && i == n && cl.last().is_some_and(|c| c.kind == Kind::LineBreak) {
                let (h, b) = empty_line(&shaped, &geom);
                lines.push(LineBox {
                    clusters: n as u32..n as u32,
                    bytes: shaped.text.len() as u32..shaped.text.len() as u32,
                    top,
                    height: h,
                    baseline: b,
                    ascent: shaped.mark_ascent,
                    descent: shaped.mark_descent,
                    left: geom.left,
                    right: geom.left,
                    page_break_after: false,
                    column_break_after: false,
                });
                top += h;
            }
            break;
        }
    }
    if lines.is_empty() {
        let right_edge = full_right;
        let (h, b) = empty_line(&shaped, &geom);
        let lx = match &label {
            Some(lb) => {
                let x = geom.left + geom.first;
                label_place = Some((lb.clone(), x));
                x + lb.width
            }
            None => geom.left + geom.first,
        };
        let lx = match geom.align {
            Align::Center => (lx + right_edge) / 2.0,
            Align::Right => right_edge,
            _ => lx,
        };
        let (a, d) = match &label {
            Some(lb) => (shaped.mark_ascent.max(lb.ascent), shaped.mark_descent.max(lb.descent)),
            None => (shaped.mark_ascent, shaped.mark_descent),
        };
        let (h, b) = if label.is_some() { line_height(&geom, a, d) } else { (h, b) };
        lines.push(LineBox {
            clusters: 0..0,
            bytes: 0..0,
            top: 0.0,
            height: h,
            baseline: b,
            ascent: a,
            descent: d,
            left: lx,
            right: lx,
            page_break_after: false,
            column_break_after: false,
        });
        top = h;
    }
    let (frags, objs) = build_frags(&shaped, &lines, &xs, &advs);
    ParaLayout { shaped, geom, width, xs, advs, lines, frags, objs, label: label_place, height: top }
}

/// Word's line height rules: (height, baseline from top).
/// Multiple: the scaled extra goes below the text. At least: extra above. Exact: extra above, and
/// a shortfall trims descent first, then ascent (clipping).
fn line_height(geom: &ParaGeom, asc: f32, desc: f32) -> (f32, f32) {
    let natural = asc + desc;
    match geom.line {
        LineSpacing::Multiple(m) => {
            let h = natural * m.max(0.06);
            (h, asc + (h - natural).min(0.0))
        }
        LineSpacing::Exact(t) => {
            let h = units::twips_to_pt(t).max(1.0);
            if h >= natural {
                (h, asc + (h - natural))
            } else {
                let short = natural - h;
                let d = (desc - short).max(0.0);
                (h, h - d)
            }
        }
        LineSpacing::AtLeast(t) => {
            let h = units::twips_to_pt(t).max(natural);
            (h, asc + (h - natural))
        }
    }
}

fn empty_line(shaped: &Shaped, geom: &ParaGeom) -> (f32, f32) {
    line_height(geom, shaped.mark_ascent, shaped.mark_descent)
}

/// The next tab stop after `x`: custom stops first, an implicit stop at the hanging indent, then
/// default stops. Returns (position, alignment).
fn next_tab(geom: &ParaGeom, x: f32, hanging: Option<f32>, right_edge: f32) -> (f32, TabAlign) {
    let mut best: Option<(f32, TabAlign)> = None;
    for t in geom.tabs.iter() {
        if t.align == TabAlign::Clear || t.align == TabAlign::Bar {
            continue;
        }
        let p = units::twips_to_pt(t.pos);
        if p > x + EPS {
            best = Some((p, t.align));
            break;
        }
    }
    if let Some(h) = hanging
        && h > x + EPS
        && best.is_none_or(|(p, _)| h < p)
    {
        return (h, TabAlign::Left);
    }
    if let Some(b) = best {
        return b;
    }
    let d = geom.default_tab.max(1.0);
    let mut p = ((x + EPS) / d).floor() * d + d;
    // Default stops never land left of the paragraph's indent.
    if p < geom.left {
        p = geom.left;
    }
    if p > right_edge {
        p = p.min(right_edge.max(x));
    }
    (p, TabAlign::Left)
}

/// Width of the text after a tab up to the next tab or break (for right/center/decimal tabs).
fn segment_width(shaped: &Shaped, from: usize, align: TabAlign) -> f32 {
    if align == TabAlign::Left {
        return 0.0;
    }
    let mut w = 0.0;
    for c in &shaped.clusters[from..] {
        match c.kind {
            Kind::Tab | Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak => break,
            _ => {}
        }
        if align == TabAlign::Decimal && shaped.text[c.start as usize..].starts_with(['.', ',']) {
            break;
        }
        w += c.adv;
    }
    w
}

fn build_frags(shaped: &Shaped, lines: &[LineBox], xs: &[f32], advs: &[f32]) -> (Vec<Frag>, Vec<ObjPlace>) {
    let cl = &shaped.clusters;
    let mut frags = Vec::new();
    let mut objs = Vec::new();
    for (li, l) in lines.iter().enumerate() {
        let mut cur: Option<Frag> = None;
        for k in l.clusters.clone() {
            let k = k as usize;
            let c = &cl[k];
            let style_hidden = shaped.styles[c.style as usize].hidden;
            let breaks_frag = match c.kind {
                Kind::Text => false,
                // A stretched (justified) space ends its fragment so the next word starts at its x.
                Kind::Space => advs[k] > c.adv + 0.01,
                _ => true,
            };
            if let Kind::Object(o) = c.kind {
                objs.push(ObjPlace { line: li as u32, index: o, x: xs[k], w: advs[k] });
            }
            if style_hidden || matches!(c.kind, Kind::Tab | Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak | Kind::Object(_)) {
                if let Some(f) = cur.take() {
                    frags.push(f);
                }
                continue;
            }
            match &mut cur {
                Some(f) if f.style == c.style && f.bytes.end == c.start => {
                    f.bytes.end = c.end;
                    f.w = xs[k] + advs[k] - f.x;
                }
                _ => {
                    if let Some(f) = cur.take() {
                        frags.push(f);
                    }
                    cur = Some(Frag { line: li as u32, bytes: c.start..c.end, x: xs[k], w: advs[k], style: c.style });
                }
            }
            if breaks_frag && let Some(f) = cur.take() {
                frags.push(f);
            }
        }
        if let Some(f) = cur.take() {
            frags.push(f);
        }
    }
    (frags, objs)
}

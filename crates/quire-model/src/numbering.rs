//! Lists (`numbering.xml`): abstract definitions with nine levels, instances that point at them,
//! and the counting pass that turns paragraphs into labels ("1.", "a)", "•").

use std::sync::Arc;

use rustc_hash::FxHashMap;

use crate::props::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumFormat {
    Decimal,
    DecimalZero,
    LowerLetter,
    UpperLetter,
    LowerRoman,
    UpperRoman,
    /// Chicago footnote symbols: `*`, `†`, `‡`, `§`, `**`, `††`, …
    Chicago,
    Bullet,
    None,
    /// Anything else Word knows (`ordinal`, `chineseCounting`, …): counted as decimal, kept for
    /// round trip.
    Other(Arc<str>),
}

impl NumFormat {
    pub fn parse(s: &str) -> NumFormat {
        match s {
            "decimal" => NumFormat::Decimal,
            "decimalZero" => NumFormat::DecimalZero,
            "lowerLetter" => NumFormat::LowerLetter,
            "upperLetter" => NumFormat::UpperLetter,
            "lowerRoman" => NumFormat::LowerRoman,
            "upperRoman" => NumFormat::UpperRoman,
            "chicago" => NumFormat::Chicago,
            "bullet" => NumFormat::Bullet,
            "none" => NumFormat::None,
            o => NumFormat::Other(o.into()),
        }
    }

    pub fn as_ooxml(&self) -> &str {
        match self {
            NumFormat::Decimal => "decimal",
            NumFormat::DecimalZero => "decimalZero",
            NumFormat::LowerLetter => "lowerLetter",
            NumFormat::UpperLetter => "upperLetter",
            NumFormat::LowerRoman => "lowerRoman",
            NumFormat::UpperRoman => "upperRoman",
            NumFormat::Chicago => "chicago",
            NumFormat::Bullet => "bullet",
            NumFormat::None => "none",
            NumFormat::Other(s) => s,
        }
    }

    pub fn format(&self, n: u32) -> String {
        match self {
            NumFormat::Decimal | NumFormat::Other(_) => n.to_string(),
            NumFormat::DecimalZero => format!("{n:02}"),
            NumFormat::LowerLetter => letters(n),
            NumFormat::UpperLetter => letters(n).to_uppercase(),
            NumFormat::LowerRoman => roman(n).to_lowercase(),
            NumFormat::UpperRoman => roman(n),
            NumFormat::Chicago => chicago(n),
            NumFormat::Bullet | NumFormat::None => String::new(),
        }
    }
}

/// Chicago manual footnote markers: `*`, `†`, `‡`, `§`, `**`, `††`, …
fn chicago(n: u32) -> String {
    if n == 0 {
        return String::new();
    }
    const SYMS: [char; 4] = ['*', '†', '‡', '§'];
    let idx = (n - 1) as usize;
    std::iter::repeat_n(SYMS[idx % 4], idx / 4 + 1).collect()
}

/// a, b, …, z, aa, bb, … (Word repeats the letter).
fn letters(n: u32) -> String {
    if n == 0 {
        return String::new();
    }
    let n = n - 1;
    let c = (b'a' + (n % 26) as u8) as char;
    std::iter::repeat_n(c, (n / 26 + 1) as usize).collect()
}

fn roman(mut n: u32) -> String {
    if n == 0 || n >= 4000 {
        return n.to_string();
    }
    const T: &[(u32, &str)] = &[
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut s = String::new();
    for &(v, r) in T {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Suffix {
    #[default]
    Tab,
    Space,
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub ilvl: u8,
    pub start: u32,
    pub format: NumFormat,
    /// Label template: `%1.` style placeholders.
    pub text: Arc<str>,
    pub align: Align,
    pub suffix: Suffix,
    /// Restart after this (1-based) level; `Some(0)` never restarts.
    pub restart: Option<u8>,
    pub is_legal: bool,
    /// Paragraph style linked to this numbering level (`w:lvl/w:pStyle`).
    pub p_style: Option<Arc<str>>,
    pub para: ParaProps,
    pub chars: CharProps,
    /// For a bullet drawn from a symbol font (Symbol, Wingdings) shown with a Unicode stand-in:
    /// the width (em) of the original glyph, which the label takes so text after it lines up.
    pub symbol_width: Option<f32>,
    /// That glyph's font's ascent (em): the label sizes its line by this, with no descent.
    pub symbol_ascent: Option<f32>,
    pub source_xml: Option<Arc<str>>,
}

impl Level {
    pub fn new(ilvl: u8, format: NumFormat, text: &str, left: i32, hanging: i32) -> Level {
        Level {
            ilvl,
            start: 1,
            format,
            text: text.into(),
            align: Align::Left,
            suffix: Suffix::Tab,
            restart: None,
            is_legal: false,
            p_style: None,
            para: ParaProps { indent_left: Some(left), indent_first: Some(-hanging), ..Default::default() },
            chars: CharProps::default(),
            symbol_width: None,
            symbol_ascent: None,
            source_xml: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AbstractNum {
    pub id: i32,
    pub levels: Vec<Level>,
    pub multi_level_type: Option<Arc<str>>,
    /// Numbering style ID defined by this abstract numbering (`w:styleLink`).
    pub style_link: Option<Arc<str>>,
    /// Numbering style ID referenced by this abstract numbering (`w:numStyleLink`).
    pub num_style_link: Option<Arc<str>>,
    pub source_xml: Option<Arc<str>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LevelOverride {
    pub ilvl: u8,
    pub start: Option<u32>,
    pub level: Option<Level>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Num {
    pub id: i32,
    pub abstract_id: i32,
    pub overrides: Vec<LevelOverride>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Numbering {
    pub abstracts: Vec<AbstractNum>,
    pub nums: Vec<Num>,
    /// Raw `numbering.xml` children we don't model (`w:numPicBullet`), re-emitted first.
    pub extra_xml: Option<Arc<str>>,
}

/// The kinds of list the toolbar makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    Bullet,
    Numbered,
    Check,
}

impl Numbering {
    pub fn num(&self, id: i32) -> Option<&Num> {
        self.nums.iter().find(|n| n.id == id)
    }

    pub fn abstract_num(&self, id: i32) -> Option<&AbstractNum> {
        self.abstracts.iter().find(|a| a.id == id)
    }

    /// Resolves `w:numStyleLink` indirection to the target `w:abstractNum` with matching
    /// `w:styleLink` (ECMA-376 §17.9.22 / §17.9.27).
    pub fn resolved_abstract(&self, id: i32) -> Option<&AbstractNum> {
        let mut cur = self.abstract_num(id)?;
        for _ in 0..4 {
            if !cur.levels.is_empty() {
                return Some(cur);
            }
            let Some(link) = cur.num_style_link.as_deref() else {
                return Some(cur);
            };
            let Some(next) = self.abstracts.iter().find(|a| a.style_link.as_deref() == Some(link)) else {
                return Some(cur);
            };
            if next.id == cur.id {
                return Some(cur);
            }
            cur = next;
        }
        Some(cur)
    }

    /// Finds the numbering instance & level linked to paragraph style `style_id` via
    /// `<w:lvl><w:pStyle w:val="..."/>` (ECMA-376 §17.9.23).
    pub fn by_para_style(&self, style_id: &str) -> Option<NumRef> {
        for num in &self.nums {
            for o in &num.overrides {
                if let Some(l) = &o.level
                    && l.p_style.as_deref() == Some(style_id)
                {
                    return Some(NumRef { num_id: num.id, level: l.ilvl });
                }
            }
            if let Some(a) = self.resolved_abstract(num.abstract_id)
                && let Some(l) = a.levels.iter().find(|l| l.p_style.as_deref() == Some(style_id))
            {
                return Some(NumRef { num_id: num.id, level: l.ilvl });
            }
        }
        None
    }

    /// The effective level definition for `num_id`/`ilvl`, overrides applied.
    pub fn level(&self, num_id: i32, ilvl: u8) -> Option<&Level> {
        let num = self.num(num_id)?;
        if let Some(o) = num.overrides.iter().find(|o| o.ilvl == ilvl)
            && let Some(l) = &o.level
        {
            return Some(l);
        }
        self.resolved_abstract(num.abstract_id)?.levels.iter().find(|l| l.ilvl == ilvl)
    }

    pub fn start_override(&self, num_id: i32, ilvl: u8) -> Option<u32> {
        self.num(num_id)?.overrides.iter().find(|o| o.ilvl == ilvl).and_then(|o| o.start)
    }

    pub fn kind_of(&self, num_id: i32) -> Option<ListKind> {
        let l = self.level(num_id, 0)?;
        Some(match l.format {
            NumFormat::Bullet if l.text.contains('☐') || l.text.contains('❏') => ListKind::Check,
            NumFormat::Bullet => ListKind::Bullet,
            _ => ListKind::Numbered,
        })
    }

    /// Levels for a list style: bullet glyphs (cycled every three levels) or number formats.
    /// `preset` indexes the toolbar's style menus.
    pub fn preset_levels(kind: ListKind, preset: u8) -> Vec<Level> {
        const BULLETS: [[&str; 3]; 6] = [["●", "○", "■"], ["❖", "➢", "■"], ["➔", "◆", "●"], ["★", "○", "■"], ["✓", "●", "○"], ["–", "–", "–"]];
        (0..9u8)
            .map(|i| {
                let left = 720 * (i as i32 + 1);
                let k = (i % 3) as usize;
                match kind {
                    ListKind::Numbered => {
                        let (fmt, text): (NumFormat, String) = match preset {
                            1 => ([NumFormat::Decimal, NumFormat::LowerLetter, NumFormat::LowerRoman][k].clone(), format!("%{})", i + 1)),
                            2 => (NumFormat::Decimal, (1..=i + 1).map(|l| format!("%{l}.")).collect()),
                            3 => ([NumFormat::UpperLetter, NumFormat::Decimal, NumFormat::LowerLetter][k].clone(), format!("%{}.", i + 1)),
                            4 => ([NumFormat::UpperRoman, NumFormat::UpperLetter, NumFormat::Decimal][k].clone(), format!("%{}.", i + 1)),
                            5 => ([NumFormat::DecimalZero, NumFormat::LowerLetter, NumFormat::LowerRoman][k].clone(), format!("%{}.", i + 1)),
                            _ => ([NumFormat::Decimal, NumFormat::LowerLetter, NumFormat::LowerRoman][k].clone(), format!("%{}.", i + 1)),
                        };
                        let hanging = if preset == 2 { 360 + 180 * i as i32 } else { 360 };
                        let mut l = Level::new(i, fmt, &text, left, hanging);
                        if matches!(l.format, NumFormat::LowerRoman | NumFormat::UpperRoman) && preset != 2 {
                            l.align = Align::Right;
                            l.para.indent_first = Some(-180);
                        }
                        l
                    }
                    ListKind::Check => {
                        let mut l = Level::new(i, NumFormat::Bullet, "☐", left, 360);
                        l.chars.fonts = Fonts::all("Arial");
                        l
                    }
                    ListKind::Bullet => {
                        let c = BULLETS[(preset as usize).min(BULLETS.len() - 1)][k];
                        let mut l = Level::new(i, NumFormat::Bullet, c, left, 360);
                        l.chars.fonts = Fonts::all("Arial");
                        l.chars.underline = Some(Underline::None);
                        l
                    }
                }
            })
            .collect()
    }

    /// Restyles list `num_id` (its definition, so every paragraph in it follows).
    pub fn set_levels(&mut self, num_id: i32, levels: Vec<Level>) {
        let Some(aid) = self.num(num_id).map(|n| n.abstract_id) else { return };
        if let Some(n) = self.nums.iter_mut().find(|n| n.id == num_id) {
            n.overrides.retain(|o| o.level.is_none());
        }
        if let Some(a) = self.abstracts.iter_mut().find(|a| a.id == aid) {
            a.levels = levels;
            a.source_xml = None;
        }
    }

    /// Adds a list with the given levels and returns its `numId`.
    pub fn add_levels(&mut self, levels: Vec<Level>) -> i32 {
        let aid = self.abstracts.iter().map(|a| a.id).max().map_or(0, |m| m + 1);
        self.abstracts.push(AbstractNum { id: aid, levels, multi_level_type: Some("hybridMultilevel".into()), style_link: None, num_style_link: None, source_xml: None });
        let nid = self.nums.iter().map(|n| n.id).max().map_or(1, |m| m + 1);
        self.nums.push(Num { id: nid, abstract_id: aid, overrides: Vec::new() });
        nid
    }

    /// Adds a new list of `kind` in Google Docs' style and returns its `numId`.
    pub fn add_list(&mut self, kind: ListKind) -> i32 {
        let aid = self.abstracts.iter().map(|a| a.id).max().map_or(0, |m| m + 1);
        let levels = (0..9u8)
            .map(|i| {
                let left = 720 * (i as i32 + 1);
                match kind {
                    ListKind::Bullet => {
                        let (c, font) = match i % 3 {
                            0 => ("●", "Arial"),
                            1 => ("○", "Arial"),
                            _ => ("■", "Arial"),
                        };
                        let mut l = Level::new(i, NumFormat::Bullet, c, left, 360);
                        l.chars.fonts = Fonts::all(font);
                        l.chars.underline = Some(Underline::None);
                        l
                    }
                    ListKind::Check => {
                        let mut l = Level::new(i, NumFormat::Bullet, "☐", left, 360);
                        l.chars.fonts = Fonts::all("Arial");
                        l
                    }
                    ListKind::Numbered => {
                        let (fmt, suffix) = match i % 3 {
                            0 => (NumFormat::Decimal, "."),
                            1 => (NumFormat::LowerLetter, "."),
                            _ => (NumFormat::LowerRoman, "."),
                        };
                        let text = format!("%{}{}", i + 1, suffix);
                        let mut l = Level::new(i, fmt, &text, left, 360);
                        if matches!(l.format, NumFormat::LowerRoman) {
                            l.align = Align::Right;
                            l.para.indent_first = Some(-180);
                        }
                        l
                    }
                }
            })
            .collect();
        self.abstracts.push(AbstractNum {
            id: aid,
            levels,
            multi_level_type: Some("hybridMultilevel".into()),
            style_link: None,
            num_style_link: None,
            source_xml: None,
        });
        let nid = self.nums.iter().map(|n| n.id).max().map_or(1, |m| m + 1);
        self.nums.push(Num { id: nid, abstract_id: aid, overrides: Vec::new() });
        nid
    }
}

/// Counts list items in document order and renders labels.
#[derive(Clone, Default)]
pub struct Counter {
    /// Per counting key: current value at each level (0 = not started).
    counts: FxHashMap<i64, [u32; 9]>,
}

impl Counter {
    /// Advances the count for a paragraph at `nr` and returns its label (empty for `none`).
    pub fn next(&mut self, numbering: &Numbering, nr: NumRef) -> Option<String> {
        let num = numbering.num(nr.num_id)?;
        let lvl_ix = nr.level.min(8) as usize;
        // Instances with start overrides count on their own; others share their definition.
        let key = if num.overrides.iter().any(|o| o.start.is_some()) {
            (1i64 << 40) | nr.num_id as i64
        } else {
            num.abstract_id as i64
        };
        let starts: [u32; 9] = std::array::from_fn(|i| {
            numbering
                .start_override(nr.num_id, i as u8)
                .or_else(|| numbering.level(nr.num_id, i as u8).map(|l| l.start))
                .unwrap_or(1)
        });
        let counts = self.counts.entry(key).or_insert([0; 9]);
        counts[lvl_ix] = if counts[lvl_ix] == 0 { starts[lvl_ix] } else { counts[lvl_ix] + 1 };
        for deeper in lvl_ix + 1..9 {
            let restart = numbering.level(nr.num_id, deeper as u8).and_then(|l| l.restart);
            if restart.is_none_or(|r| r != 0 && (r as usize) > lvl_ix) {
                counts[deeper] = 0;
            }
        }
        // Levels above that never started count from their start, as Word shows them.
        for upper in 0..lvl_ix {
            if counts[upper] == 0 {
                counts[upper] = starts[upper];
            }
        }
        let counts = *counts;
        let level = numbering.level(nr.num_id, nr.level)?;
        Some(render(numbering, nr.num_id, level, &counts))
    }
}

fn render(numbering: &Numbering, num_id: i32, level: &Level, counts: &[u32; 9]) -> String {
    if level.format == NumFormat::Bullet {
        return level.text.to_string();
    }
    if level.format == NumFormat::None && !level.text.contains('%') {
        return level.text.to_string();
    }
    let mut out = String::new();
    let mut chars = level.text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%'
            && let Some(d) = chars.peek().and_then(|d| d.to_digit(10))
        {
            chars.next();
            let i = (d as usize).saturating_sub(1).min(8);
            let fmt = if level.is_legal {
                NumFormat::Decimal
            } else {
                numbering.level(num_id, i as u8).map_or(NumFormat::Decimal, |l| l.format.clone())
            };
            out.push_str(&fmt.format(counts[i].max(1)));
            continue;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(roman(1994), "MCMXCIV");
        assert_eq!(letters(1), "a");
        assert_eq!(letters(27), "aa");
        assert_eq!(NumFormat::LowerRoman.format(4), "iv");
        assert_eq!(NumFormat::Chicago.format(1), "*");
        assert_eq!(NumFormat::Chicago.format(2), "†");
        assert_eq!(NumFormat::Chicago.format(3), "‡");
        assert_eq!(NumFormat::Chicago.format(4), "§");
        assert_eq!(NumFormat::Chicago.format(5), "**");
        assert_eq!(NumFormat::Chicago.format(6), "††");
    }

    #[test]
    fn counting() {
        let mut n = Numbering::default();
        let id = n.add_list(ListKind::Numbered);
        let mut c = Counter::default();
        let at = |level| NumRef { num_id: id, level };
        assert_eq!(c.next(&n, at(0)).unwrap(), "1.");
        assert_eq!(c.next(&n, at(1)).unwrap(), "a.");
        assert_eq!(c.next(&n, at(1)).unwrap(), "b.");
        assert_eq!(c.next(&n, at(0)).unwrap(), "2.");
        assert_eq!(c.next(&n, at(1)).unwrap(), "a.");
        assert_eq!(c.next(&n, at(2)).unwrap(), "i.");
    }
}

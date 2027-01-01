//! Lists (`numbering.xml`): abstract definitions with nine levels, instances that point at them,
//! and the counting pass that turns paragraphs into labels ("1.", "a)", "•").

use std::sync::{Arc, LazyLock};

use rustc_hash::{FxHashMap, FxHashSet};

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
    /// Anything else Word knows (`ordinal`, `cardinalText`, `chineseCounting`, …), kept for round
    /// trip; formats not modelled count in decimal.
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
            NumFormat::Other(f) => other_format(f, n),
            NumFormat::Decimal => n.to_string(),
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

/// Word's other number formats; ones not modelled count in decimal.
fn other_format(f: &str, n: u32) -> String {
    const CJK: [char; 10] = ['〇', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
    const LEGAL: [char; 10] = ['零', '壹', '貳', '參', '肆', '伍', '陸', '柒', '捌', '玖'];
    let cycle = |set: &[&str]| set[((n.max(1) - 1) as usize) % set.len()].to_string();
    let repeat = |set: &[char]| {
        let k = n.max(1) - 1;
        std::iter::repeat_n(set[k as usize % set.len()], k as usize / set.len() + 1).collect::<String>()
    };
    match f {
        "ordinal" => format!("{n}{}", ordinal_suffix(n)),
        "cardinalText" => capitalize(&cardinal_words(n)),
        "ordinalText" => capitalize(&ordinal_words(n)),
        "decimalEnclosedCircle" | "decimalEnclosedCircleChinese" if (1..=20).contains(&n) => char::from_u32(0x2460 + n - 1).map_or(n.to_string(), String::from),
        "decimalEnclosedFullstop" if (1..=20).contains(&n) => char::from_u32(0x2488 + n - 1).map_or(n.to_string(), String::from),
        "decimalEnclosedParen" if (1..=20).contains(&n) => char::from_u32(0x2474 + n - 1).map_or(n.to_string(), String::from),
        "decimalFullWidth" | "decimalFullWidth2" => n.to_string().chars().map(|c| char::from_u32(c as u32 - '0' as u32 + 0xFF10).unwrap_or(c)).collect(),
        "ideographTraditional" if (1..=10).contains(&n) => cycle(&["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"]),
        // Word's zodiac table has 戍 eleventh, not the usual branch 戌, and its Korean digital
        // zero is 零, not 〇 (Word's PDFs of cjklist31 and cjklist44, all 12 and 19 labels).
        "ideographZodiac" if (1..=12).contains(&n) => cycle(&["子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戍", "亥"]),
        "koreanDigital2" => n.to_string().chars().map(|c| ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'][c as usize - '0' as usize]).collect(),
        "ideographDigital" | "japaneseDigitalTenThousand" => n.to_string().chars().map(|c| CJK[c as usize - '0' as usize]).collect(),
        "koreanDigital" => n.to_string().chars().map(|c| ['영', '일', '이', '삼', '사', '오', '육', '칠', '팔', '구'][c as usize - '0' as usize]).collect(),
        "chineseCounting" | "chineseCountingThousand" | "taiwaneseCounting" | "taiwaneseCountingThousand" | "japaneseCounting" | "ideographEnclosedCircle" => counting(n, &CJK, ['十', '百', '千'], true),
        "ideographLegalTraditional" | "chineseLegalSimplified" => counting(n, &LEGAL, ['拾', '佰', '仟'], false),
        "russianLower" => repeat(&['а', 'б', 'в', 'г', 'д', 'е', 'ж', 'з', 'и', 'к', 'л', 'м', 'н', 'о', 'п', 'р', 'с', 'т', 'у', 'ф', 'х', 'ц', 'ч', 'ш', 'щ', 'э', 'ю', 'я']),
        "russianUpper" => repeat(&['А', 'Б', 'В', 'Г', 'Д', 'Е', 'Ж', 'З', 'И', 'К', 'Л', 'М', 'Н', 'О', 'П', 'Р', 'С', 'Т', 'У', 'Ф', 'Х', 'Ц', 'Ч', 'Ш', 'Щ', 'Э', 'Ю', 'Я']),
        "arabicAlpha" => repeat(&['أ', 'ب', 'ت', 'ث', 'ج', 'ح', 'خ', 'د', 'ذ', 'ر', 'ز', 'س', 'ش', 'ص', 'ض', 'ط', 'ظ', 'ع', 'غ', 'ف', 'ق', 'ك', 'ل', 'م', 'ن', 'ه', 'و', 'ي']),
        "arabicAbjad" => repeat(&['أ', 'ب', 'ج', 'د', 'ه', 'و', 'ز', 'ح', 'ط', 'ي', 'ك', 'ل', 'م', 'ن', 'س', 'ع', 'ف', 'ص', 'ق', 'ر', 'ش', 'ت', 'ث', 'خ', 'ذ', 'ض', 'ظ', 'غ']),
        "hebrew2" => repeat(&['א', 'ב', 'ג', 'ד', 'ה', 'ו', 'ז', 'ח', 'ט', 'י', 'כ', 'ל', 'מ', 'נ', 'ס', 'ע', 'פ', 'צ', 'ק', 'ר', 'ש', 'ת']),
        "hebrew1" if (1..1000).contains(&n) => hebrew_numeral(n),
        _ => n.to_string(),
    }
}

fn ordinal_suffix(n: u32) -> &'static str {
    match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

const ONES: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

/// English number words as Word writes them ("twenty-one", "one hundred five").
fn cardinal_words(n: u32) -> String {
    match n {
        0..=19 => ONES[n as usize].into(),
        20..=99 => match n % 10 {
            0 => TENS[(n / 10) as usize].into(),
            r => format!("{}-{}", TENS[(n / 10) as usize], ONES[r as usize]),
        },
        100..=999 => match n % 100 {
            0 => format!("{} hundred", ONES[(n / 100) as usize]),
            r => format!("{} hundred {}", ONES[(n / 100) as usize], cardinal_words(r)),
        },
        _ => match n % 1000 {
            0 => format!("{} thousand", cardinal_words(n / 1000)),
            r => format!("{} thousand {}", cardinal_words(n / 1000), cardinal_words(r)),
        },
    }
}

fn ordinal_words(n: u32) -> String {
    let w = cardinal_words(n);
    let (head, last) = match w.rfind(['-', ' ']) {
        Some(i) => w.split_at(i + 1),
        None => ("", w.as_str()),
    };
    let last = match last {
        "one" => "first".to_owned(),
        "two" => "second".to_owned(),
        "three" => "third".to_owned(),
        "five" => "fifth".to_owned(),
        "eight" => "eighth".to_owned(),
        "nine" => "ninth".to_owned(),
        "twelve" => "twelfth".to_owned(),
        l if l.ends_with('y') => format!("{}ieth", &l[..l.len() - 1]),
        l => format!("{l}th"),
    };
    format!("{head}{last}")
}

/// Chinese-style counting: 十一, 二十, 一百零五 (with `units` for ten, hundred, thousand); legal
/// numerals keep the one of a leading ten (壹拾壹).
fn counting(n: u32, digits: &[char; 10], units: [char; 3], bare_ten: bool) -> String {
    if n == 0 {
        return digits[0].to_string();
    }
    if n >= 10_000 {
        return n.to_string();
    }
    let ds = [n / 1000, n / 100 % 10, n / 10 % 10, n % 10];
    let mut out = String::new();
    let mut zero = false;
    for (i, &d) in ds.iter().enumerate() {
        let unit = [Some(units[2]), Some(units[1]), Some(units[0]), None][i];
        if d == 0 {
            zero = !out.is_empty();
            continue;
        }
        if zero {
            out.push(digits[0]);
            zero = false;
        }
        // 十一, not 一十一, when ten leads.
        if !(bare_ten && i == 2 && d == 1 && out.is_empty()) {
            out.push(digits[d as usize]);
        }
        if let Some(u) = unit {
            out.push(u);
        }
    }
    out
}

/// Hebrew numerals (gematria), 15 and 16 written טו and טז.
fn hebrew_numeral(n: u32) -> String {
    const H: [(u32, char); 22] = [(400, 'ת'), (300, 'ש'), (200, 'ר'), (100, 'ק'), (90, 'צ'), (80, 'פ'), (70, 'ע'), (60, 'ס'), (50, 'נ'), (40, 'מ'), (30, 'ל'), (20, 'כ'), (10, 'י'), (9, 'ט'), (8, 'ח'), (7, 'ז'), (6, 'ו'), (5, 'ה'), (4, 'ד'), (3, 'ג'), (2, 'ב'), (1, 'א')];
    let mut n = n;
    let mut out = String::new();
    while n > 0 {
        if n % 100 == 15 || n % 100 == 16 {
            out.push('ט');
            out.push(if n % 100 == 15 { 'ו' } else { 'ז' });
            n -= n % 100;
            continue;
        }
        let &(v, c) = H.iter().find(|(v, _)| *v <= n).expect("1 at least");
        out.push(c);
        n -= v;
    }
    out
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
    /// A bullet drawn from a symbol font (Symbol, Wingdings), or a private character of any other, shown with a Unicode stand-in in
    /// `text`: the font (empty when the level names none) and the original `lvlText`. Layout
    /// gives the label the width and line metrics of the font Word sets it in; saving writes
    /// them back.
    pub symbol: Option<(Arc<str>, Arc<str>)>,
    /// The picture shown in place of `text`.
    pub picture: Option<PictureBullet>,
    pub source_xml: Option<Arc<str>>,
}

/// A picture bullet (`w:numPicBullet`), as a level refers to it (`w:lvlPicBulletId`).
#[derive(Clone, Debug, PartialEq)]
pub struct PictureBullet {
    pub id: i32,
    /// Without one it takes its room and draws nothing.
    pub media: Option<Arc<str>>,
    /// Its width and height for each point of [`PictureBullet::base`].
    pub scale: [f32; 2],
}

impl PictureBullet {
    /// The height, before scaling, of a picture bullet in text of `size` points (measured in Word).
    pub fn base(size: f32) -> f32 {
        (size - 2.0).max(2.0)
    }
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
            symbol: None,
            picture: None,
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
        // A list that isn't there counts 1. 2. 3. on each level, 36pt further in than the one
        // above (measured in Word).
        static MISSING: LazyLock<[Level; 9]> = LazyLock::new(|| std::array::from_fn(|i| Level::new(i as u8, NumFormat::Decimal, &format!("%{}.", i + 1), 720 * (i as i32 + 1), 720)));
        let Some(num) = self.num(num_id) else { return MISSING.get(ilvl as usize).filter(|_| num_id != 0) };
        if let Some(o) = num.overrides.iter().find(|o| o.ilvl == ilvl)
            && let Some(l) = &o.level
        {
            return Some(l);
        }
        self.resolved_abstract(num.abstract_id)?.levels.iter().find(|l| l.ilvl == ilvl)
    }

    /// The definition list `num_id` counts with. Those that aren't there share one, which each
    /// starts anew (measured in Word).
    pub fn abstract_of(&self, num_id: i32) -> i32 {
        self.num(num_id).map_or(i32::MIN, |n| n.abstract_id)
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
    /// Per abstract definition: its instances count together.
    counts: FxHashMap<i32, [Count; 9]>,
    /// The instances whose start overrides have had their one go.
    started: FxHashSet<i32>,
}

/// Where a list level has got to.
#[derive(Clone, Copy, Default)]
struct Count {
    /// The number labels show.
    shown: u32,
    /// The number of the level's next paragraph.
    next: u32,
    /// No paragraph has had the number shown.
    pending: bool,
}

impl Count {
    fn restart(start: u32) -> Self {
        Count { shown: start, next: start, pending: true }
    }
}

impl Counter {
    /// Advances the count for a paragraph at `nr` and returns its label (empty for `none`).
    ///
    /// The instances of a definition continue each other's count. An instance's start overrides
    /// apply once, at its first paragraph on a level that has one; after that they only say where
    /// the levels below its paragraphs start (measured in Word).
    pub fn next(&mut self, numbering: &Numbering, nr: NumRef) -> Option<String> {
        let abstract_id = numbering.abstract_of(nr.num_id);
        let overrides = numbering.num(nr.num_id).map_or(&[][..], |n| &n.overrides);
        // Undefined levels neither draw a label nor advance a valid level's counter.
        let level = numbering.level(nr.num_id, nr.level)?;
        let lvl_ix = nr.level.min(8) as usize;
        let own: [u32; 9] = std::array::from_fn(|i| numbering.resolved_abstract(abstract_id).and_then(|a| a.levels.iter().find(|l| l.ilvl as usize == i)).map_or(1, |l| l.start));
        // (A redefined level's own start goes before a start override.)
        let starts: [u32; 9] = std::array::from_fn(|i| {
            let o = overrides.iter().find(|o| o.ilvl as usize == i);
            o.and_then(|o| o.level.as_ref().map(|l| l.start).or(o.start)).unwrap_or(own[i])
        });
        let counts = self.counts.entry(abstract_id).or_insert_with(|| own.map(Count::restart));
        let applies = (abstract_id == i32::MIN || numbering.start_override(nr.num_id, nr.level).is_some()) && self.started.insert(nr.num_id);
        let n = if applies { starts[lvl_ix] } else { counts[lvl_ix].next };
        counts[lvl_ix] = Count { shown: n, next: n.saturating_add(1), pending: false };
        for deeper in lvl_ix + 1..9 {
            let restart = numbering.level(nr.num_id, deeper as u8).and_then(|l| l.restart);
            if applies || restart.is_none_or(|r| r != 0 && (r as usize) > lvl_ix) {
                counts[deeper] = Count::restart(starts[deeper]);
            }
        }
        // Levels above that never started show their start, and go on from this instance's.
        for (c, start) in counts[..lvl_ix].iter_mut().zip(starts) {
            if c.pending {
                *c = Count { shown: c.shown, next: start.saturating_add(1), pending: false };
            }
        }
        Some(render(numbering, nr.num_id, level, &counts.map(|c| c.shown)))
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
            let fmt = match numbering.level(num_id, i as u8).map_or(NumFormat::Decimal, |l| l.format.clone()) {
                // Legal numbering keeps leading zeros and levels without a number (measured in Word).
                f if !level.is_legal || matches!(f, NumFormat::DecimalZero | NumFormat::None | NumFormat::Bullet) => f,
                _ => NumFormat::Decimal,
            };
            out.push_str(&fmt.format(counts[i]));
            continue;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {

    #[test]
    fn word_number_formats() {
        let f = |name: &str, n| NumFormat::parse(name).format(n);
        assert_eq!((f("ordinal", 1), f("ordinal", 12), f("ordinal", 23)), ("1st".into(), "12th".into(), "23rd".into()));
        assert_eq!((f("cardinalText", 21), f("cardinalText", 105)), ("Twenty-one".into(), "One hundred five".into()));
        assert_eq!((f("ordinalText", 2), f("ordinalText", 20), f("ordinalText", 31)), ("Second".into(), "Twentieth".into(), "Thirty-first".into()));
        assert_eq!(f("decimalEnclosedCircle", 3), "③");
        assert_eq!((f("chineseCounting", 10), f("chineseCounting", 21), f("chineseCounting", 105)), ("十".into(), "二十一".into(), "一百〇五".into()));
        assert_eq!((f("ideographLegalTraditional", 10), f("ideographLegalTraditional", 11)), ("壹拾".into(), "壹拾壹".into()));
        assert_eq!((f("ideographTraditional", 2), f("russianLower", 29), f("hebrew1", 15)), ("乙".into(), "аа".into(), "טו".into()));
        assert_eq!((f("ideographZodiac", 11), f("koreanDigital2", 10), f("koreanDigital2", 20)), ("戍".into(), "一零".into(), "二零".into()));
        assert_eq!((f("arabicAbjad", 1), f("arabicAbjad", 3), f("arabicAbjad", 29)), ("أ".into(), "ج".into(), "أأ".into()));
        assert_eq!(f("someFutureFormat", 7), "7");
    }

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

    /// A level whose start is 0 counts 0, 1, 2 (zero is a value, not "not started"), and deeper
    /// levels not yet started show their start.
    #[test]
    fn zero_start_is_a_value() {
        let mut n = Numbering::default();
        let id = n.add_list(ListKind::Numbered);
        for lvl in n.abstracts[0].levels.iter_mut().take(2) {
            lvl.start = 0;
            lvl.format = NumFormat::Decimal;
        }
        let mut c = Counter::default();
        let at = |level| NumRef { num_id: id, level };
        assert_eq!(c.next(&n, at(0)).unwrap(), "0.");
        assert_eq!(c.next(&n, at(0)).unwrap(), "1.");
        assert_eq!(c.next(&n, at(1)).unwrap(), "0.");
        assert_eq!(c.next(&n, at(1)).unwrap(), "1.");
        assert_eq!(c.next(&n, at(0)).unwrap(), "2.");
        assert_eq!(c.next(&n, at(1)).unwrap(), "0.");
    }
}

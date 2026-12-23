//! The order text of both directions is seen in: the Unicode bidirectional algorithm, applied the
//! way Word does.
use std::borrow::Cow;
use std::ops::Range;

use quire_model::OBJ;

use crate::shape::{Cluster, Kind, ObjBox, Shaped};

/// The bidirectional character types (UAX #9), as far as they're told apart here.
#[derive(Clone, Copy, PartialEq)]
enum Class {
    Left,
    Right,
    ArabicLetter,
    Digit,
    ArabicDigit,
    /// `+` and `-`; `,`, `.`, `:` and `/`; `%`, currency signs and the like.
    Sign,
    Separator,
    Unit,
    Mark,
    Open,
    Close,
    Neutral,
}

fn class(c: char) -> Class {
    match c as u32 {
        0x30..=0x39 | 0x06F0..=0x06F9 | 0xB2 | 0xB3 | 0xB9 | 0x2070..=0x2079 | 0x2080..=0x2089 => Class::Digit,
        0x0600..=0x0605 | 0x0660..=0x0669 | 0x066B | 0x066C | 0x06DD => Class::ArabicDigit,
        0x2B | 0x2D | 0x207A | 0x207B | 0x2212 => Class::Sign,
        0x2C | 0x2E | 0x2F | 0x3A | 0xA0 | 0x060C | 0x202F | 0x2044 => Class::Separator,
        0x23..=0x25 | 0xA2..=0xA5 | 0xB0 | 0xB1 | 0x066A | 0x2030..=0x2034 | 0x20A0..=0x20CF => Class::Unit,
        0x0300..=0x036F | 0x0591..=0x05BD | 0x05BF | 0x05C1 | 0x05C2 | 0x05C4 | 0x05C5 | 0x05C7 | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06E7 | 0x06E8 | 0x06EA..=0x06ED | 0x200D | 0xFB1E | 0xFE00..=0xFE0F => Class::Mark,
        0x0606 | 0x0607 | 0x0609..=0x060F | 0x06DE | 0x06E9 | 0xFD3E | 0xFD3F => Class::Neutral,
        0x0608 | 0x061B..=0x07BF | 0x0860..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFE | 0x1EE00..=0x1EEFF => Class::ArabicLetter,
        0x0590..=0x085F | 0xFB1D..=0xFB4F | 0x200F | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF => Class::Right,
        0x200E => Class::Left,
        0x28 | 0x5B | 0x7B => Class::Open,
        0x29 | 0x5D | 0x7D => Class::Close,
        _ if c.is_alphanumeric() => Class::Left,
        _ => Class::Neutral,
    }
}

/// Whether any of `text` reads from right to left.
pub(crate) fn has_rtl(text: &str) -> bool {
    text.chars().any(|c| c >= '\u{590}' && matches!(class(c), Class::Right | Class::ArabicLetter))
}

/// The levels of characters on their own in a stretch of level 1 (`rtl`) or 0 (rules W1 to I2,
/// but brackets go by the text around them, and left to right if only one of a pair would).
fn levels(mut cs: Vec<Class>, rtl: bool) -> Vec<u8> {
    use Class::*;
    let own = if rtl { Right } else { Left };
    let n = cs.len();
    let mut open = Vec::new();
    let mut pairs = Vec::new();
    for (i, c) in cs.iter_mut().enumerate().filter(|(_, c)| matches!(c, Open | Close)) {
        match std::mem::replace(c, Neutral) {
            Open => open.push(i),
            _ => pairs.extend(open.pop().map(|from| (from, i))),
        }
    }
    let (mut before, mut strong) = (own, own);
    for i in 0..n {
        // (Marks go with their letter, digits after Arabic letters are Arabic ones.)
        if cs[i] == Mark {
            cs[i] = before;
        }
        if cs[i] == Digit && strong == ArabicLetter {
            cs[i] = ArabicDigit;
        }
        if matches!(cs[i], Left | Right | ArabicLetter) {
            strong = cs[i];
        }
        before = cs[i];
    }
    // One sign or separator within a number, and units beside one, are part of it.
    for i in 1..n.saturating_sub(1) {
        let (a, b) = (cs[i - 1], cs[i + 1]);
        if a == b && (cs[i] == Separator && matches!(a, Digit | ArabicDigit) || cs[i] == Sign && a == Digit) {
            cs[i] = a;
        }
    }
    for i in 1..n {
        if cs[i] == Unit && cs[i - 1] == Digit {
            cs[i] = Digit;
        }
    }
    for i in (0..n.saturating_sub(1)).rev() {
        if cs[i] == Unit && cs[i + 1] == Digit {
            cs[i] = Digit;
        }
    }
    strong = own;
    for c in &mut cs {
        match *c {
            Left | Right => strong = *c,
            ArabicLetter => (*c, strong) = (Right, Right),
            Digit if strong == Left => *c = Left,
            Sign | Separator | Unit | Mark => *c = Neutral,
            _ => {}
        }
    }
    // What's between two of one direction has it, numbers counting as right to left; else the stretch's.
    let side = |c: Class| if c == Left { Left } else { Right };
    let mut i = 0;
    while i < n {
        let from = i;
        while i < n && cs[i] == Neutral {
            i += 1;
        }
        if i > from {
            let a = if from > 0 { side(cs[from - 1]) } else { own };
            let b = if i < n { side(cs[i]) } else { own };
            cs[from..i].fill(if a == b { a } else { own });
        } else {
            i += 1;
        }
    }
    for (a, b) in pairs {
        if cs[a] != cs[b] {
            (cs[a], cs[b]) = (Left, Left);
        }
    }
    let level = |c| match (c, rtl) {
        (Left, false) => 0,
        (Right, _) => 1,
        _ => 2,
    };
    cs.into_iter().map(level).collect()
}

/// The places of a line's characters from left to right (rule L2).
fn visual_order(levels: &[u8]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..levels.len()).collect();
    for level in (1..=levels.iter().copied().max().unwrap_or(0)).rev() {
        let mut i = 0;
        while i < levels.len() {
            let from = i;
            while i < levels.len() && levels[i] >= level {
                i += 1;
            }
            order[from..i].reverse();
            i += usize::from(i == from);
        }
    }
    order
}

/// Sets the clusters' levels. Each stretch of runs with (or without) `w:rtl` is on its own: its
/// punctuation and spaces go in its direction, whatever is beside it, and a percent or currency
/// sign isn't part of the number in right-to-left ones (measured in Word).
pub(crate) fn set_levels(text: &str, rtl_runs: &[(Range<usize>, bool)], objects: &[ObjBox], clusters: &mut [Cluster]) {
    if !rtl_runs.iter().any(|r| r.1) && !has_rtl(text) && !objects.iter().any(|o| matches!(o, ObjBox::Text { text, .. } if has_rtl(text))) {
        return;
    }
    let mut runs = rtl_runs.iter().peekable();
    let mut from = 0;
    while let Some((range, rtl)) = runs.next() {
        let mut end = range.end;
        while let Some((next, _)) = runs.next_if(|r| r.1 == *rtl) {
            end = next.end;
        }
        let to = from + clusters[from..].partition_point(|c| (c.start as usize) < end);
        let stretch = &mut clusters[from..to];
        from = to;
        let mut classes = Vec::with_capacity(stretch.len());
        let mut starts = Vec::with_capacity(stretch.len());
        for c in stretch.iter() {
            starts.push(classes.len());
            match c.kind {
                Kind::Object(k) => classes.push(match objects.get(k as usize) {
                    Some(ObjBox::Text { text, .. }) => class(text.chars().find(|c| c.is_alphanumeric()).unwrap_or(OBJ)),
                    _ => Class::Neutral,
                }),
                Kind::Text => classes.extend(text[c.start as usize..c.end as usize].chars().map(|ch| match class(ch) {
                    Class::Unit if *rtl => Class::Neutral,
                    class => class,
                })),
                _ => classes.push(Class::Neutral),
            }
        }
        let levels = levels(classes, *rtl);
        for (c, at) in stretch.iter_mut().zip(starts) {
            c.level = levels.get(at).copied().unwrap_or(*rtl as u8);
            c.rtl_run = *rtl;
        }
    }
}

/// Puts a line's clusters `seg`, placed one after the other from the paragraph's start edge, where
/// they're seen: tabs and the spaces ending the line go in the paragraph's direction.
pub(crate) fn reorder(shaped: &Shaped, xs: &mut [f32], advs: &[f32], seg: Range<usize>, width: f32, bidi: bool, is_tab: impl Fn(&Cluster) -> bool) {
    let cl = &shaped.clusters;
    if seg.is_empty() || !bidi && cl[seg.clone()].iter().all(|c| c.level == 0) {
        return;
    }
    let text_end = seg.clone().rev().find(|&k| matches!(cl[k].kind, Kind::Text | Kind::Object(_))).map_or(seg.start, |k| k + 1);
    let level = |k: usize| match &cl[k] {
        c if k >= text_end || is_tab(c) => bidi as u8,
        // (Left-to-right runs are embedded in a right-to-left paragraph.)
        c if bidi && !c.rtl_run => c.level + 2,
        c => c.level,
    };
    let levels: Vec<u8> = seg.clone().map(level).collect();
    let end = seg.end - 1;
    let mut x = if bidi { width - xs[end] - advs[end] } else { xs[seg.start] };
    // The room before each, which is on the side it's read from.
    let room: Vec<f32> = seg.clone().map(|k| if k > seg.start { xs[k] - xs[k - 1] - advs[k - 1] } else { 0.0 }).collect();
    for i in visual_order(&levels) {
        let k = seg.start + i;
        let (before, after) = if levels[i] % 2 == 1 { (0.0, room[i]) } else { (room[i], 0.0) };
        xs[k] = x + before;
        x = xs[k] + advs[k] + after;
    }
}

/// `text` as renderers are to shape it, so that it runs right to left when it's to: they go by its
/// letters, so text without any is turned round.
pub(crate) fn drawn(text: &str, rtl: bool) -> Cow<'_, str> {
    if !rtl || has_rtl(text) {
        return text.into();
    }
    let mirror = |c| match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        c => c,
    };
    text.chars().rev().map(mirror).collect::<String>().into()
}

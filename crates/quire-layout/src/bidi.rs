//! The order text of both directions is seen in: the Unicode bidirectional algorithm, applied the
//! way Word does.
use std::borrow::Cow;
use std::ops::Range;

use quire_model::{COLUMN_BREAK, LINE_BREAK, OBJ, PAGE_BREAK};

use crate::shape::{Cluster, Kind, ObjBox, Order, Shaped};

/// The characters `w:dir` and `w:bdo` stand for: embeddings, their end and overrides.
pub(crate) const MARKS: [char; 5] = ['\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}'];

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
/// Numbers before any letter are as after an Arabic one if `arabic`.
fn levels(mut cs: Vec<Class>, rtl: bool, arabic: bool) -> Vec<u8> {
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
    let (mut before, mut strong) = (own, if arabic { ArabicLetter } else { own });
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

/// Text that's resolved on its own.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// Runs with (or without) `w:rtl`.
    Runs(bool),
    /// In an embedding of this level, which runs' own direction doesn't matter in, or all of one
    /// direction in an override.
    Scope(u8, bool),
    /// One of [`MARKS`], a tab or a break.
    Mark,
}

/// The parts of `text` and whether each is in a right-to-left run. The scopes are as measured in
/// Word: their end only counts before a left-to-right run, and what's in it is then in the
/// paragraph's direction. Tabs and breaks end them all.
fn parts(text: &str, rtl_runs: &[(Range<usize>, bool)], bidi: bool) -> Vec<(Range<usize>, Part, bool)> {
    let mut out: Vec<(Range<usize>, Part, bool)> = Vec::new();
    if !text.contains(MARKS) {
        return rtl_runs.iter().map(|(r, rtl)| (r.clone(), Part::Runs(*rtl), *rtl)).collect();
    }
    let ends = |c: char| matches!(c, '\t' | LINE_BREAK | PAGE_BREAK | COLUMN_BREAK);
    let mut scopes: Vec<(u8, bool)> = Vec::new();
    let mut overflow = 0usize;
    // The scopes opened in a left-to-right run of a right-to-left paragraph, which it ends.
    let mut in_run = false;
    // The direction of the runs that follow a scope's end.
    let mut after = None;
    let mut last = bidi;
    // Look past consecutive controls once, even when they span several runs.
    let mut following = rtl_runs
        .iter()
        .flat_map(|(range, rtl)| {
            text[range.clone()]
                .char_indices()
                .filter_map(move |(i, c)| (!MARKS.contains(&c)).then_some((range.start + i, *rtl)))
        })
        .peekable();
    for (range, rtl) in rtl_runs {
        let mut at = range.start;
        while at < range.end {
            let rest = &text[at..range.end];
            let c = rest.chars().next().unwrap();
            if !MARKS.contains(&c) && !ends(c) {
                let end = at + rest.find(|c| MARKS.contains(&c) || ends(c)).unwrap_or(rest.len());
                if in_run && *rtl {
                    scopes.clear();
                    overflow = 0;
                    in_run = false;
                }
                if after != Some(*rtl) {
                    after = None;
                }
                let part = match scopes.last() {
                    Some(&(level, forced)) => Part::Scope(level, forced),
                    None if after.is_some() => Part::Scope(bidi as u8, false),
                    None => Part::Runs(*rtl),
                };
                out.push((at..end, part, *rtl));
                last = *rtl;
                at = end;
                continue;
            }
            out.push((at..at + c.len_utf8(), Part::Mark, *rtl));
            at += c.len_utf8();
            while following.next_if(|&(i, _)| i < at).is_some() {}
            let next = following.peek().map(|&(_, rtl)| rtl);
            match c {
                c if ends(c) => {
                    scopes.clear();
                    overflow = 0;
                    (in_run, after, last) = (false, None, bidi);
                }
                '\u{202C}' if next == Some(!*rtl) => {}
                '\u{202C}' if overflow > 0 => overflow -= 1,
                '\u{202C}' => {
                    if scopes.pop().is_some() && scopes.is_empty() {
                        after = (!in_run).then_some(*rtl);
                        in_run = false;
                    }
                }
                _ => {
                    let right = matches!(c, '\u{202B}' | '\u{202E}');
                    if scopes.is_empty() {
                        // (It goes on from right-to-left text before it.)
                        if right && !bidi && last && next == Some(true) {
                            continue;
                        }
                        in_run = bidi && !last;
                    }
                    let level = scopes.last().map_or(if bidi { 2 } else { 0 }, |s| s.0);
                    // UAX #9 limits explicit levels to 125. Count ignored controls
                    // so their ends don't pop real scopes.
                    let new_level = level + if (level % 2 == 1) == right { 2 } else { 1 };
                    if overflow > 0 || new_level > 125 {
                        overflow += 1;
                    } else {
                        scopes.push((new_level, c >= '\u{202D}'));
                    }
                }
            }
        }
    }
    out
}

/// Sets the clusters' levels. Each stretch of runs with (or without) `w:rtl` is on its own: its
/// punctuation and spaces go in its direction, whatever is beside it. In right-to-left ones numbers
/// before any letter are as after a letter of the language (`lang` at a place in the text), Arabic
/// unless told, and only in Hebrew is a slash part of the number it's in (measured in Word).
pub(crate) fn set_levels<'a>(text: &str, rtl_runs: &[(Range<usize>, bool)], lang: impl Fn(usize) -> &'a str, bidi: bool, objects: &[ObjBox], clusters: &mut [Cluster]) {
    if !rtl_runs.iter().any(|r| r.1) && !has_rtl(text) && !text.contains(MARKS) && !objects.iter().any(|o| matches!(o, ObjBox::Text { text, .. } if has_rtl(text))) {
        return;
    }
    let parts = parts(text, rtl_runs, bidi);
    let mut from = 0;
    for stretch in parts.chunk_by(|a, b| (a.1, a.2) == (b.1, b.2)) {
        let end = stretch[stretch.len() - 1].0.end;
        let to = from + clusters[from..].partition_point(|c| (c.start as usize) < end);
        let part = stretch[0].1;
        let (base, forced) = match part {
            Part::Runs(rtl) => (rtl as u8, false),
            Part::Scope(level, forced) => (level, forced),
            Part::Mark => {
                from = to;
                continue;
            }
        };
        let rtl = base % 2 == 1;
        let stretch_clusters = &mut clusters[from..to];
        from = to;
        let mut classes = Vec::with_capacity(stretch_clusters.len());
        let mut starts = Vec::with_capacity(stretch_clusters.len());
        for c in stretch_clusters.iter() {
            starts.push(classes.len());
            match c.kind {
                Kind::Object(k) => classes.push(match objects.get(k as usize) {
                    Some(ObjBox::Text { text, .. }) => class(text.chars().find(|c| c.is_alphanumeric()).unwrap_or(OBJ)),
                    _ => Class::Neutral,
                }),
                Kind::Text => classes.extend(text[c.start as usize..c.end as usize].chars().map(|ch| match ch {
                    '/' if rtl && !lang(c.start as usize).starts_with("he") => Class::Neutral,
                    ch => class(ch),
                })),
                _ => classes.push(Class::Neutral),
            }
        }
        let strong: Vec<bool> = classes.iter().map(|c| matches!(c, Class::Left | Class::Right | Class::ArabicLetter | Class::Mark)).collect();
        let own_lang = lang(stretch[0].0.start);
        let arabic = rtl && (own_lang.is_empty() || own_lang.starts_with("ar"));
        let levels = levels(classes, rtl, arabic);
        for (c, at) in stretch_clusters.iter_mut().zip(starts) {
            let own = levels.get(at).copied().unwrap_or(rtl as u8);
            (c.level, c.rtl_run) = (base + own - rtl as u8, Some(rtl));
            if let Part::Scope(..) = part {
                c.rtl_run = None;
                if forced {
                    (c.level, c.order) = (base, Order::Forced);
                } else if rtl && own == 1 && !strong.get(at).copied().unwrap_or(false) && !stretch[0].2 {
                    // (What isn't letters in left-to-right runs stays as it is.)
                    c.order = Order::Written;
                }
            }
        }
    }
    // The marks don't come between their neighbours.
    let level = |c: &Cluster| {
        if bidi && c.rtl_run == Some(false) {
            c.level + 2
        } else {
            c.level
        }
    };
    let mark = |c: &Cluster| text[c.start as usize..].starts_with(MARKS);
    let mut i = 0;
    while i < clusters.len() {
        if !mark(&clusters[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < clusters.len() && mark(&clusters[i]) {
            i += 1;
        }
        let before = start.checked_sub(1).map(|k| level(&clusters[k]));
        let after = clusters.get(i).map(level);
        let near = before.into_iter().chain(after).min().unwrap_or(bidi as u8);
        for c in &mut clusters[start..i] {
            (c.level, c.rtl_run) = (near, None);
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
        c if bidi && c.rtl_run == Some(false) => c.level + 2,
        c => c.level,
    };
    let levels: Vec<u8> = seg.clone().map(level).collect();
    let end = seg.end - 1;
    let mut x = if bidi { width - xs[end] - advs[end] } else { xs[seg.start] };
    // The room before each, which is on the side it's read from.
    let room: Vec<f32> = seg.clone().map(|k| if k > seg.start { xs[k] - xs[k - 1] - advs[k - 1] } else { 0.0 }).collect();
    // Runs of different directions each have their own place, whatever is in them (measured in Word).
    let run = |i: usize| cl[seg.start + i].rtl_run.filter(|_| seg.start + i < text_end);
    let apart = |i: usize| i > 0 && matches!((run(i - 1), run(i)), (Some(a), Some(b)) if a != b);
    let mut spaced = Vec::with_capacity(levels.len());
    let mut places = Vec::with_capacity(levels.len());
    for (i, &level) in levels.iter().enumerate() {
        if apart(i) {
            spaced.push(bidi as u8);
            places.push(None);
        }
        spaced.push(level);
        places.push(Some(i));
    }
    let mut order: Vec<usize> = visual_order(&spaced).into_iter().filter_map(|i| places[i]).collect();
    let written = |i: usize| cl[seg.start + i].order == Order::Written && seg.start + i < text_end;
    for part in order.chunk_by_mut(|&a, &b| a == b + 1 && written(a) && written(b)) {
        if written(part[0]) {
            part.reverse();
        }
    }
    for i in order {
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

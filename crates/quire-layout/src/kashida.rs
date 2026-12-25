//! Lines justified by lengthening Arabic letters' joins (`w:jc` `lowKashida` and the like), all
//! measured in Word.
use std::ops::Range;

use crate::shape::{Cluster, DrawStyle, Kind, Shaped};

const TATWEEL: char = '\u{640}';

fn is_mark(c: char) -> bool {
    matches!(c, '\u{610}'..='\u{61A}' | '\u{64B}'..='\u{65F}' | '\u{670}' | '\u{6D6}'..='\u{6DC}' | '\u{6DF}'..='\u{6E4}' | '\u{6E7}' | '\u{6E8}' | '\u{6EA}'..='\u{6ED}')
}

/// Whether it joins the letter before it.
fn joins_back(c: char) -> bool {
    matches!(c, '\u{622}'..='\u{64A}' | '\u{66E}' | '\u{66F}' | '\u{671}'..='\u{673}' | '\u{675}'..='\u{6D3}' | '\u{6D5}' | '\u{6FA}'..='\u{6FC}' | '\u{6FF}' | '\u{750}'..='\u{77F}' | '\u{200D}')
}

/// Whether it joins the letter after it.
fn joins_on(c: char) -> bool {
    joins_back(c)
        && !matches!(c, 'آ' | 'أ' | 'ؤ' | 'إ' | 'ا' | 'ة' | 'د' | 'ذ' | 'ر' | 'ز' | 'و' | '\u{671}'..='\u{673}' | '\u{675}'..='\u{677}' | '\u{688}'..='\u{699}' | '\u{6C0}' | '\u{6C3}'..='\u{6CB}' | '\u{6CD}' | '\u{6CF}' | '\u{6D2}' | '\u{6D3}' | '\u{6D5}')
}

fn before(text: &str) -> Option<char> {
    text.chars().rev().find(|&c| !is_mark(c))
}

fn after(text: &str) -> Option<char> {
    text.chars().find(|&c| !is_mark(c))
}

/// Whether the letters on both sides of byte `at` are joined.
pub(crate) fn joined(text: &str, at: usize) -> bool {
    before(&text[..at]).is_some_and(joins_on) && after(&text[at..]).is_some_and(joins_back)
}

/// How soon a join is lengthened: 0 for the first.
#[derive(Clone, Copy, PartialEq)]
struct Join {
    /// After a tatweel in the text.
    tatweel: bool,
    /// After seen or sad.
    seen: bool,
    /// Before one of the letters of `last`, ending the joined letters.
    tall: bool,
    /// Its rank before Word 2013, where a word has one.
    rank: u8,
}

fn join(text: &str, at: usize) -> Option<Join> {
    if !joined(text, at) {
        return None;
    }
    let (prev, next) = (before(&text[..at])?, after(&text[at..])?);
    let alef = |c| matches!(c, 'ا' | 'أ' | 'إ' | 'آ' | 'ٱ');
    if prev == 'ل' && alef(next) {
        // (One shape.)
        return None;
    }
    let end = at
        + text[at..]
            .char_indices()
            .find(|&(_, c)| !is_mark(c))
            .map_or(0, |(i, c)| i + c.len_utf8());
    let last = !joined(text, end);
    let seen = matches!(
        prev,
        'س' | 'ش' | 'ص' | 'ض' | '\u{69A}'..='\u{69E}' | '\u{6FA}' | '\u{6FB}'
    );
    let ends = |c: &[char]| last && c.contains(&next);
    let first = ends(&['د', 'ذ', 'ه', 'ة', 'ۀ']);
    let second = last && alef(next) || ends(&['ب', 'ت', 'ث', 'پ', 'ك', 'ک', 'ل']);
    let rank = match next {
        _ if prev == TATWEEL => 0,
        _ if seen => 1,
        _ if first => 2,
        _ if second || ends(&['گ']) => 3,
        _ if ends(&['و', 'ؤ', 'ع', 'غ', 'ف', 'ق']) => 4,
        _ if ends(&['ر', 'ز', 'ژ', 'ي', 'ى', 'ی', 'ئ']) => 5,
        'ب' | 'ت' | 'ث' | 'پ' | 'ن' | 'ي' | 'ی' | 'ئ' if !last => 6,
        _ => 7,
    };
    Some(Join {
        tatweel: prev == TATWEEL,
        seen,
        tall: first || second,
        rank,
    })
}

/// The least a join is lengthened by in the style, from Word 2013 on and before.
fn unit(st: &DrawStyle) -> [f32; 2] {
    let name = st.metrics.unwrap_or(st.family).to_ascii_lowercase();
    let em = match name.as_str() {
        // Word inserts the face's full tatweel (5.94 pt at 13 pt) in legacy Persian text.
        "b nazanin" if st.bold => [0.457, 0.457],
        n if n.contains("calibri") || n.contains("carlito") => [0.166, 0.048],
        n if n.contains("times") || n.contains("serif") || n.contains("tinos") => [0.19, 0.2085],
        n if n.contains("tahoma") => [0.2335, 0.255],
        _ => [0.2085, 0.2085],
    };
    em.map(|em| em * st.size * st.scale_x)
}

/// The tatweels that fill `w` in the style, from the left: where each is.
pub(crate) fn tatweels(st: &DrawStyle, w: f32) -> impl Iterator<Item = f32> {
    let t = unit(st)[0];
    let n = (w / (t * 0.95)).ceil().max(1.0);
    (0..n as usize).map(move |i| i as f32 * (w - t) / (n - 1.0).max(1.0))
}

/// How `free` points are shared out among the clusters of a line from `range`: what each letter
/// is moved away from the one before it by (first) and each space widened by (second). `None`
/// without a join to lengthen.
pub(crate) fn spread(
    shaped: &Shaped,
    cl: &[Cluster],
    range: Range<usize>,
    stretches: impl Fn(usize) -> bool,
    free: f32,
    legacy: bool,
) -> Option<Vec<f32>> {
    let text = &*shaped.text;
    let start = range.start;
    let style = |k: usize| &shaped.styles[cl[k].style as usize];
    let joins: Vec<(usize, Join)> = (start + 1..range.end)
        .filter(|&k| {
            cl[k].kind == Kind::Text
                && cl[k - 1].kind == Kind::Text
                && cl[k].is_rtl()
                && cl[k].adv > 0.0
                && cl[k - 1].adv > 0.0
                && !style(k).hidden
        })
        .filter_map(|k| Some((k, join(text, cl[k].start as usize)?)))
        .collect();
    if joins.is_empty() {
        return None;
    }
    let spaces: Vec<usize> = range.clone().filter(|&k| stretches(k)).collect();
    let mut add = vec![0.0; range.len()];
    let mut left = free;
    if legacy {
        // One a word, the last ones first, each by a whole tatweel; all alike once every word has it.
        let mut words: Vec<(usize, u8)> = Vec::new();
        let mut from = start;
        for &(k, j) in &joins {
            let same = !words.is_empty() && (from..k).all(|k| cl[k].kind == Kind::Text);
            match words.last_mut() {
                Some(w) if same => {
                    if j.rank <= w.1 {
                        *w = (k, j.rank);
                    }
                }
                _ => words.push((k, j.rank)),
            }
            from = k;
        }
        if words.iter().map(|&(k, _)| unit(style(k))[1]).sum::<f32>() <= free {
            for &(k, _) in &words {
                add[k - start] = free / words.len() as f32;
            }
            return Some(add);
        }
        for &(k, _) in words.iter().rev() {
            let t = unit(style(k))[1];
            if t > left {
                break;
            }
            add[k - start] = t;
            left -= t;
        }
        for &k in &spaces {
            add[k - start] += left / spaces.len() as f32;
        }
        return Some(add);
    }
    // Each step fills some up to so much, all in proportion, before the next begins.
    let mut fill = |of: Vec<(usize, f32)>| {
        let room: f32 = of.iter().map(|o| o.1).sum();
        if room > 0.0 && left > 0.0 {
            let part = (left / room).min(1.0);
            for (k, w) in of {
                add[k - start] += w * part;
            }
            left -= room * part;
        }
    };
    let some = |which: fn(&Join) -> bool, units: f32| {
        joins
            .iter()
            .filter(|j| which(&j.1))
            .map(|&(k, _)| (k, units * unit(style(k))[0]))
            .collect::<Vec<_>>()
    };
    fill(some(|j| j.tatweel, 4.0));
    fill(some(|j| j.tatweel || j.seen, 4.0));
    let mut tall = some(|j| j.tall, 2.0);
    tall.extend(spaces.iter().map(|&k| (k, cl[k].adv / 2.0)));
    fill(tall);
    fill(some(|j| !j.tall, 2.0));
    let all = joins.iter().map(|j| j.0).chain(spaces);
    let n = all.clone().count() as f32;
    for k in all {
        add[k - start] += left / n;
    }
    Some(add)
}

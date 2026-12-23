//! The order text of both directions is seen in: the Unicode bidirectional algorithm, applied the
//! way Word does.
use std::borrow::Cow;
use std::ops::Range;

use quire_model::OBJ;
use unicode_bidi::{BidiClass, BidiDataSource, BidiInfo, HardcodedBidiData, Level};

use crate::shape::{Cluster, Kind, ObjBox, Shaped};

/// Whether any of `text` reads from right to left.
pub(crate) fn has_rtl(text: &str) -> bool {
    text.chars().any(|c| c >= '\u{590}' && matches!(HardcodedBidiData.bidi_class(c), BidiClass::R | BidiClass::AL))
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
        let mut plain = String::new();
        let mut starts = Vec::with_capacity(stretch.len());
        for c in stretch.iter() {
            starts.push(plain.len());
            match c.kind {
                Kind::Object(k) => plain.push(match objects.get(k as usize) {
                    Some(ObjBox::Text { text, .. }) => text.chars().find(|c| c.is_alphanumeric()).unwrap_or(OBJ),
                    _ => OBJ,
                }),
                Kind::Text => plain.extend(text[c.start as usize..c.end as usize].chars().map(|ch| match HardcodedBidiData.bidi_class(ch) {
                    BidiClass::ET if *rtl => OBJ,
                    BidiClass::B | BidiClass::S => ' ',
                    _ => ch,
                })),
                _ => plain.push(' '),
            }
        }
        let info = BidiInfo::new(&plain, Some(if *rtl { Level::rtl() } else { Level::ltr() }));
        for (c, at) in stretch.iter_mut().zip(starts) {
            c.level = info.levels.get(at).map_or(*rtl as u8, |l| l.number());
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
    let levels: Vec<Level> = seg.clone().map(|k| Level::new(level(k)).unwrap_or(Level::ltr())).collect();
    let end = seg.end - 1;
    let mut x = if bidi { width - xs[end] - advs[end] } else { xs[seg.start] };
    // The room before each, which is on the side it's read from.
    let room: Vec<f32> = seg.clone().map(|k| if k > seg.start { xs[k] - xs[k - 1] - advs[k - 1] } else { 0.0 }).collect();
    for i in BidiInfo::reorder_visual(&levels) {
        let k = seg.start + i;
        let (before, after) = if levels[i].is_rtl() { (0.0, room[i]) } else { (room[i], 0.0) };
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

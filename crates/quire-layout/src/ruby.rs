//! Text with its reading (furigana, bopomofo) over or beside it, as Word sets `w:ruby`.

use std::sync::Arc;

use quire_model::*;

use crate::math::Piece;
use crate::shape::{DrawStyle, ObjBox, ShapeInput, Shaper, VERTICAL_LEADING};

/// A piece of shaped text: its letters, their style, width, and height above and below the baseline.
struct Letter {
    text: Arc<str>,
    style: DrawStyle,
    w: f32,
    asc: f32,
    desc: f32,
}

fn letters(shaper: &mut Shaper, input: &ShapeInput, p: &Paragraph, rev: &Option<Arc<Revision>>) -> Vec<Letter> {
    let mut p = p.clone();
    for r in &mut p.runs {
        Arc::make_mut(&mut r.props).rev = rev.clone();
    }
    let s = shaper.shape(&ShapeInput { sources: &[], para: &p, ..*input });
    s.clusters
        .iter()
        .map(|c| Letter {
            text: s.text[c.start as usize..c.end as usize].replace(OBJ, "").into(),
            style: s.styles[c.style as usize].clone(),
            w: c.adv,
            asc: c.ascent,
            desc: c.descent,
        })
        .collect()
}

pub(crate) fn layout(shaper: &mut Shaper, input: &ShapeInput, r: &Ruby, rev: Option<Arc<Revision>>) -> ObjBox {
    let base = letters(shaper, input, &r.base, &rev);
    let text = letters(shaper, input, &r.text, &rev);
    let width = |l: &[Letter]| l.iter().map(|l| l.w).sum::<f32>();
    let height = |l: &[Letter]| l.iter().fold((0.0f32, 0.0f32), |(a, d), l| (a.max(l.asc), d.max(l.desc)));
    let (base_w, text_w) = (width(&base), width(&text));
    let ((mut asc, desc), (text_asc, text_desc)) = (height(&base), height(&text));
    let mut parts: Vec<(f32, f32, Piece)> = Vec::new();
    let mut end = (0.0, 0.0);
    let mut push = |x: f32, y: f32, l: &Letter| {
        if l.text.is_empty() || l.style.hidden {
            return;
        }
        // Letters that follow on are drawn together.
        match parts.last_mut() {
            Some((_, _, Piece::Text(t, st))) if end == (x, y) && *st == l.style => *t = format!("{t}{}", l.text).into(),
            _ => parts.push((x, y, Piece::Text(l.text.clone(), l.style.clone()))),
        }
        end = (x + l.w, y);
    };
    let w = if r.align == RubyAlign::RightVertical && !text.is_empty() {
        // The base's letters close up by a tenth of their size, and the reading runs down the middle
        // of a line of turned text beside them, centred on the base (measured in Word).
        let mut x = 0.0;
        for l in &base {
            push(x, 0.0, l);
            x += l.w - l.style.size * 0.1;
        }
        let col = text_asc + text_desc + text.iter().map(|l| l.style.size).fold(0.0, f32::max) * VERTICAL_LEADING * 2.0;
        let mut y = -(asc - desc) / 2.0 - text_w / 2.0;
        for l in &text {
            push(x + (col - l.w) / 2.0, y + (l.w + l.asc - l.desc) / 2.0, l);
            y += l.w;
        }
        x + col
    } else {
        let w = base_w.max(text_w);
        // What's narrower goes to the side or in the middle; only the reading is spread.
        let start = |own: f32| match r.align {
            RubyAlign::Left => 0.0,
            RubyAlign::Right => w - own,
            _ => (w - own) / 2.0,
        };
        let mut x = start(base_w);
        for l in &base {
            push(x, 0.0, l);
            x += l.w;
        }
        let n = text.len() as f32;
        let (mut x, gap) = match r.align {
            RubyAlign::DistributeLetter if text.len() > 1 => (0.0, (w - text_w) / (n - 1.0)),
            RubyAlign::DistributeSpace if text.len() > 1 => ((w - text_w) / n / 2.0, (w - text_w) / n),
            _ => (start(text_w), 0.0),
        };
        for l in &text {
            push(x, -r.raise, l);
            x += l.w + gap;
        }
        if !text.is_empty() {
            asc = asc.max(r.raise + text_asc);
        }
        w
    };
    ObjBox::Ruby { w, asc, desc, parts: Arc::new(parts) }
}

//! Linked text boxes: the text of the first runs on in the next ones (all measured in Word).

use crate::flow::layout_unpaged;
use crate::{Engine, Item};
use quire_model::numbering::Counter;
use quire_model::*;
use rustc_hash::FxHashMap;
use std::sync::Arc;

struct LinkedBox {
    part: ShapePart,
    /// Room for text: width and height in points.
    room: [f32; 2],
    next: Option<Arc<str>>,
    prev: Option<Arc<str>>,
}

/// The document's linked boxes by their names.
#[derive(Default)]
pub(crate) struct Chains(FxHashMap<Arc<str>, LinkedBox>);

impl Chains {
    pub(crate) fn of(doc: &Document) -> Chains {
        let mut chains = Chains::default();
        let mut order = Vec::new();
        chains.scan(&doc.body, &mut order);
        doc.header_footers.iter().for_each(|h| chains.scan(&h.blocks, &mut order));
        // Of several boxes linked to one, the last has it.
        for id in order {
            let Some(next) = chains.0[&id].next.clone().filter(|n| *n != id) else { continue };
            if let Some(b) = chains.0.get_mut(&next)
                && let Some(old) = b.prev.replace(id)
                && let Some(b) = chains.0.get_mut(&old)
            {
                b.next = None;
            }
        }
        chains
    }

    /// Whether a box has one after it.
    fn more(&self, id: &Arc<str>) -> bool {
        self.next(id).is_some()
    }

    fn next(&self, id: &Arc<str>) -> Option<&Arc<str>> {
        self.0.get(id)?.next.as_ref().filter(|n| self.0.get(*n).is_some_and(|b| b.prev.as_ref() == Some(id)))
    }

    /// Whether a box is one of several: it then keeps its size whatever its text.
    pub(crate) fn linked(&self, part: &ShapePart) -> bool {
        part.effects.link.as_ref().is_some_and(|l| self.more(&l.id) || self.0.get(&l.id).is_some_and(|b| b.prev.is_some()))
    }

    fn scan(&mut self, blocks: &[Block], order: &mut Vec<Arc<str>>) {
        for b in blocks {
            match b {
                Block::Para(p) => {
                    for o in &p.objects {
                        let Inline::Shape(d) = o else { continue };
                        for part in &d.parts {
                            if let Some(link) = &part.effects.link
                                && !self.0.contains_key(&link.id)
                            {
                                let (w, h) = d.size();
                                let (_, _, w, h) = text_box(part, d.is_vml(), 0.0, 0.0, w, h);
                                let room = if turned(part) { [h.max(4.0), w] } else { [w.max(4.0), h] };
                                self.0.insert(link.id.clone(), LinkedBox { part: part.clone(), room, next: Some(link.next.clone()), prev: None });
                                order.push(link.id.clone());
                            }
                        }
                    }
                }
                Block::Table(t) => t.rows.iter().flat_map(|r| &r.cells).for_each(|c| self.scan(&c.blocks, order)),
            }
        }
    }
}

/// What's in a linked box: the text from where it starts, the lists' count there, and whether
/// there's a box after it.
pub(crate) struct Share {
    pub blocks: Vec<Block>,
    pub counter: Counter,
    pub more: bool,
}

/// `None` for a box without others.
pub(crate) fn share(eng: &mut Engine, doc: &Document, part: &ShapePart) -> Option<Share> {
    let chains = eng.chains.clone();
    let id = &part.effects.link.as_ref().filter(|_| chains.linked(part))?.id;
    let boxes = &chains.0;
    let mut first = id;
    let mut seen = 1;
    while let Some(prev) = &boxes.get(first)?.prev {
        first = prev;
        seen += 1;
        if seen > boxes.len() {
            return None;
        }
    }
    // Texts of their own go one after the other, the last paragraph of one on into the next's.
    let mut blocks: Vec<Block> = Vec::new();
    let mut at = Some(first);
    while let Some(id) = at {
        let mut own = &boxes[id].part.text[..];
        if let (Some(Block::Para(a)), Some(Block::Para(b))) = (blocks.last_mut(), own.first()) {
            Arc::make_mut(a).append(b);
            own = &own[1..];
        }
        blocks.extend_from_slice(own);
        at = chains.next(id);
    }
    let mut counter = Counter::default();
    let mut at = first;
    while at != id && !blocks.is_empty() {
        let [width, height] = boxes[at].room;
        let part = &boxes[at].part;
        let width = if part.no_wrap { unwrapped_width(eng, doc, &blocks, width, &counter) } else { width };
        let mut items = Vec::new();
        let before = counter.clone();
        let direction = (eng.shaper.vertical, eng.shaper.upright);
        (eng.shaper.vertical, eng.shaper.upright) = (turned(part), turned(part) && part.effects.east_upright);
        layout_unpaged(eng, doc, &blocks, Story::Comment(u32::MAX), &Path::new(), width, &mut counter, None, None, &mut items);
        (eng.shaper.vertical, eng.shaper.upright) = direction;
        match cut(doc, &blocks, &mut items, height) {
            Some(cut) => {
                counter = before;
                blocks = cut.rest(doc, blocks, &mut counter);
            }
            None => blocks.clear(),
        }
        at = chains.next(at)?;
    }
    Some(Share { blocks, counter, more: chains.more(id) })
}

/// Where text goes on in the next box: the block, and the byte or row in it.
pub(crate) struct Cut {
    block: usize,
    at: usize,
    /// How far down it's cut.
    pub y: f32,
}

impl Cut {
    fn rest(&self, doc: &Document, mut blocks: Vec<Block>, counter: &mut Counter) -> Vec<Block> {
        let numbered = |b: &Block| b.as_para().and_then(|p| doc.styles.resolve_para(&p.props, &doc.numbering).numbering.flatten());
        for n in blocks[..self.block + (self.at > 0) as usize].iter().filter_map(numbered) {
            counter.next(&doc.numbering, n);
        }
        blocks.drain(..self.block);
        match blocks.first_mut() {
            Some(Block::Para(p)) if self.at > 0 => {
                let left = crate::para_props(doc, p, 0.0, 0).indent_left;
                let mut tail = Arc::make_mut(p).split_off(self.at);
                tail.props.indent_left = left.or(tail.props.indent_left);
                tail.props.indent_first = Some(0);
                tail.props.numbering = Some(None);
                (tail.props.space_before, tail.props.before_lines) = (Some(0), None);
                *p = Arc::new(tail);
            }
            Some(Block::Table(t)) => {
                Arc::make_mut(t).rows.drain(..self.at);
            }
            _ => {}
        }
        blocks
    }
}

/// Takes out of `items` what doesn't fit whole in `height`, but for a first line.
pub(crate) fn cut(doc: &Document, blocks: &[Block], items: &mut Vec<Item>, height: f32) -> Option<Cut> {
    let mut found: Option<Cut> = None;
    // Shading, borders and drawings can precede the first paragraph in the display list.
    let paras = items.iter().filter_map(|item| if let Item::Para(p) = item { Some(p) } else { None });
    for (n, p) in paras.enumerate() {
        let Some(i) = p.lines.clone().find(|&i| {
            let l = &p.layout.lines[i as usize];
            p.line_top(i as usize) + l.fit_height() > height + 0.05 && (n, i) != (0, p.lines.start)
        }) else {
            continue;
        };
        let block = p.path[0] as usize;
        found = Some(match blocks.get(block) {
            Some(Block::Table(_)) => {
                let row = p.path.get(1).map_or(0, |r| *r as usize);
                let top = |it: &Item| match it {
                    Item::Para(q) if q.path[0] as usize == block && q.path.get(1).is_some_and(|r| *r as usize >= row) => q.top(),
                    _ => f32::MAX,
                };
                // (A row that's all there is stays.)
                if row == 0 && block == 0 {
                    continue;
                }
                Cut { block, at: row, y: items.iter().map(top).fold(f32::MAX, f32::min) }
            }
            Some(Block::Para(q)) => {
                let whole = i == p.lines.start || block > 0 && doc.styles.resolve_para(&q.props, &doc.numbering).keep_lines == Some(true);
                let i = if whole { p.lines.start } else { i };
                Cut { block, at: if whole { 0 } else { p.layout.lines[i as usize].bytes.start as usize }, y: p.line_top(i as usize) }
            }
            _ => continue,
        });
        break;
    }
    let cut = found?;
    keep_above(items, cut.y, |p| {
        let block = p.path[0] as usize;
        block < cut.block || block == cut.block && p.path.get(1).is_some_and(|r| (*r as usize) < cut.at)
    });
    Some(cut)
}

/// Leaves out what starts at `y` or below, but for paragraphs that stay whole.
fn keep_above(items: &mut Vec<Item>, y: f32, whole: impl Fn(&crate::ParaPlace) -> bool) {
    items.retain_mut(|item| match item {
        Item::Para(p) => {
            if !whole(p) {
                p.lines.end = p.lines.clone().find(|&i| p.line_top(i as usize) >= y - 0.05).unwrap_or(p.lines.end);
            }
            !p.lines.is_empty()
        }
        Item::Rect { y: top, h, .. } | Item::Pattern { y: top, h, .. } | Item::Line { y: top, h, .. } => {
            let stays = *top < y + 0.05;
            *h = h.min((y - *top).max(1.0));
            stays
        }
        Item::Image { y: top, .. } | Item::Shape { y: top, .. } => *top < y,
        Item::Label { baseline, .. } => *baseline < y,
        Item::Clip(_) => true,
    });
}

pub(crate) fn turned(part: &ShapePart) -> bool {
    (part.text_rot - 90.0).abs() < 0.5 || (part.text_rot - 270.0).abs() < 0.5
}

/// Replay and display must wrap the same text at the same width to agree on the cut.
pub(crate) fn unwrapped_width(eng: &mut Engine, doc: &Document, blocks: &[Block], width: f32, counter: &Counter) -> f32 {
    let mut probe = Vec::new();
    layout_unpaged(eng, doc, blocks, Story::Comment(u32::MAX), &Path::new(), 20_000.0, &mut counter.clone(), None, None, &mut probe);
    let tw = probe.iter().filter_map(|it| if let Item::Para(pp) = it { Some(pp.layout.lines.iter().map(|l| l.right - l.left).fold(0.0f32, f32::max)) } else { None }).fold(0.0f32, f32::max);
    (tw + 1.0).max(width)
}

/// Where a part's text goes in it, in a drawing at `(x, y)` of `w` by `h`: left, top, width, height.
pub(crate) fn text_box(part: &ShapePart, vml: bool, x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let [rx, ry, rw, rh] = part.rect;
    let (mut px, mut py, mut pw, mut ph) = (x + rx * w, y + ry * h, rw * w, rh * h);
    if let Some([l, t, r, b]) = crate::geom::text_rect(part, vml, pw, ph) {
        px += l * pw;
        py += t * ph;
        pw *= r - l;
        ph *= b - t;
    }
    let half = if part.line.is_some() { part.line_w / 2.0 } else { 0.0 };
    let ins = part.insets.map(|i| i + half);
    (px + ins[0], py + ins[1], pw - ins[0] - ins[2], ph - ins[1] - ins[3])
}

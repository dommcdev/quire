//! The space above and below HTML blocks (`w:div`), which their first and last paragraphs have (all
//! measured in Word, the same in modes 11, 14 and 15).

use crate::para::ParaGeom;
use quire_model::units::Twips;
use quire_model::*;
use rustc_hash::FxHashMap;

/// What a paragraph has of the margins of the HTML blocks that start or end with it, in twips.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct Edges {
    top: Twips,
    bottom: Twips,
    /// It starts or ends its story or cell, where automatic spacing is left out.
    first: bool,
    last: bool,
}

impl Edges {
    /// The larger of a margin and the paragraph's own space counts.
    pub(crate) fn apply(self, p: &ParaProps, g: &mut ParaGeom) {
        let side = |margin: Twips, own: &mut f32, auto: &mut bool, asked: bool, end: bool| {
            // (Paragraphs with automatic spacing where the document turns that off have just their own.)
            if margin <= 0 || asked && !*auto {
                return;
            }
            let margin = units::twips_to_pt(margin);
            if *auto && end {
                (*own, *auto) = (margin, false);
            } else if margin >= *own {
                (*own, *auto) = (margin, false);
            }
        };
        side(self.top, &mut g.before, &mut g.before_auto, p.before_auto == Some(true), self.first);
        side(self.bottom, &mut g.after, &mut g.after_auto, p.after_auto == Some(true), self.last);
    }
}

/// Paragraphs by their revision. Blocks go on through the cells and row ends of tables.
pub(crate) fn edges(doc: &Document) -> FxHashMap<u64, Edges> {
    let mut walk = Walk { doc, out: FxHashMap::default(), around: Vec::new(), above: None, last: false };
    if doc.settings.divs.iter().all(|d| d.margins[2] <= 0 && d.margins[3] <= 0) {
        return walk.out;
    }
    walk.story(&doc.body);
    doc.header_footers.iter().for_each(|h| walk.story(&h.blocks));
    doc.footnotes.iter().chain(doc.endnotes.iter()).for_each(|n| walk.story(&n.blocks));
    walk.out
}

struct Walk<'a> {
    doc: &'a Document,
    out: FxHashMap<u64, Edges>,
    /// The blocks around the paragraph or row end before, and its revision if it's a paragraph.
    around: Vec<&'a Div>,
    above: Option<u64>,
    /// It's the last in its cell.
    last: bool,
}

impl<'a> Walk<'a> {
    fn story(&mut self, blocks: &'a [Block]) {
        self.blocks(blocks);
        self.step(&None, None);
    }

    fn blocks(&mut self, blocks: &'a [Block]) {
        for (i, b) in blocks.iter().enumerate() {
            match b {
                Block::Para(p) => {
                    self.step(&p.props.extra, Some(p.rev));
                    if let Some(e) = self.out.get_mut(&p.rev) {
                        e.first = i == 0;
                    }
                    self.last = i + 1 == blocks.len();
                }
                Block::Table(t) => {
                    for r in &t.rows {
                        r.cells.iter().for_each(|c| self.blocks(&c.blocks));
                        self.step(&r.props.extra, None);
                    }
                }
            }
        }
    }

    /// On to the next paragraph, or a row's end.
    fn step(&mut self, extra: &Extra, para: Option<u64>) {
        let around: Vec<&Div> = self.doc.settings.divs_of(extra).collect();
        // Margins at the same place don't add up: the largest counts.
        let most = |these: &[&Div], others: &[&Div], side: usize| {
            these.iter().filter(|d| !others.iter().any(|o| o.id == d.id)).map(|d| d.margins[side]).max().unwrap_or(0).max(0)
        };
        let (bottom, top) = (most(&self.around, &around, 3), most(&around, &self.around, 2));
        if let Some(rev) = self.above.filter(|_| bottom > 0) {
            let e = self.out.entry(rev).or_default();
            (e.bottom, e.last) = (bottom, self.last);
        }
        if let Some(rev) = para.filter(|_| top > 0) {
            self.out.entry(rev).or_default().top = top;
        }
        (self.around, self.above) = (around, para);
    }
}

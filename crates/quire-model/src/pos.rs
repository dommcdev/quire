//! Positions: a story, a path of indices down to a paragraph, and a byte offset in it.
//!
//! Paths: `[b]` is top-level block `b`; `[b, r, c, b2]` is block `b2` of cell `c` in row `r` of the
//! table at `b`, and so on for nested tables. Comparing paths lexicographically is document order.

use std::sync::Arc;

use smallvec::SmallVec;

use crate::doc::*;

pub type Path = SmallVec<[u32; 4]>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Story {
    #[default]
    Body,
    /// Index into `Document::header_footers`.
    HeaderFooter(u32),
    Footnote(u32),
    Endnote(u32),
    Comment(u32),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Pos {
    pub story: Story,
    pub path: Path,
    pub offset: u32,
}

impl Pos {
    pub fn new(story: Story, path: Path, offset: usize) -> Pos {
        Pos {
            story,
            path,
            offset: offset as u32,
        }
    }

    pub fn body(path: &[u32], offset: usize) -> Pos {
        Pos {
            story: Story::Body,
            path: path.into(),
            offset: offset as u32,
        }
    }

    pub fn at(&self, offset: usize) -> Pos {
        Pos {
            offset: offset as u32,
            ..self.clone()
        }
    }

    pub fn same_para(&self, o: &Pos) -> bool {
        self.story == o.story && self.path == o.path
    }

    pub fn off(&self) -> usize {
        self.offset as usize
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Selection {
    pub anchor: Pos,
    pub focus: Pos,
}

impl Selection {
    pub fn caret(p: Pos) -> Selection {
        Selection {
            anchor: p.clone(),
            focus: p,
        }
    }

    pub fn is_collapsed(&self) -> bool {
        self.anchor == self.focus
    }

    /// (start, end) in document order.
    pub fn ordered(&self) -> (&Pos, &Pos) {
        if self.anchor <= self.focus {
            (&self.anchor, &self.focus)
        } else {
            (&self.focus, &self.anchor)
        }
    }

    pub fn start(&self) -> &Pos {
        self.ordered().0
    }

    pub fn end(&self) -> &Pos {
        self.ordered().1
    }
}

impl Document {
    /// The body, headers/footers and notes (stories comments can mark).
    pub fn stories(&self) -> Vec<Story> {
        let mut v = vec![Story::Body];
        v.extend((0..self.header_footers.len() as u32).map(Story::HeaderFooter));
        v.extend(self.footnotes.iter().map(|n| Story::Footnote(n.id)));
        v.extend(self.endnotes.iter().map(|n| Story::Endnote(n.id)));
        v
    }

    pub fn story(&self, s: Story) -> Option<&Vec<Block>> {
        match s {
            Story::Body => Some(&self.body),
            Story::HeaderFooter(i) => self.header_footers.get(i as usize).map(|h| &h.blocks),
            Story::Footnote(id) => self
                .footnotes
                .iter()
                .find(|n| n.id == id)
                .map(|n| &n.blocks),
            Story::Endnote(id) => self.endnotes.iter().find(|n| n.id == id).map(|n| &n.blocks),
            Story::Comment(id) => self.comments.iter().find(|n| n.id == id).map(|n| &n.blocks),
        }
    }

    pub fn story_mut(&mut self, s: Story) -> Option<&mut Vec<Block>> {
        match s {
            Story::Body => Some(&mut self.body),
            Story::HeaderFooter(i) => Arc::make_mut(&mut self.header_footers)
                .get_mut(i as usize)
                .map(|h| &mut h.blocks),
            Story::Footnote(id) => Arc::make_mut(&mut self.footnotes)
                .iter_mut()
                .find(|n| n.id == id)
                .map(|n| &mut n.blocks),
            Story::Endnote(id) => Arc::make_mut(&mut self.endnotes)
                .iter_mut()
                .find(|n| n.id == id)
                .map(|n| &mut n.blocks),
            Story::Comment(id) => Arc::make_mut(&mut self.comments)
                .iter_mut()
                .find(|n| n.id == id)
                .map(|n| &mut n.blocks),
        }
    }

    /// The paragraph at `path` in `story`.
    pub fn para(&self, story: Story, path: &[u32]) -> Option<&Paragraph> {
        let blocks = self.story(story)?;
        match block_at(blocks, path)? {
            Block::Para(p) => Some(p),
            Block::Table(_) => None,
        }
    }

    pub fn para_at(&self, pos: &Pos) -> Option<&Paragraph> {
        self.para(pos.story, &pos.path)
    }

    /// Mutable paragraph at `path`, copying shared `Arc`s on the way down and bumping the
    /// revision of every table it sits in and of the paragraph itself.
    pub fn para_mut(&mut self, story: Story, path: &[u32]) -> Option<&mut Paragraph> {
        let blocks = self.story_mut(story)?;
        match block_at_mut(blocks, path)? {
            Block::Para(p) => {
                let p = Arc::make_mut(p);
                p.touch();
                Some(p)
            }
            Block::Table(_) => None,
        }
    }

    /// The block list containing the block at `path` (its parent container) and the index in it.
    pub fn container_mut(
        &mut self,
        story: Story,
        path: &[u32],
    ) -> Option<(&mut Vec<Block>, usize)> {
        let (last, parent) = path.split_last()?;
        let blocks = self.story_mut(story)?;
        let list = container_at_mut(blocks, parent)?;
        Some((list, *last as usize))
    }

    pub fn container(&self, story: Story, path: &[u32]) -> Option<(&[Block], usize)> {
        let (last, parent) = path.split_last()?;
        let blocks = self.story(story)?;
        let list = container_at(blocks, parent)?;
        Some((list, *last as usize))
    }

    /// Every paragraph path in `story`, in document order.
    pub fn para_paths(&self, story: Story) -> Vec<Path> {
        let mut out = Vec::new();
        if let Some(blocks) = self.story(story) {
            collect_paths(blocks, &mut Path::new(), &mut out);
        }
        out
    }

    /// The first paragraph of a story.
    pub fn story_start(&self, story: Story) -> Pos {
        let blocks = self.story(story).map(|b| b.as_slice()).unwrap_or(&[]);
        let mut path = Path::new();
        first_para_path(blocks, &mut path);
        Pos {
            story,
            path,
            offset: 0,
        }
    }

    /// The end of a story's last paragraph.
    pub fn story_end(&self, story: Story) -> Pos {
        let blocks = self.story(story).map(|b| b.as_slice()).unwrap_or(&[]);
        let mut path = Path::new();
        last_para_path(blocks, &mut path);
        let len = self.para(story, &path).map_or(0, |p| p.len());
        Pos {
            story,
            path,
            offset: len as u32,
        }
    }

    /// The paragraph after `path` in document order (descending into tables).
    pub fn next_para(&self, story: Story, path: &[u32]) -> Option<Path> {
        let blocks = self.story(story)?;
        next_para_path(blocks, path)
    }

    pub fn prev_para(&self, story: Story, path: &[u32]) -> Option<Path> {
        let blocks = self.story(story)?;
        prev_para_path(blocks, path)
    }

    /// Clamps a position to a valid paragraph and char boundary.
    pub fn clamp(&self, pos: &Pos) -> Pos {
        if let Some(p) = self.para_at(pos) {
            let mut off = pos.off().min(p.len());
            while !p.text.is_char_boundary(off) {
                off -= 1;
            }
            return pos.at(off);
        }
        // The path went stale: fall back to the nearest paragraph at or before it.
        let paths = self.para_paths(pos.story);
        let i = paths.partition_point(|p| p.as_slice() <= pos.path.as_slice());
        match paths.get(i.saturating_sub(1)).or(paths.first()) {
            Some(path) => {
                let len = self.para(pos.story, path).map_or(0, |p| p.len());
                Pos {
                    story: pos.story,
                    path: path.clone(),
                    offset: (pos.off().min(len)) as u32,
                }
            }
            None => self.story_start(Story::Body),
        }
    }
}

pub fn block_at<'a>(blocks: &'a [Block], path: &[u32]) -> Option<&'a Block> {
    let (&first, rest) = path.split_first()?;
    let b = blocks.get(first as usize)?;
    if rest.is_empty() {
        return Some(b);
    }
    let Block::Table(t) = b else { return None };
    let [r, c, tail @ ..] = rest else { return None };
    let cell = t.rows.get(*r as usize)?.cells.get(*c as usize)?;
    block_at(&cell.blocks, tail)
}

pub fn block_at_mut<'a>(blocks: &'a mut [Block], path: &[u32]) -> Option<&'a mut Block> {
    let (&first, rest) = path.split_first()?;
    let b = blocks.get_mut(first as usize)?;
    if rest.is_empty() {
        return Some(b);
    }
    let Block::Table(t) = b else { return None };
    let [r, c, tail @ ..] = rest else { return None };
    let t = Arc::make_mut(t);
    t.touch();
    let cell = t.rows.get_mut(*r as usize)?.cells.get_mut(*c as usize)?;
    block_at_mut(&mut cell.blocks, tail)
}

/// The block list at container path `parent` (`[]` = the story; `[b, r, c]` = a cell).
pub fn container_at_mut<'a>(
    blocks: &'a mut Vec<Block>,
    parent: &[u32],
) -> Option<&'a mut Vec<Block>> {
    if parent.is_empty() {
        return Some(blocks);
    }
    let [b, r, c, tail @ ..] = parent else {
        return None;
    };
    let Block::Table(t) = blocks.get_mut(*b as usize)? else {
        return None;
    };
    let t = Arc::make_mut(t);
    t.touch();
    let cell = t.rows.get_mut(*r as usize)?.cells.get_mut(*c as usize)?;
    container_at_mut(&mut cell.blocks, tail)
}

pub fn container_at<'a>(blocks: &'a [Block], parent: &[u32]) -> Option<&'a [Block]> {
    if parent.is_empty() {
        return Some(blocks);
    }
    let [b, r, c, tail @ ..] = parent else {
        return None;
    };
    let Block::Table(t) = blocks.get(*b as usize)? else {
        return None;
    };
    let cell = t.rows.get(*r as usize)?.cells.get(*c as usize)?;
    container_at(&cell.blocks, tail)
}

fn collect_paths(blocks: &[Block], prefix: &mut Path, out: &mut Vec<Path>) {
    for (i, b) in blocks.iter().enumerate() {
        prefix.push(i as u32);
        match b {
            Block::Para(_) => out.push(prefix.clone()),
            Block::Table(t) => {
                for (r, row) in t.rows.iter().enumerate() {
                    for (c, cell) in row.cells.iter().enumerate() {
                        prefix.push(r as u32);
                        prefix.push(c as u32);
                        collect_paths(&cell.blocks, prefix, out);
                        prefix.pop();
                        prefix.pop();
                    }
                }
            }
        }
        prefix.pop();
    }
}

pub fn first_para_path(blocks: &[Block], path: &mut Path) -> bool {
    for (i, b) in blocks.iter().enumerate() {
        path.push(i as u32);
        match b {
            Block::Para(_) => return true,
            Block::Table(t) => {
                for (r, row) in t.rows.iter().enumerate() {
                    for (c, cell) in row.cells.iter().enumerate() {
                        path.push(r as u32);
                        path.push(c as u32);
                        if first_para_path(&cell.blocks, path) {
                            return true;
                        }
                        path.pop();
                        path.pop();
                    }
                }
            }
        }
        path.pop();
    }
    false
}

pub fn last_para_path(blocks: &[Block], path: &mut Path) -> bool {
    for (i, b) in blocks.iter().enumerate().rev() {
        path.push(i as u32);
        match b {
            Block::Para(_) => return true,
            Block::Table(t) => {
                for (r, row) in t.rows.iter().enumerate().rev() {
                    for (c, cell) in row.cells.iter().enumerate().rev() {
                        path.push(r as u32);
                        path.push(c as u32);
                        if last_para_path(&cell.blocks, path) {
                            return true;
                        }
                        path.pop();
                        path.pop();
                    }
                }
            }
        }
        path.pop();
    }
    false
}

/// Next paragraph after `path`: the next block in its container (descending to its first
/// paragraph), else the next cell, else after the enclosing table.
pub fn next_para_path(blocks: &[Block], path: &[u32]) -> Option<Path> {
    let mut path: Path = path.into();
    loop {
        let last = path.pop()?;
        let container = container_at(blocks, &path)?;
        // Following siblings in this container.
        for j in (last as usize + 1)..container.len() {
            let mut p = path.clone();
            p.push(j as u32);
            let mut sub = Path::new();
            if first_para_path(std::slice::from_ref(&container[j]), &mut sub) {
                p.extend(sub.iter().skip(1).copied());
                return Some(p);
            }
        }
        // Container exhausted: if it's a cell, try the following cells of the table.
        if path.is_empty() {
            return None;
        }
        let c = path.pop()?;
        let r = path.pop()?;
        let tb = *path.last()?;
        let parent: Path = path[..path.len() - 1].into();
        let list = container_at(blocks, &parent)?;
        let Block::Table(t) = &list[tb as usize] else {
            return None;
        };
        let mut cells = Vec::new();
        for (ri, row) in t.rows.iter().enumerate() {
            for ci in 0..row.cells.len() {
                cells.push((ri as u32, ci as u32));
            }
        }
        let k = cells.iter().position(|&x| x == (r, c))?;
        for &(ri, ci) in &cells[k + 1..] {
            let cell = &t.rows[ri as usize].cells[ci as usize];
            let mut sub = Path::new();
            if first_para_path(&cell.blocks, &mut sub) {
                let mut p = path.clone();
                p.push(ri);
                p.push(ci);
                p.extend(sub);
                return Some(p);
            }
        }
        // After the table: continue from the table block itself.
    }
}

pub fn prev_para_path(blocks: &[Block], path: &[u32]) -> Option<Path> {
    let mut path: Path = path.into();
    loop {
        let last = path.pop()?;
        let container = container_at(blocks, &path)?;
        for j in (0..last as usize).rev() {
            let mut p = path.clone();
            p.push(j as u32);
            let mut sub = Path::new();
            if last_para_path(std::slice::from_ref(&container[j]), &mut sub) {
                p.extend(sub.iter().skip(1).copied());
                return Some(p);
            }
        }
        if path.is_empty() {
            return None;
        }
        let c = path.pop()?;
        let r = path.pop()?;
        let tb = *path.last()?;
        let parent: Path = path[..path.len() - 1].into();
        let list = container_at(blocks, &parent)?;
        let Block::Table(t) = &list[tb as usize] else {
            return None;
        };
        let mut cells = Vec::new();
        for (ri, row) in t.rows.iter().enumerate() {
            for ci in 0..row.cells.len() {
                cells.push((ri as u32, ci as u32));
            }
        }
        let k = cells.iter().position(|&x| x == (r, c))?;
        for &(ri, ci) in cells[..k].iter().rev() {
            let cell = &t.rows[ri as usize].cells[ci as usize];
            let mut sub = Path::new();
            if last_para_path(&cell.blocks, &mut sub) {
                let mut p = path.clone();
                p.push(ri);
                p.push(ci);
                p.extend(sub);
                return Some(p);
            }
        }
    }
}

//! Word reads a document in stretches of about 512 characters, and joins neighbouring runs of the
//! same formatting only within one (`docs/research/word-text.md`, "Stretches"). Text prints a
//! little differently where runs meet, so runs that start a stretch stay runs of their own.

use std::collections::HashSet;

use quire_place::pdf::Stretches;

use super::{REL_HYPERLINK, Rel};
use crate::xml::{El, Node};

pub(super) struct Stretch {
    /// None after something whose length in Word isn't known.
    at: Option<Stretches>,
    /// The runs of the block being read that start a stretch, by address.
    starts: HashSet<usize>,
    /// The fields that are open: their instruction, and whether their result has begun.
    fields: Vec<(String, bool)>,
}

/// Something whose length in Word isn't known.
struct Unknown;

/// Whether a field's instruction is one of these.
fn is(instruction: &str, names: &[&str]) -> bool {
    instruction.split_whitespace().next().is_some_and(|i| names.iter().any(|n| i.eq_ignore_ascii_case(n)))
}

type Known = Result<(), Unknown>;

fn len(text: &str) -> usize {
    text.encode_utf16().count()
}

impl Stretch {
    pub(super) fn new() -> Self {
        Self { at: Some(Stretches::default()), starts: HashSet::new(), fields: Vec::new() }
    }

    pub(super) fn starts_at(&self, run: &El) -> bool {
        !self.starts.is_empty() && self.starts.contains(&(run as *const El as usize))
    }

    /// Counts a block of the document's body, before it's read.
    pub(super) fn pass(&mut self, block: &El, rels: &[Rel]) {
        self.starts.clear();
        if self.at.is_some() && self.block(block, rels).is_err() {
            self.at = None;
        }
    }

    fn run(&mut self, len: usize) -> bool {
        self.at.as_mut().is_some_and(|s| s.run(len))
    }

    fn blocks(&mut self, parent: &El, rels: &[Rel]) -> Known {
        parent.elements().try_for_each(|e| self.block(e, rels))
    }

    fn block(&mut self, e: &El, rels: &[Rel]) -> Known {
        match e.name.as_str() {
            "w:p" => {
                self.inline(e, rels)?;
                // (Saving takes links and references that go on apart, and paragraph marks from
                // instructions.)
                match self.fields.as_slice() {
                    [] => {}
                    [(i, true)] if !is(i, &["HYPERLINK", "REF", "PAGEREF"]) => {}
                    _ => return Err(Unknown),
                }
                self.run(1);
            }
            "w:tbl" => {
                for row in e.elements() {
                    match row.name.as_str() {
                        "w:tr" => {
                            let mut cells = 0;
                            for cell in row.elements() {
                                match cell.name.as_str() {
                                    "w:tc" => self.blocks(cell, rels)?,
                                    "w:sdt" | "w:customXml" | "w:ins" | "w:del" => return Err(Unknown),
                                    _ => continue,
                                }
                                cells += 1;
                            }
                            // The row's end.
                            self.run(1 + cells);
                        }
                        "w:sdt" | "w:customXml" | "w:ins" | "w:del" => return Err(Unknown),
                        _ => {}
                    }
                }
            }
            "w:sdt" => {
                self.run(1);
                if let Some(c) = e.child("w:sdtContent") {
                    self.blocks(c, rels)?;
                }
                self.run(1);
            }
            "w:altChunk" | "w:br" | "m:oMathPara" => return Err(Unknown),
            "w:ins" | "w:moveTo" | "w:customXml" | "w:smartTag" => self.blocks(e, rels)?,
            _ => {}
        }
        Ok(())
    }

    fn inline(&mut self, parent: &El, rels: &[Rel]) -> Known {
        // (Saving splits a run at a bookmark, which mustn't look like two that were there.)
        let mut marked = false;
        for e in parent.elements() {
            if matches!(e.name.as_str(), "w:bookmarkStart" | "w:bookmarkEnd") {
                marked = true;
                continue;
            }
            let after_mark = std::mem::take(&mut marked);
            match e.name.as_str() {
                "w:r" => {
                    let len = run_len(e)?;
                    self.field_marks(e)?;
                    if len > 0 && self.run(len) && !after_mark {
                        self.starts.insert(e as *const El as usize);
                    }
                }
                "w:hyperlink" => self.field(hyperlink_len(e, rels), e, rels)?,
                "w:fldSimple" => self.field(len(e.attr("w:instr").unwrap_or("")), e, rels)?,
                "w:sdt" => {
                    self.run(1);
                    if let Some(c) = e.child("w:sdtContent") {
                        self.inline(c, rels)?;
                    }
                    self.run(1);
                }
                "m:oMath" => {
                    self.run(1);
                    for r in e.elements() {
                        if r.name != "m:r" {
                            return Err(Unknown);
                        }
                        self.run(r.children_named("m:t").map(|t| len(&t.text())).sum());
                    }
                    self.run(1);
                }
                "w:ins" | "w:del" | "w:moveTo" | "w:moveFrom" | "w:smartTag" | "w:customXml" => self.inline(e, rels)?,
                "w:p" | "w:tbl" | "w:br" | "w:sym" | "w:dir" | "w:bdo" | "m:oMathPara" | "w:subDoc" => return Err(Unknown),
                _ => {}
            }
        }
        Ok(())
    }

    /// Follows the fields made of runs. Most of those in another's result lose their marks in saving.
    fn field_marks(&mut self, run: &El) -> Known {
        for c in run.elements() {
            match (c.name.as_str(), c.attr("w:fldCharType")) {
                ("w:fldChar", Some("begin")) => self.fields.push(Default::default()),
                ("w:fldChar", Some("separate")) => self.fields.last_mut().into_iter().for_each(|f| f.1 = true),
                ("w:fldChar", Some("end")) => {
                    let field = self.fields.pop();
                    if let (Some((outer, true)), Some((i, _))) = (self.fields.last(), field)
                        && !(is(outer, &["TOC", "INDEX", "BIBLIOGRAPHY", "HYPERLINK"]) && is(&i, &["REF", "PAGEREF"]))
                    {
                        return Err(Unknown);
                    }
                }
                ("w:instrText", _) => self.fields.last_mut().into_iter().for_each(|f| f.0 += &c.text()),
                _ => {}
            }
        }
        Ok(())
    }

    /// A field's three marks, its instruction and its result.
    fn field(&mut self, instruction: usize, result: &El, rels: &[Rel]) -> Known {
        self.run(1);
        self.run(instruction);
        self.run(1);
        self.inline(result, rels)?;
        self.run(1);
        Ok(())
    }
}

/// The length of the field a `w:hyperlink` stands for.
fn hyperlink_len(e: &El, rels: &[Rel]) -> usize {
    let target = e.attr("r:id").and_then(|id| rels.iter().find(|r| r.id == id && r.ty == REL_HYPERLINK));
    let quoted = |switch: &str, s: Option<&str>| s.map_or(0, |s| switch.len() + 2 + len(s));
    let history = matches!(e.attr("w:history"), Some("1" | "true" | "on"));
    len(" HYPERLINK")
        + quoted(" ", target.map(|r| r.target.as_str()))
        + quoted(r" \l ", e.attr("w:anchor"))
        + quoted(r" \o ", e.attr("w:tooltip"))
        + quoted(r" \t ", e.attr("w:tgtFrame"))
        + if history { 0 } else { len(r" \h") }
}

fn run_len(run: &El) -> Result<usize, Unknown> {
    let mut n = 0;
    for c in run.elements() {
        n += match c.name.as_str() {
            "w:t" | "w:delText" | "w:instrText" | "w:delInstrText" => {
                let text = c.text();
                len(if c.attr("xml:space") == Some("preserve") { &text } else { text.trim_matches([' ', '\t', '\r', '\n']) })
            }
            "w:tab" | "w:br" | "w:cr" | "w:noBreakHyphen" | "w:softHyphen" | "w:sym" | "w:ptab" | "w:fldChar" | "w:footnoteReference" | "w:endnoteReference" | "w:commentReference" => 1,
            "w:drawing" | "w:pict" | "mc:AlternateContent" if !holds_text(c) => 1,
            "w:rPr" | "w:lastRenderedPageBreak" => 0,
            _ => return Err(Unknown),
        };
    }
    Ok(n)
}

fn holds_text(e: &El) -> bool {
    e.name == "w:txbxContent" || e.children.iter().any(|c| matches!(c, Node::El(c) if holds_text(c)))
}

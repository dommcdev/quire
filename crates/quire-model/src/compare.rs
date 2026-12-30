//! Document comparison: diffs two [`Document`]s at block and word level, producing a single
//! document with native tracked changes (`Revision`) that can be reviewed, accepted/rejected,
//! and saved directly to DOCX/ODT.

use std::sync::Arc;

use crate::sessions::Sessions;
use crate::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Eq(usize, usize),
    Del(usize),
    Ins(usize),
}

/// Computes an LCS edit script between slices `a` and `b`. Falls back to a windowed greedy match
/// when `a.len() * b.len() > 2_000_000` so huge documents stay fast and bounded in memory.
fn diff_slices<T: PartialEq>(a: &[T], b: &[T]) -> Vec<Op> {
    let (n, m) = (a.len(), b.len());
    if n == 0 {
        return (0..m).map(Op::Ins).collect();
    }
    if m == 0 {
        return (0..n).map(Op::Del).collect();
    }
    // Trim common prefix and suffix first to shrink DP table dramatically.
    let mut pre = 0;
    while pre < n && pre < m && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < (n - pre) && suf < (m - pre) && a[n - 1 - suf] == b[m - 1 - suf] {
        suf += 1;
    }
    let mut ops = Vec::with_capacity(n + m);
    for i in 0..pre {
        ops.push(Op::Eq(i, i));
    }
    let a_mid = &a[pre..n - suf];
    let b_mid = &b[pre..m - suf];
    let (na, nb) = (a_mid.len(), b_mid.len());
    if na > 0 && nb > 0 && na * nb <= 2_000_000 {
        let cols = nb + 1;
        let mut dp = vec![0u32; (na + 1) * cols];
        for i in (0..na).rev() {
            for j in (0..nb).rev() {
                dp[i * cols + j] = if a_mid[i] == b_mid[j] {
                    dp[(i + 1) * cols + (j + 1)] + 1
                } else {
                    dp[(i + 1) * cols + j].max(dp[i * cols + (j + 1)])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < na && j < nb {
            if a_mid[i] == b_mid[j] {
                ops.push(Op::Eq(pre + i, pre + j));
                i += 1;
                j += 1;
            } else if dp[(i + 1) * cols + j] >= dp[i * cols + (j + 1)] {
                ops.push(Op::Del(pre + i));
                i += 1;
            } else {
                ops.push(Op::Ins(pre + j));
                j += 1;
            }
        }
        while i < na {
            ops.push(Op::Del(pre + i));
            i += 1;
        }
        while j < nb {
            ops.push(Op::Ins(pre + j));
            j += 1;
        }
    } else {
        // Bounded lookahead fallback for huge inputs.
        let (mut i, mut j) = (0, 0);
        while i < na && j < nb {
            if a_mid[i] == b_mid[j] {
                ops.push(Op::Eq(pre + i, pre + j));
                i += 1;
                j += 1;
                continue;
            }
            let win = 64;
            let find_b = (1..=win).find(|&k| j + k < nb && a_mid[i] == b_mid[j + k]);
            let find_a = (1..=win).find(|&k| i + k < na && a_mid[i + k] == b_mid[j]);
            match (find_a, find_b) {
                (Some(da), Some(db)) if da <= db => {
                    for _ in 0..da {
                        ops.push(Op::Del(pre + i));
                        i += 1;
                    }
                }
                (_, Some(db)) => {
                    for _ in 0..db {
                        ops.push(Op::Ins(pre + j));
                        j += 1;
                    }
                }
                (Some(da), None) => {
                    for _ in 0..da {
                        ops.push(Op::Del(pre + i));
                        i += 1;
                    }
                }
                (None, None) => {
                    ops.push(Op::Del(pre + i));
                    ops.push(Op::Ins(pre + j));
                    i += 1;
                    j += 1;
                }
            }
        }
        while i < na {
            ops.push(Op::Del(pre + i));
            i += 1;
        }
        while j < nb {
            ops.push(Op::Ins(pre + j));
            j += 1;
        }
    }
    for k in 0..suf {
        ops.push(Op::Eq(n - suf + k, m - suf + k));
    }
    ops
}

/// Splits text into word/punctuation/whitespace tokens preserving exact bytes for lossless diffing.
fn tokenize(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let ch = s[i..].chars().next().unwrap();
        let start = i;
        if ch.is_whitespace() {
            while i < bytes.len() {
                let c = s[i..].chars().next().unwrap();
                if !c.is_whitespace() {
                    break;
                }
                i += c.len_utf8();
            }
        } else if ch.is_alphanumeric() || ch == '_' || ch == '\'' {
            while i < bytes.len() {
                let c = s[i..].chars().next().unwrap();
                if !(c.is_alphanumeric() || c == '_' || c == '\'') {
                    break;
                }
                i += c.len_utf8();
            }
        } else {
            i += ch.len_utf8();
        }
        out.push(&s[start..i]);
    }
    out
}

fn mark_para(p: &Paragraph, kind: RevKind, rev_id: &mut u32, author: &Arc<str>, date: &Option<Arc<str>>) -> Paragraph {
    let mut out = p.clone();
    *rev_id += 1;
    let rev = Arc::new(Revision { kind, id: *rev_id, author: author.clone(), date: date.clone() });
    for r in &mut out.runs {
        let mut c = (*r.props).clone();
        c.rev = Some(rev.clone());
        r.props = Arc::new(c);
    }
    let mut mark = (*out.mark).clone();
    mark.rev = Some(rev);
    out.mark = Arc::new(mark);
    out.touch();
    out
}

/// Word-level tracked-change diff between two paragraphs (keeping `base`'s style & paragraph props).
fn diff_para(base: &Paragraph, revised: &Paragraph, rev_id: &mut u32, author: &Arc<str>, date: &Option<Arc<str>>) -> Paragraph {
    // If either paragraph contains inline objects, compare whole paragraphs cleanly to keep object offsets valid.
    if !base.objects.is_empty() || !revised.objects.is_empty() {
        if base.text == revised.text && base.objects == revised.objects {
            return base.clone();
        }
    }
    let a_toks = tokenize(&base.text);
    let b_toks = tokenize(&revised.text);
    let ops = diff_slices(&a_toks, &b_toks);

    // Precompute byte offsets for token lookups into original run properties.
    let mut a_off = Vec::with_capacity(a_toks.len());
    let mut off = 0usize;
    for t in &a_toks {
        a_off.push(off);
        off += t.len();
    }
    let mut b_off = Vec::with_capacity(b_toks.len());
    off = 0;
    for t in &b_toks {
        b_off.push(off);
        off += t.len();
    }

    let mut out = Paragraph {
        props: base.props.clone(),
        text: String::with_capacity(base.text.len().max(revised.text.len())),
        runs: Vec::new(),
        objects: Vec::new(),
        mark: base.mark.clone(),
        markers: base.markers.clone(),
        section: base.section.clone(),
        sdt: base.sdt.clone(),
        sessions: base.sessions,
        rev: next_rev(),
    };

    let mut push_piece = |s: &str, from: &Paragraph, at: usize, rev: Option<Arc<Revision>>| {
        let start = out.text.len();
        if s.is_empty() {
            return start;
        }
        let mut props = (*from.props_at(at)).clone();
        props.rev = rev;
        let props = Arc::new(props);
        let sessions = from.run_at(at, true).map_or_else(Sessions::default, |i| from.runs[i].sessions.moved(from.sessions, base.sessions));
        out.text.push_str(s);
        let end = out.text.len() as u32;
        if let Some(last) = out.runs.last_mut()
            && last.props == props
            && last.sessions == sessions
        {
            last.end = end;
        } else {
            out.runs.push(Run { end, sessions, props });
        }
        start
    };

    // Where the tokens of `base` land, and its markers with them.
    let mut landed: Vec<usize> = Vec::with_capacity(a_toks.len());
    let mut idx = 0;
    while idx < ops.len() {
        match ops[idx] {
            Op::Eq(ai, _) => {
                landed.push(push_piece(a_toks[ai], base, a_off[ai], None));
                idx += 1;
            }
            Op::Del(_) => {
                *rev_id += 1;
                let rev = Arc::new(Revision { kind: RevKind::Delete, id: *rev_id, author: author.clone(), date: date.clone() });
                while idx < ops.len() {
                    let Op::Del(ai) = ops[idx] else { break };
                    landed.push(push_piece(a_toks[ai], base, a_off[ai], Some(rev.clone())));
                    idx += 1;
                }
            }
            Op::Ins(_) => {
                *rev_id += 1;
                let rev = Arc::new(Revision { kind: RevKind::Insert, id: *rev_id, author: author.clone(), date: date.clone() });
                while idx < ops.len() {
                    let Op::Ins(bi) = ops[idx] else { break };
                    push_piece(b_toks[bi], revised, b_off[bi], Some(rev.clone()));
                    idx += 1;
                }
            }
        }
    }
    for m in &mut out.markers {
        let opens = matches!(m.kind, MarkerKind::BookmarkStart { .. } | MarkerKind::CommentStart(_) | MarkerKind::WrapOpen { .. } | MarkerKind::FieldStart(_));
        let at = m.at as usize;
        let i = a_off.partition_point(|o| if opens { *o <= at } else { *o < at });
        m.at = i.checked_sub(1).map_or(0, |i| landed[i] + (at - a_off[i]).min(a_toks[i].len())) as u32;
    }
    if out.runs.is_empty() && !out.text.is_empty() {
        out.runs.push(Run::new(out.text.len() as u32, base.mark.clone()));
    }
    out.touch();
    out
}

fn block_key(b: &Block) -> String {
    match b {
        Block::Para(p) => format!("P:{}", p.plain_text()),
        Block::Table(t) => {
            let mut s = format!("T:{}x{}:", t.rows.len(), t.grid.len());
            for r in &t.rows {
                for c in &r.cells {
                    for cb in &c.blocks {
                        if let Block::Para(p) = cb {
                            s.push_str(&p.plain_text());
                            s.push('|');
                        }
                    }
                }
            }
            s
        }
    }
}

fn diff_blocks(base: &[Block], revised: &[Block], rev_id: &mut u32, author: &Arc<str>, date: &Option<Arc<str>>) -> Vec<Block> {
    let a_keys: Vec<String> = base.iter().map(block_key).collect();
    let b_keys: Vec<String> = revised.iter().map(block_key).collect();
    let ops = diff_slices(&a_keys, &b_keys);
    let mut out = Vec::new();
    let mut k = 0;
    while k < ops.len() {
        if let Op::Eq(ai, _) = ops[k] {
            out.push(base[ai].clone());
            k += 1;
            continue;
        }
        // Collect consecutive Del / Ins hunk to pair modified paragraphs or matching-dimension tables.
        let mut dels = Vec::new();
        let mut inss = Vec::new();
        while k < ops.len() {
            match ops[k] {
                Op::Del(ai) => {
                    dels.push(ai);
                    k += 1;
                }
                Op::Ins(bi) => {
                    inss.push(bi);
                    k += 1;
                }
                Op::Eq(_, _) => break,
            }
        }
        let pairs = dels.len().min(inss.len());
        for p in 0..pairs {
            match (&base[dels[p]], &revised[inss[p]]) {
                (Block::Para(bp), Block::Para(rp)) if bp.objects.is_empty() && rp.objects.is_empty() => {
                    out.push(Block::para(diff_para(bp, rp, rev_id, author, date)));
                }
                (Block::Table(bt), Block::Table(rt)) if bt.rows.len() == rt.rows.len() => {
                    let mut tbl = (**bt).clone();
                    for (br, rr) in tbl.rows.iter_mut().zip(&rt.rows) {
                        if br.cells.len() == rr.cells.len() {
                            for (bc, rc) in br.cells.iter_mut().zip(&rr.cells) {
                                bc.blocks = diff_blocks(&bc.blocks, &rc.blocks, rev_id, author, date);
                            }
                        }
                    }
                    tbl.touch();
                    out.push(Block::Table(Arc::new(tbl)));
                }
                (b_blk, r_blk) => {
                    out.push(mark_block(b_blk, RevKind::Delete, rev_id, author, date));
                    out.push(mark_block(r_blk, RevKind::Insert, rev_id, author, date));
                }
            }
        }
        for &ai in &dels[pairs..] {
            out.push(mark_block(&base[ai], RevKind::Delete, rev_id, author, date));
        }
        for &bi in &inss[pairs..] {
            out.push(mark_block(&revised[bi], RevKind::Insert, rev_id, author, date));
        }
    }
    out
}

fn mark_block(b: &Block, kind: RevKind, rev_id: &mut u32, author: &Arc<str>, date: &Option<Arc<str>>) -> Block {
    match b {
        Block::Para(p) => Block::para(mark_para(p, kind, rev_id, author, date)),
        Block::Table(t) => {
            let mut tbl = (**t).clone();
            for r in &mut tbl.rows {
                for c in &mut r.cells {
                    c.blocks = c.blocks.iter().map(|cb| mark_block(cb, kind, rev_id, author, date)).collect();
                }
            }
            tbl.touch();
            Block::Table(Arc::new(tbl))
        }
    }
}

/// Compares `base` (original) against `revised` (updated), returning a document containing native
/// tracked changes (`Revision`) representing every difference.
pub fn compare_documents(base: &Document, revised: &Document, author: &str, date: &str) -> Document {
    let mut out = base.clone();
    // Bring along any media referenced by newly inserted blocks from `revised`.
    for m in revised.media.iter() {
        if out.media(&m.name).is_none() {
            Arc::make_mut(&mut out.media).push(m.clone());
        }
    }
    let author: Arc<str> = author.into();
    let date: Option<Arc<str>> = (!date.is_empty()).then(|| date.into());
    let mut rev_id = 0u32;
    out.body = diff_blocks(&base.body, &revised.body, &mut rev_id, &author, &date);
    if out.body.is_empty() {
        out.body.push(Block::para(Paragraph::default()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_produces_word_level_tracked_changes() {
        let mut a = Document::default();
        a.body = vec![
            Block::para(Paragraph::new("The quick brown fox jumps over the lazy dog.", Arc::default())),
            Block::para(Paragraph::new("Unchanged second paragraph.", Arc::default())),
            Block::para(Paragraph::new("Removed third paragraph.", Arc::default())),
        ];
        let mut b = Document::default();
        b.body = vec![
            Block::para(Paragraph::new("The fast brown fox leaps over the lazy dog.", Arc::default())),
            Block::para(Paragraph::new("Unchanged second paragraph.", Arc::default())),
            Block::para(Paragraph::new("Added final paragraph.", Arc::default())),
        ];
        let diff = compare_documents(&a, &b, "Reviewer", "2026-12-14T14:00:00Z");
        assert!(!diff.changes().is_empty(), "expected tracked changes");

        let mut accepted = diff.clone();
        accepted.resolve_changes(None, true);
        assert_eq!(accepted.plain_text(), b.plain_text());

        let mut rejected = diff.clone();
        rejected.resolve_changes(None, false);
        assert_eq!(rejected.plain_text(), a.plain_text());
    }
}

//! Which of the fonts embedded in a document can be used. As in Word (measured there), one font table
//! or glyph out of place makes the whole font unusable, even where the text doesn't need it, and so do
//! PostScript outlines; damaged glyph names (`post`) or font names (`name`) don't matter.

fn int<const N: usize>(b: &[u8], at: usize) -> Option<usize> {
    b.get(at..at + N).map(|b| b.iter().fold(0, |v, &x| v << 8 | x as usize))
}

fn entry<'a>(font: &'a [u8], tag: &[u8; 4]) -> Option<(usize, &'a [u8])> {
    let count = int::<2>(font, 4)?;
    let i = font.get(12..12 + 16 * count)?.chunks_exact(16).position(|e| e.starts_with(tag))?;
    let at = 12 + 16 * i;
    let from = int::<4>(font, at + 8)?;
    Some((at, font.get(from..from.checked_add(int::<4>(font, at + 12)?)?)?))
}

fn table<'a>(font: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    entry(font, tag).map(|e| e.1)
}

/// The font as it can be laid out, drawn and exported, with damage that doesn't matter mended;
/// `None` when Word would set the text in another font.
pub fn usable(mut font: Vec<u8>) -> Option<Vec<u8>> {
    if !matches!(font.get(..4)?, [0, 1, 0, 0] | b"true") {
        return None;
    }
    let (count, len) = (int::<2>(&font, 4)?, font.len());
    // Tables are looked up as sorted by their tags.
    let mut entries: Vec<[u8; 16]> = font.get(12..12 + 16 * count)?.chunks_exact(16).filter_map(|e| e.try_into().ok()).collect();
    if !entries.is_sorted_by_key(|e| &e[..4]) {
        entries.sort_by(|a, b| a[..4].cmp(&b[..4]));
        font[12..12 + 16 * count].copy_from_slice(&entries.concat());
    }
    let inside = |e: &[u8; 16]| Some(int::<4>(e, 8)?.checked_add(int::<4>(e, 12)?)? <= len);
    if entries.windows(2).any(|w| w[0][..4] == w[1][..4]) || !entries.iter().all(|e| inside(e) == Some(true)) {
        return None;
    }

    let [head, maxp, hhea, hmtx, loca, glyf, name, _, _] =
        [b"head", b"maxp", b"hhea", b"hmtx", b"loca", b"glyf", b"name", b"OS/2", b"cmap"].map(|tag| table(&font, tag));
    let (head, maxp, hhea, hmtx, loca, glyf, name) = (head?, maxp?, hhea?, hmtx?, loca?, glyf?, name?);
    table(&font, b"OS/2").and(table(&font, b"cmap"))?;
    let (glyphs, wide) = (int::<2>(maxp, 4)?, int::<2>(hhea, 34)?);
    if head.len() < 54 || int::<4>(head, 12)? != 0x5F0F_3CF5 || !(16..=16384).contains(&int::<2>(head, 18)?) {
        return None;
    }
    if maxp.len() < 32 || int::<4>(maxp, 0)? != 0x10000 || glyphs == 0 || wide == 0 || hmtx.len() < 4 * wide {
        return None;
    }
    let broken = broken_composites(loca, glyf, glyphs, int::<2>(head, 50)? != 0)?;

    let mut mended: Vec<(&[u8; 4], Vec<u8>)> = Vec::new();
    // Any other value than 0 means 32-bit offsets, but 1 is what's looked for.
    if int::<2>(head, 50)? > 1 {
        mended.push((b"head", [&head[..50], &[0, 1], &head[52..]].concat()));
    }
    let full = 4 * wide + 2 * glyphs.saturating_sub(wide);
    if hmtx.len() < full {
        let mut hmtx = hmtx.to_vec();
        hmtx.resize(full, 0);
        mended.push((b"hmtx", hmtx));
    }
    if !names_fit(name) {
        mended.push((b"name", vec![0, 0, 0, 0, 0, 6]));
    }
    if let Some(post) = table(&font, b"post")
        && !glyph_names_fit(post, glyphs)
    {
        // Version 3 has no glyph names.
        let mut post = post.to_vec();
        post.resize(32, 0);
        post[..4].copy_from_slice(&[0, 3, 0, 0]);
        mended.push((b"post", post));
    }
    if !broken.is_empty() {
        // A glyph of no contours is empty, whatever follows.
        let mut glyf = glyf.to_vec();
        broken.into_iter().for_each(|at| glyf[at..at + 2].fill(0));
        mended.push((b"glyf", glyf));
    }
    for (tag, data) in mended {
        let to = entry(&font, tag)?.0 + 8;
        font.resize(font.len().next_multiple_of(4), 0);
        let place = [font.len(), data.len()].map(|v| (v as u32).to_be_bytes()).concat();
        font[to..to + 8].copy_from_slice(&place);
        font.extend(data);
    }
    Some(font)
}

/// Where the glyphs are that are made of parts the font doesn't have; `None` when a glyph isn't where
/// `loca` says, or isn't one.
fn broken_composites(loca: &[u8], glyf: &[u8], glyphs: usize, long: bool) -> Option<Vec<usize>> {
    let place = |i: usize| if long { int::<4>(loca, 4 * i) } else { Some(2 * int::<2>(loca, 2 * i)?) };
    let mut broken = Vec::new();
    let mut from = place(0)?;
    for i in 1..=glyphs {
        let to = place(i)?;
        let glyph = glyf.get(from..to)?;
        if !glyph.is_empty() {
            match int::<2>(glyph, 0)? {
                0 => {}
                contours @ 1..0x8000 => {
                    // The contours' last points, and the instructions with their length.
                    let at = 10 + 2 * contours;
                    glyph.get(at + 2..at + 2 + int::<2>(glyph, at)?)?;
                }
                _ if parts_fit(glyph, glyphs) == Some(true) => {}
                _ => broken.push(from),
            }
        }
        from = to;
    }
    Some(broken)
}

fn parts_fit(glyph: &[u8], glyphs: usize) -> Option<bool> {
    let mut at = 10;
    loop {
        let (flags, part) = (int::<2>(glyph, at)?, int::<2>(glyph, at + 2)?);
        let scale = [(0x8, 2), (0x40, 4), (0x80, 8)].iter().find(|(bit, _)| flags & bit != 0).map_or(0, |s| s.1);
        at += 4 + if flags & 1 != 0 { 4 } else { 2 } + scale;
        if part >= glyphs || at > glyph.len() {
            return Some(false);
        }
        if flags & 0x20 == 0 {
            return Some(true);
        }
    }
}

fn names_fit(name: &[u8]) -> bool {
    let fit = || {
        let (count, storage) = (int::<2>(name, 2)?, name.get(int::<2>(name, 4)?..)?);
        let mut total = 6 + 12 * count;
        for record in name.get(6..total)?.chunks_exact(12) {
            let (id, len, from) = (int::<2>(record, 6)?, int::<2>(record, 8)?, int::<2>(record, 10)?);
            let text = storage.get(from..from + len)?;
            total += len;
            // A PostScript name (6) is at most 63 ASCII letters: a PDF cuts it off at a number of bytes.
            if from + len > 0xFFFF || id == 6 && len > 36 && !text.is_ascii() {
                return None;
            }
        }
        (total <= 0xFFFF).then_some(())
    };
    fit().is_some()
}

fn glyph_names_fit(post: &[u8], glyphs: usize) -> bool {
    let named = || if int::<4>(post, 0)? == 0x20000 { int::<2>(post, 32).filter(|n| post.len() >= 34 + 2 * n) } else { Some(glyphs) };
    post.len() >= 32 && named().is_some_and(|n| n >= glyphs)
}

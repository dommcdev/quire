//! Fonts embedded in legacy Word documents: Embedded OpenType, usually with its data in MicroType
//! Express (<https://www.w3.org/submissions/EOT/>, <https://www.w3.org/submissions/MTX/>).
//! Damaged data gives `None`.

const COMPRESSED: u32 = 0x4;
const XOR_ENCRYPTED: u32 = 0x1000_0000;

/// Data that unpacks to more than this many times its size is damaged: fonts are packed about 2 to 6 times.
const MOST_PACKED: usize = 256;

/// How much of `b` the EOT data that starts it takes; `None` when it isn't that, or is cut off.
pub fn size(b: &[u8]) -> Option<usize> {
    let size = u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize;
    (16..=b.len()).contains(&size).then_some(size)
}

/// The TrueType or OpenType font in the EOT data that starts `b` (more may follow it).
pub fn font(b: &[u8]) -> Option<Vec<u8>> {
    let int = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
    let (size, data_size, flags) = (size(b)?, int(4)? as usize, int(12)?);
    // The font is the last thing after a header of names.
    let mut data = b.get(size.checked_sub(data_size)?.max(16)..size)?.to_vec();
    if flags & XOR_ENCRYPTED != 0 {
        data.iter_mut().for_each(|x| *x ^= 0x50);
    }
    if flags & COMPRESSED != 0 { microtype(&data) } else { Some(data) }
}

fn microtype(b: &[u8]) -> Option<Vec<u8>> {
    let int = |at: usize| Some(u32::from_be_bytes([0, *b.get(at)?, *b.get(at + 1)?, *b.get(at + 2)?]) as usize);
    let (version, second, third) = (*b.first()?, int(4)?, int(7)?);
    let [tables, pushes, code] = [10..second, second..third, third..b.len()].map(|r| b.get(r).and_then(|b| unpack(b, version)));
    sfnt(&tables?, &pushes?, &code?)
}

// ---- LZCOMP ---------------------------------------------------------------------------------

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<usize> {
        let byte = *self.data.get(self.at / 8)?;
        self.at += 1;
        Some((byte >> (7 - (self.at - 1) % 8)) as usize & 1)
    }
}

/// An adaptive Huffman tree: node 1 is the root, and nodes are sorted by falling weight.
struct Huffman {
    nodes: Vec<Node>,
    leaf_of: Vec<usize>,
}

#[derive(Clone, Copy, Default)]
struct Node {
    up: usize,
    children: [usize; 2],
    symbol: Option<usize>,
    weight: u32,
}

impl Huffman {
    fn new(range: usize) -> Self {
        let mut nodes = vec![Node::default(); 2 * range];
        for i in (1..2 * range).rev() {
            let (symbol, weight) = if i < range { (None, nodes[2 * i].weight + nodes[2 * i + 1].weight) } else { (Some(i - range), 1) };
            nodes[i] = Node { up: i / 2, children: [2 * i, 2 * i + 1], symbol, weight };
        }
        let mut t = Huffman { nodes, leaf_of: (range..2 * range).collect() };
        if range > 256 {
            // The likeliest symbols start with a head start: short copies, and repeats from 2 and 4 bytes back.
            for (symbol, times) in [(256, 1), (257, 1), (range - 3, 12), (range - 2, 6)] {
                (0..times).for_each(|_| t.count(t.leaf_of[symbol]));
            }
        } else {
            (0..2 * range).for_each(|i| t.count(t.leaf_of[i % range]));
        }
        t
    }

    fn count(&mut self, mut a: usize) {
        while a > 1 {
            let weight = self.nodes[a].weight;
            let mut b = a;
            while b > 2 && self.nodes[b - 1].weight == weight {
                b -= 1;
            }
            if b != a {
                self.swap(a, b);
                a = b;
            }
            self.nodes[a].weight += 1;
            a = self.nodes[a].up;
        }
        self.nodes[1].weight += 1;
    }

    fn swap(&mut self, a: usize, b: usize) {
        let (up_a, up_b) = (self.nodes[a].up, self.nodes[b].up);
        self.nodes.swap(a, b);
        (self.nodes[a].up, self.nodes[b].up) = (up_a, up_b);
        for i in [a, b] {
            match self.nodes[i].symbol {
                Some(s) => self.leaf_of[s] = i,
                None => self.nodes[i].children.into_iter().for_each(|c| self.nodes[c].up = i),
            }
        }
    }

    fn read(&mut self, bits: &mut Bits) -> Option<usize> {
        let mut a = 1;
        loop {
            a = self.nodes[a].children[bits.bit()?];
            if let Some(symbol) = self.nodes[a].symbol {
                self.count(a);
                return Some(symbol);
            }
        }
    }
}

fn unpack(b: &[u8], version: u8) -> Option<Vec<u8>> {
    let mut bits = Bits { data: b, at: 0 };
    let run_lengths = version != 1 && bits.bit()? == 1;
    let (mut distances, mut lengths) = (Huffman::new(8), Huffman::new(8));
    let mut size = 0;
    for _ in 0..24 {
        size = size << 1 | bits.bit()?;
    }
    let most = MOST_PACKED * (b.len() + 16);
    if size > most {
        return None;
    }
    // As many 3-bit digits as the longest distance needs.
    let digits = (1..).find(|d| 1usize << (3 * d) >= size)?;
    let repeat = 256 + 8 * digits;
    let mut symbols = Huffman::new(repeat + 3);
    // What copies can refer to before the start.
    let mut out: Vec<u8> = (0..32).flat_map(|k| (0..96).flat_map(move |j| [k, j])).chain((0..=255).flat_map(|j| [j; 4])).collect();
    let start = out.len();
    while out.len() < start + size {
        let symbol = symbols.read(&mut bits)?;
        if symbol < 256 {
            out.push(symbol as u8);
        } else if symbol >= repeat {
            out.push(out[out.len() - 2 * (symbol - repeat + 1)]);
        } else {
            let digits = (symbol - 256) / 8 + 1;
            // Two bits of the length at a time; the third says that more follow.
            let mut part = (symbol - 256) % 8;
            let mut length = part & 3;
            while part & 4 != 0 {
                part = lengths.read(&mut bits)?;
                length = length << 2 | part & 3;
                if length > size {
                    return None;
                }
            }
            let mut distance = 0;
            for _ in 0..digits {
                distance = distance << 3 | distances.read(&mut bits)?;
            }
            distance += 1;
            length += if distance >= 512 { 3 } else { 2 };
            let from = (out.len() + 1).checked_sub(distance + length)?;
            for i in from..from + length {
                out.push(*out.get(i)?);
            }
        }
    }
    out.drain(..start);
    if !run_lengths {
        return Some(out);
    }
    // The first byte marks runs: mark, count, byte; a count of 0 is the mark itself.
    let mut packed = out.into_iter();
    let mark = packed.next()?;
    let mut out = Vec::new();
    while let Some(x) = packed.next() {
        if out.len() > most {
            return None;
        }
        match (x == mark).then(|| packed.next()) {
            None => out.push(x),
            Some(count) => match count? {
                0 => out.push(mark),
                n => {
                    let x = packed.next()?;
                    out.extend(std::iter::repeat_n(x, n as usize));
                }
            },
        }
    }
    Some(out)
}

// ---- Compact Table Format -------------------------------------------------------------------

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }

    fn u8(&mut self) -> Option<i32> {
        Some(self.take(1)?[0] as i32)
    }

    fn i16(&mut self) -> Option<i16> {
        Some(i16::from_be_bytes(self.take(2)?.try_into().ok()?))
    }

    /// `255USHORT`
    fn count(&mut self) -> Option<usize> {
        Some(match self.u8()? {
            253 => self.i16()? as u16 as usize,
            254 => 506 + self.u8()? as usize,
            255 => 253 + self.u8()? as usize,
            n => n as usize,
        })
    }

    /// `255SHORT`
    fn value(&mut self) -> Option<i16> {
        let mut code = self.u8()?;
        if code == 253 {
            return self.i16();
        }
        let sign = if code == 250 { -1 } else { 1 };
        if code == 250 {
            code = self.u8()?;
        }
        Some((sign * match code {
            254 => 500 + self.u8()?,
            255 => 250 + self.u8()?,
            n => n,
        }) as i16)
    }
}

fn put(out: &mut Vec<u8>, v: i32) {
    out.extend((v as i16).to_be_bytes());
}

/// The font file made of the three unpacked blocks: tables, what glyph programs push first, and
/// the rest of the programs.
fn sfnt(b: &[u8], pushes: &[u8], code: &[u8]) -> Option<Vec<u8>> {
    let count = Reader(b.get(4..)?).i16()? as u16 as usize;
    let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    let mut glyphs_at = None;
    // Tables don't share data: a damaged directory can't make the font any bigger than what's there.
    let mut left = b.len();
    for e in b.get(12..12 + 16 * count)?.chunks(16) {
        let int = |at: usize| u32::from_be_bytes([e[at], e[at + 1], e[at + 2], e[at + 3]]) as usize;
        let data = b.get(int(8)..int(8).checked_add(int(12))?)?;
        if e[..4] != *b"glyf" {
            left = left.checked_sub(data.len())?;
        }
        match &e[..4] {
            // Device widths for old screens are packed in a way of their own; nothing here uses them.
            b"loca" | b"hdmx" | b"VDMX" => {}
            b"glyf" => glyphs_at = Some(int(8)),
            b"cvt " => tables.push((*b"cvt ", control_values(data)?)),
            tag => tables.push((tag.try_into().ok()?, data.to_vec())),
        }
    }
    if let Some(at) = glyphs_at {
        let find = |tag: &[u8; 4]| tables.iter().position(|t| t.0 == *tag);
        let glyph_count = Reader(tables[find(b"maxp")?].1.get(4..)?).i16()? as u16;
        let mut streams = [b.get(at..)?, pushes, code].map(Reader);
        let (mut glyf, mut loca) = (Vec::new(), vec![0; 4]);
        for _ in 0..glyph_count {
            glyph(&mut streams, &mut glyf)?;
            glyf.resize(glyf.len().next_multiple_of(4), 0);
            loca.extend((glyf.len() as u32).to_be_bytes());
        }
        // indexToLocFormat: 32-bit offsets
        let head = find(b"head")?;
        tables[head].1.get_mut(50..52)?.copy_from_slice(&[0, 1]);
        tables.extend([(*b"glyf", glyf), (*b"loca", loca)]);
    }
    tables.sort_by_key(|t| t.0);
    Some(assemble(&b[..4], tables))
}

fn assemble(version: &[u8], mut tables: Vec<([u8; 4], Vec<u8>)>) -> Vec<u8> {
    let sum = |b: &[u8]| b.chunks(4).fold(0u32, |s, c| s.wrapping_add((0..4).fold(0, |w, i| w << 8 | c.get(i).copied().unwrap_or(0) as u32)));
    for (_, head) in tables.iter_mut().filter(|t| t.0 == *b"head" && t.1.len() >= 12) {
        head[8..12].fill(0);
    }
    let n = tables.len();
    let log = n.max(1).ilog2();
    let mut out = version.to_vec();
    for v in [n, 16 << log, log as usize, 16 * n - (16 << log).min(16 * n)] {
        put(&mut out, v as i32);
    }
    let mut at = 12 + 16 * n;
    let mut head_at = None;
    for (tag, data) in &tables {
        if tag == b"head" && data.len() >= 12 {
            head_at = Some(at);
        }
        out.extend(tag);
        for v in [sum(data), at as u32, data.len() as u32] {
            out.extend(v.to_be_bytes());
        }
        at += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    if let Some(at) = head_at {
        let adjust = 0xB1B0_AFBAu32.wrapping_sub(sum(&out));
        out[at + 8..at + 12].copy_from_slice(&adjust.to_be_bytes());
    }
    out
}

/// `cvt `: each value as its difference from the one before.
fn control_values(b: &[u8]) -> Option<Vec<u8>> {
    let mut r = Reader(b);
    let mut out = Vec::new();
    let mut value = 0i32;
    for _ in 0..r.i16()? as u16 {
        value += match r.u8()? {
            238 => r.i16()? as i32,
            b @ 239..=247 => -(238 * (b - 239) + r.u8()?),
            b @ 248.. => 238 * (b - 247) + r.u8()?,
            b => b,
        };
        put(&mut out, value);
    }
    Some(out)
}

fn glyph(streams: &mut [Reader; 3], out: &mut Vec<u8>) -> Option<()> {
    let r = &mut streams[0];
    let mut contours = r.i16()?;
    if contours == 0 {
        return Some(());
    }
    if contours < 0 {
        put(out, contours as i32);
        out.extend(r.take(8)?);
        loop {
            let flags = r.0.get(..2).map(|f| u16::from_be_bytes([f[0], f[1]]))?;
            let scale = [(0x8, 2), (0x40, 4), (0x80, 8)].iter().find(|(bit, _)| flags & bit != 0).map_or(0, |s| s.1);
            out.extend(r.take(4 + if flags & 1 != 0 { 4 } else { 2 } + scale)?);
            if flags & 0x20 == 0 {
                return if flags & 0x100 != 0 { program(streams, out) } else { Some(()) };
            }
        }
    }
    // 0x7FFF: the bounding box isn't just the points' and is given.
    let bounds = if contours == 0x7FFF {
        contours = r.i16()?;
        Some(r.take(8)?)
    } else {
        None
    };
    if contours <= 0 {
        return (contours == 0).then_some(());
    }
    put(out, contours as i32);
    let bounds_at = out.len();
    out.extend(bounds.unwrap_or(&[0; 8]));
    // The first contour's last point, then how many points each other one has.
    let mut last = 0;
    for _ in 0..contours {
        last += r.count()?;
        if last > 0xFFFF {
            return None;
        }
        put(out, last as i32);
    }
    let kinds = r.take(last + 1)?;
    let (mut flags, mut xs, mut ys) = (Vec::with_capacity(kinds.len()), Vec::new(), Vec::new());
    let (mut x, mut y) = (0i32, 0i32);
    let mut extent = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    for kind in kinds {
        let (dx, dy) = step(kind & 0x7F, r)?;
        (x, y) = (x.wrapping_add(dx), y.wrapping_add(dy));
        extent = [extent[0].min(x), extent[1].min(y), extent[2].max(x), extent[3].max(y)];
        let mut flag = u8::from(kind & 0x80 == 0);
        for (d, short, same, to) in [(dx, 0x2, 0x10, &mut xs), (dy, 0x4, 0x20, &mut ys)] {
            match d {
                0 => flag |= same,
                -255..=255 => {
                    flag |= short | if d > 0 { same } else { 0 };
                    to.push(d.unsigned_abs() as u8);
                }
                _ => put(to, d),
            }
        }
        flags.push(flag);
    }
    if bounds.is_none() {
        for (i, v) in extent.into_iter().enumerate() {
            out[bounds_at + 2 * i..bounds_at + 2 * i + 2].copy_from_slice(&(v as i16).to_be_bytes());
        }
    }
    program(streams, out)?;
    out.extend([flags, xs, ys].concat());
    Some(())
}

/// How far a point is from the one before it (the specification's table 5.11 as formulas).
fn step(kind: u8, r: &mut Reader) -> Option<(i32, i32)> {
    let k = kind as i32;
    let signed = |v: i32, plus: i32| if plus & 1 != 0 { v } else { -v };
    Some(match k {
        0..10 => (0, signed(((k & 14) << 7) + r.u8()?, k)),
        10..20 => (signed((((k - 10) & 14) << 7) + r.u8()?, k), 0),
        20..84 => {
            let (k0, b) = (k - 20, r.u8()?);
            (signed(1 + (k0 & 0x30) + (b >> 4), k), signed(1 + ((k0 & 0xC) << 2) + (b & 15), k >> 1))
        }
        84..120 => {
            let k0 = k - 84;
            (signed(1 + (k0 / 12 << 8) + r.u8()?, k), signed(1 + (k0 % 12 >> 2 << 8) + r.u8()?, k >> 1))
        }
        120..124 => {
            let (a, b, c) = (r.u8()?, r.u8()?, r.u8()?);
            (signed((a << 4) + (b >> 4), k), signed(((b & 15) << 8) + c, k >> 1))
        }
        _ => {
            let (a, b) = (r.i16()? as u16 as i32, r.i16()? as u16 as i32);
            (signed(a, k), signed(b, k >> 1))
        }
    })
}

/// A glyph's program with its length: the values it starts by pushing, and the rest.
fn program([r, pushes, code]: &mut [Reader; 3], out: &mut Vec<u8>) -> Option<()> {
    let (push_count, code_size) = (r.count()?, r.count()?);
    let mut values: Vec<i16> = Vec::with_capacity(push_count);
    while values.len() < push_count {
        // 251 and 252: the value before the last again, between one or two others.
        let others = match pushes.0.first()? {
            251 => 1,
            252 => 2,
            _ => {
                values.push(pushes.value()?);
                continue;
            }
        };
        pushes.take(1)?;
        let again = *values.get(values.len().checked_sub(2)?)?;
        values.push(again);
        for _ in 0..others {
            values.extend([pushes.value()?, again]);
        }
    }
    let mut start = Vec::new();
    let is_byte = |v: &i16| (0..256).contains(&(*v as i32));
    for run in values.chunk_by(|a, b| is_byte(a) == is_byte(b)).flat_map(|run| run.chunks(255)) {
        // NPUSHB and NPUSHW
        let bytes = is_byte(&run[0]);
        start.extend([if bytes { 0x40 } else { 0x41 }, run.len() as u8]);
        run.iter().for_each(|&v| if bytes { start.push(v as u8) } else { put(&mut start, v as i32) });
    }
    out.extend(u16::try_from(start.len() + code_size).ok()?.to_be_bytes());
    out.extend(start);
    out.extend(code.take(code_size)?);
    Some(())
}

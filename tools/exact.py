#!/usr/bin/env -S uv run --quiet --script
# /// script
# requires-python = ">=3.12"
# dependencies = ["pymupdf==2.3", "numpy==2.5.5", "fonttools==4.69.1"]
# ///
"""Exact comparison of Quire's PDF with Word's: what is drawn, where, and then every pixel.

  exact.py WORD.pdf QUIRE.pdf        compare two PDFs
  exact.py PATH...                   documents or folders: every NAME.word.pdf against NAME.q.pdf, or against what
                                     this worktree's Quire makes of NAME.docx/.doc/.odt
  exact.py --paired OLD.json NEW.json   what changed between two runs saved with --json

  --dpi 150,600   resolutions for the pixel comparison (default 150; "none" skips it)
  --json FILE     save the full result; --totals prints no names and no text from the documents
  --png DIR       write Word | Quire | differences for each page that differs
  --cli FILE      Quire executable (default: $QUIRE_CLI, or build this worktree)    -j N  processes (default 5)

Two results per document. LAYOUT is exact when both PDFs draw the same glyphs, lines, shapes and images at the same
places, within the rounding of the numbers in Word's PDF. PIXELS are exact when the pinned renderer draws no pixel
differently. The exit code is 0 only if every document is exact in both. See docs/reference-environment.md.
"""

import sys, os

if not sys.flags.isolated:  # the PDFs are untrusted: never import from the working directory
    os.execv(sys.executable, [sys.executable, "-I", *sys.argv])

import argparse, bisect, collections, difflib, glob, hashlib, io, json, math, re, subprocess, tempfile, unicodedata
from concurrent.futures import ProcessPoolExecutor

import numpy as np
import pymupdf
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.ttLib import TTFont
from pymupdf import mupdf

RENDERER = f"MuPDF {pymupdf.mupdf_version}, 8-bit antialiasing, RGB, annotations off"
# Word prints about five significant digits: 72.024, 709.54. From 100 pt up, that is a rounding error of half of 0.01 pt.
# 0.001 covers 32-bit floats. See "Tolerance" in docs/reference-environment.md.
TOL = 0.006
COLOUR = 0.003  # below one step of 8-bit colour
DOT = 0.12  # 600 dpi
BINS = (TOL, 0.03, DOT / 2, DOT + TOL, 0.25, 0.75, 2)


def tol(v):
    """Rounding error of a coordinate in Word's PDF: one digit less from 1000 pt up."""
    return TOL if abs(v) < 1000 else 0.051


# ---- reading a PDF ------------------------------------------------------------------------------


class Glyph:
    __slots__ = "page seq text key font gid out m x y colour alpha weight times clip box word".split()


class Outline:
    """A glyph's shape at 1 em. `id` is the same for the same shape, whatever font file or number it came from."""

    ids = {}

    def __init__(self, ops):
        self.ops = ops
        pts = [p for o in ops for p in o[1:]]
        # fz_outline_glyph closes an empty glyph's path too: only points make it visible.
        self.empty = not pts
        self.box = (
            (
                min(p[0] for p in pts),
                min(p[1] for p in pts),
                max(p[0] for p in pts),
                max(p[1] for p in pts),
            )
            if pts
            else (0, 0, 0, 0)
        )
        k = tuple((o[0], *((round(x, 5), round(y, 5)) for x, y in o[1:])) for o in ops)
        self.id = Outline.ids.setdefault(k, len(Outline.ids))

    def same(self, o):
        if self.id == o.id:
            return True
        return [x[0] for x in self.ops] == [x[0] for x in o.ops] and all(
            abs(p[0] - q[0]) < 0.0003 and abs(p[1] - q[1]) < 0.0003
            for a, b in zip(self.ops, o.ops)
            for p, q in zip(a[1:], b[1:])
        )


class Walker(mupdf.FzPathWalker2):
    def __init__(self):
        super().__init__()
        self.ops = []
        for n in ("moveto", "lineto", "curveto", "closepath"):
            getattr(self, "use_virtual_" + n)()

    def moveto(self, ctx, x, y):
        self.ops.append(("m", (x, y)))

    def lineto(self, ctx, x, y):
        self.ops.append(("l", (x, y)))

    def curveto(self, ctx, a, b, c, d, e, f):
        self.ops.append(("c", (a, b), (c, d), (e, f)))

    def closepath(self, ctx):
        self.ops.append(("z",))


def walk(path):
    w = Walker()
    mupdf.fz_walk_path(mupdf.FzPath(mupdf.ll_fz_keep_path(path)), w, w.m_internal)
    return w.ops


def rgb(cs, color):
    if not cs:
        return (0.0, 0.0, 0.0)
    to, cp = mupdf.FzColorspace(mupdf.FzColorspace.Fixed_RGB), mupdf.FzColorParams()
    return tuple(round(c, 4) for c in mupdf.ll_fz_convert_color(cs, color, to.m_internal, None, cp.internal())[:3])


def box_of(m, x, y, b):
    xs = [m[0] * u + m[2] * v + x for u in (b[0], b[2]) for v in (b[1], b[3])]
    ys = [m[1] * u + m[3] * v + y for u in (b[0], b[2]) for v in (b[1], b[3])]
    return min(xs), min(ys), max(xs), max(ys)


def cut(a, b):
    return max(a[0], b[0]), max(a[1], b[1]), min(a[2], b[2]), min(a[3], b[3])


def void(b):
    return b[2] <= b[0] or b[3] <= b[1]


class Reader(mupdf.FzDevice2):
    """Collects what a page draws, in order. Leaves out what can't be seen: clipped away, transparent, blank."""

    CALLS = """fill_path stroke_path clip_path clip_stroke_path fill_text stroke_text clip_text clip_stroke_text
        fill_shade fill_image fill_image_mask clip_image_mask pop_clip begin_mask end_mask""".split()

    def __init__(self, doc, page, rect):
        super().__init__()
        for n in self.CALLS:
            getattr(self, "use_virtual_" + n)()
        self.doc, self.page, self.seq = doc, page, 0
        self.clips = [rect]
        self.glyphs, self.paths, self.images = [], [], []
        self.words, self.gap = (
            0,
            True,
        )  # `gap`: a space or a jump since the last visible glyph

    # -- clipping: the bounding box of what is left; odd shapes are left to the pixels
    def push(self, box):
        self.clips.append(cut(self.clips[-1], box))

    def clip_path(self, ctx, path, eo, ctm, scissor):
        pts = [self.at(ctm, p) for o in walk(path) for p in o[1:]] or [(0, 0)]
        xs, ys = zip(*pts)
        self.push((min(xs), min(ys), max(xs), max(ys)))

    def clip_stroke_path(self, ctx, path, stroke, ctm, scissor):
        self.push((scissor.x0, scissor.y0, scissor.x1, scissor.y1))

    def clip_text(self, ctx, text, ctm, scissor):
        self.push((scissor.x0, scissor.y0, scissor.x1, scissor.y1))

    def clip_stroke_text(self, ctx, text, stroke, ctm, scissor):
        self.push((scissor.x0, scissor.y0, scissor.x1, scissor.y1))

    def clip_image_mask(self, ctx, image, ctm, scissor):
        self.push((scissor.x0, scissor.y0, scissor.x1, scissor.y1))

    def begin_mask(self, ctx, area, *_):
        self.push(self.clips[-1])

    def end_mask(self, ctx, *_):
        pass  # the mask stays on the clip stack until pop_clip

    def pop_clip(self, ctx):
        if len(self.clips) > 1:
            self.clips.pop()

    @staticmethod
    def at(m, p):
        return m.a * p[0] + m.c * p[1] + m.e, m.b * p[0] + m.d * p[1] + m.f

    # -- text
    def text(self, text, ctm, cs, color, alpha, width):
        self.seq += 1
        if alpha <= 0:
            return
        colour, clip = rgb(cs, color), self.clips[-1]
        head = text.head
        while head:
            span, trm = mupdf.FzTextSpan(head), head.trm
            font = self.doc.font(head.font)
            m = (
                trm.a * ctm.a + trm.b * ctm.c,
                trm.a * ctm.b + trm.b * ctm.d,
                trm.c * ctm.a + trm.d * ctm.c,
                trm.c * ctm.b + trm.d * ctm.d,
            )
            size, last = math.hypot(m[2], m[3]), None
            for i in range(head.len):
                it = span.items(i)
                if it.gid < 0:  # further characters of a ligature
                    if last:
                        last.text += chr(it.ucs)
                    continue
                last = None
                out = font.outline(it.gid)
                if out and out.empty:
                    self.gap = True
                    continue
                x, y = (
                    ctm.a * it.x + ctm.c * it.y + ctm.e,
                    ctm.b * it.x + ctm.d * it.y + ctm.f,
                )
                box = box_of(m, x, y, out.box if out else (0, 0, 0.6, 0.7))
                seen = cut(box, clip)
                if void(seen):
                    continue
                if self.glyphs and width is not None:
                    # Fill, then stroke of the same glyph: bold made from a regular font.
                    i0 = self.bold.get((it.gid, round(x, 3), round(y, 3))) if self.filled else None
                    if i0 is not None:
                        self.glyphs[i0].weight = width
                        continue
                g = Glyph()
                g.page, g.seq, g.text, g.font, g.gid, g.out = (
                    self.page,
                    self.seq,
                    chr(it.ucs),
                    font,
                    it.gid,
                    out,
                )
                g.m, g.x, g.y, g.colour, g.alpha, g.weight, g.times = (
                    m,
                    x,
                    y,
                    colour,
                    round(alpha, 3),
                    width,
                    1,
                )
                g.box = seen
                g.clip = max(abs(p - q) for p, q in zip(seen, box)) > 0.05 and seen
                if self.glyphs:
                    p = self.glyphs[-1]
                    if abs(y - p.y) > 0.5 * size or not -0.5 * size < x - p.x < 3 * size:
                        self.gap = True
                self.words += self.gap
                self.gap, g.word = False, self.words
                self.glyphs.append(g)
                last = g
            head = head.next

    bold, filled = {}, False

    def fill_text(self, ctx, text, ctm, cs, color, alpha, cp):
        n = len(self.glyphs)
        self.text(text, ctm, cs, color, alpha, None)
        self.bold = {(g.gid, round(g.x, 3), round(g.y, 3)): n + i for i, g in enumerate(self.glyphs[n:])}
        self.filled = True
        # The same text painted again in the same place.
        new, was = self.glyphs[n:], self.glyphs[2 * n - len(self.glyphs) : n]
        if (
            new
            and len(new) == len(was)
            and all((a.gid, a.m, a.x, a.y, a.colour) == (b.gid, b.m, b.x, b.y, b.colour) for a, b in zip(was, new))
        ):
            for g in was:
                g.times += 1
            del self.glyphs[n:]
            self.filled = False

    def stroke_text(self, ctx, text, stroke, ctm, cs, color, alpha, cp):
        scale = math.sqrt(abs(ctm.a * ctm.d - ctm.b * ctm.c))
        self.text(text, ctm, cs, color, alpha, round(stroke.linewidth * scale, 4))
        self.filled = False

    # -- lines and shapes
    def path(self, ops, ctm, cs, color, alpha, eo, stroke):
        self.seq += 1
        if alpha <= 0 or not ops:
            return
        s = math.sqrt(abs(ctm.a * ctm.d - ctm.b * ctm.c))
        pen = stroke and (
            stroke.linewidth * s,
            stroke.start_cap,
            stroke.linejoin,
            tuple(mupdf.floats_getitem(stroke.dash_list, i) * s for i in range(stroke.dash_len)),
            stroke.dash_phase * s,
        )
        ops = [(o[0], *(self.at(ctm, p) for p in o[1:])) for o in ops]
        self.paths.append(
            (
                self.seq,
                ops,
                rgb(cs, color),
                round(alpha, 3),
                bool(eo),
                pen,
                self.clips[-1],
            )
        )

    def fill_path(self, ctx, path, eo, ctm, cs, color, alpha, cp):
        self.path(walk(path), ctm, cs, color, alpha, eo, None)

    def stroke_path(self, ctx, path, stroke, ctm, cs, color, alpha, cp):
        self.path(walk(path), ctm, cs, color, alpha, False, stroke)

    # -- images
    def image(self, kind, image, ctm, alpha):
        self.seq += 1
        m = (ctm.a, ctm.b, ctm.c, ctm.d)
        seen = cut(box_of(m, ctm.e, ctm.f, (0, 0, 1, 1)), self.clips[-1])
        if alpha > 0 and not void(seen):
            pix = None
            if image:
                im = mupdf.FzImage(mupdf.ll_fz_keep_image(image))
                pix = (image.w, image.h, im)
            self.images.append(
                dict(
                    kind=kind,
                    seq=self.seq,
                    box=seen,
                    m=m,
                    at=(ctm.e, ctm.f),
                    alpha=round(alpha, 3),
                    pix=pix,
                )
            )

    def fill_image(self, ctx, image, ctm, alpha, cp):
        self.image("image", image, ctm, alpha)

    def fill_image_mask(self, ctx, image, ctm, cs, color, alpha, cp):
        self.image("image mask", image, ctm, alpha)

    def fill_shade(self, ctx, shade, ctm, alpha, cp):
        self.seq += 1
        r = mupdf.ll_fz_bound_shade(shade, ctm)
        seen = cut((r.x0, r.y0, r.x1, r.y1), self.clips[-1])
        if alpha > 0 and not void(seen):
            self.images.append(
                dict(
                    kind="gradient",
                    seq=self.seq,
                    box=seen,
                    m=(0,) * 4,
                    at=(0, 0),
                    alpha=round(alpha, 3),
                    pix=None,
                )
            )


class Font:
    files = {}  # {hash: (glyph set, names, units per em, version, size of the hinting programs)}, shared by documents

    def __init__(self, ptr):
        self.f = mupdf.FzFont(mupdf.ll_fz_keep_font(ptr))
        self.name = re.sub(r"^[A-Z]{6}\+", "", self.f.fz_font_name())
        self.outs = {}
        self.file = None, None, 1, 0, 0
        if b := self.f.m_internal.buffer:
            data = mupdf.FzBuffer(mupdf.ll_fz_keep_buffer(b)).fz_buffer_extract_copy()
            k = hashlib.sha1(data).digest()
            if k not in Font.files:
                Font.files[k] = self.load(data)
            self.file = Font.files[k]
        self.version, self.hints = self.file[3:]

    @staticmethod
    def load(data):
        try:
            t = TTFont(io.BytesIO(data), lazy=True)
            hints = sum(t.reader.tables[k].length for k in ("fpgm", "prep", "cvt ") if k in t.reader.tables)
            return t.getGlyphSet(), t.getGlyphOrder(), t["head"].unitsPerEm, round(t["head"].fontRevision, 3), hints
        except Exception:  # bare CFF and Type 1
            return None, None, 1, 0, 0

    def outline(self, gid):
        """The outline as stored in the font. MuPDF's own is slightly bent by the font's hinting."""
        if gid not in self.outs:
            glyphs, names, em = self.file[:3]
            try:
                if glyphs:
                    pen = DecomposingRecordingPen(glyphs)
                    glyphs[names[gid]].draw(pen)
                    ops = [(k, *((x / em, y / em) for x, y in filter(None, a))) for k, a in pen.value]
                else:
                    p = self.f.fz_outline_glyph(gid, mupdf.FzMatrix())
                    ops = walk(p.m_internal) if p.m_internal else None
                self.outs[gid] = Outline(ops) if ops is not None else None
            except Exception:  # Type 3 fonts have no outlines
                self.outs[gid] = None
        return self.outs[gid]


class Pdf:
    def __init__(self, path):
        self.doc = pymupdf.open(path)
        self.fonts, self.pages = {}, []
        for i, p in enumerate(self.doc):
            r = tuple(p.rect)
            d = Reader(self, i, r)
            mupdf.fz_run_page_contents(p.this, d, mupdf.FzMatrix(), mupdf.FzCookie())
            mupdf.fz_close_device(d)
            self.pages.append(
                dict(
                    size=(r[2] - r[0], r[3] - r[1]),
                    glyphs=d.glyphs,
                    paths=d.paths,
                    images=d.images,
                )
            )

    def font(self, ptr):
        k = int(ptr.this)
        if k not in self.fonts:
            self.fonts[k] = Font(ptr)  # also keeps the address from being reused
        return self.fonts[k]

    def glyphs(self):
        return [g for p in self.pages for g in p["glyphs"]]


# ---- glyphs ------------------------------------------------------------------------------------


def norm(t):
    t = unicodedata.normalize("NFKC", t).replace("\u2011", "-").replace("\u2010", "-").replace("\u00ad", "-")
    return t.casefold() or t


def unknown(t):
    return any("\ue000" <= c <= "\uf8ff" or c == "\ufffd" or c < " " for c in t)


def set_keys(a, b):
    """The text used to line both sides up. Symbol fonts and missing text go by the glyph's shape."""
    known = {}
    for g in a + b:
        g.key = norm(g.text)
        if g.out and not unknown(g.text):
            known.setdefault(g.out.id, g.key)
    for g in a + b:
        if unknown(g.text) and g.out:
            g.key = known.get(g.out.id, f"\ue000{g.out.id};")


def align(a, b, k=3):
    """Pairs of positions of equal items, in order. Anchors on runs that occur once on both sides, then fills the gaps."""

    def gap(i0, i1, j0, j1):
        while i0 < i1 and j0 < j1 and a[i0] == b[j0]:
            yield i0, j0
            i0, j0 = i0 + 1, j0 + 1
        tail = []
        while i0 < i1 and j0 < j1 and a[i1 - 1] == b[j1 - 1]:
            i1, j1 = i1 - 1, j1 - 1
            tail.append((i1, j1))
        if i0 < i1 and j0 < j1 and (i1 - i0) * (j1 - j0) < 4e6:
            for i, j, n in difflib.SequenceMatcher(None, a[i0:i1], b[j0:j1], False).get_matching_blocks():
                for z in range(n):
                    yield i0 + i + z, j0 + j + z
        yield from reversed(tail)

    def once(x):
        c = collections.defaultdict(list)
        for i in range(len(x) - k + 1):
            c[tuple(x[i : i + k])].append(i)
        return {s: v[0] for s, v in c.items() if len(v) == 1}

    ua, ub = once(a), once(b)
    cand = sorted((i, ub[s]) for s, i in ua.items() if s in ub)
    # Longest increasing chain.
    ends, at, back = [], [], [None] * len(cand)
    for n, (_, j) in enumerate(cand):
        p = bisect.bisect_left(ends, j)
        ends[p : p + 1], at[p : p + 1] = [j], [n]
        back[n] = at[p - 1] if p else None
    chain, n = [], at[-1] if at else None
    while n is not None:
        chain.append(cand[n])
        n = back[n]
    out, i0, j0 = [], 0, 0
    for i, j in reversed(chain):
        out += gap(i0, i, j0, j)
        out.append((i, j))
        i0, j0 = i + 1, j + 1
    return out + list(gap(i0, len(a), j0, len(b)))


def words(gs):
    r = []
    for g in gs:
        if r and r[-1][0].word == g.word and r[-1][0].page == g.page:
            r[-1].append(g)
        else:
            r.append([g])
    return r


def pair_glyphs(a, b):
    """[(word's glyph, quire's, 'ligature' or None)], and what only one side has."""
    set_keys(a, b)
    pairs, done = [], set()

    def add(p, q, why=None):
        pairs.append((p, q, why))
        done.update((id(p), id(q)))

    def spell(x, y):
        """Two equal texts, possibly split into glyphs differently."""
        i = j = 0
        while i < len(x) and j < len(y):
            m, n, s, t = i + 1, j + 1, x[i].key, y[j].key
            while s != t and (len(s) < len(t) and m < len(x) or len(t) <= len(s) and n < len(y)):
                if len(s) < len(t):
                    s, m = s + x[m].key, m + 1
                else:
                    t, n = t + y[n].key, n + 1
            add(x[i], y[j], None if (m, n) == (i + 1, j + 1) else "ligature")
            done.update(map(id, x[i:m] + y[j:n]))
            i, j = m, n

    wa, wb = words(a), words(b)
    ta, tb = (["".join(g.key for g in w) for w in x] for x in (wa, wb))
    i0 = j0 = 0
    for i, j in align(ta, tb) + [(len(wa), len(wb))]:
        # Words that were split differently, or where only a letter differs.
        x, y = ([g for w in v for g in w] for v in (wa[i0:i], wb[j0:j]))
        if x and y:
            # Letters that are exactly in place first, or "ooo" and "oo" could pair the wrong ones.
            at = {(q.page, q.key, round(q.x, 2), round(q.y, 2)): q for q in y}
            for p in x:
                if q := at.pop((p.page, p.key, round(p.x, 2), round(p.y, 2)), None):
                    add(p, q)
            x, y = ([g for g in v if id(g) not in done] for v in (x, y))
            for p, q in align([g.key for g in x], [g.key for g in y]):
                add(x[p], y[q])
        if i < len(wa):
            spell(wa[i], wb[j])
        i0, j0 = i + 1, j + 1

    # The rest was drawn in another order, or is another character in the same place.
    def rest(x):
        return [g for g in x if id(g) not in done]

    for same, reach in ((True, 3), (False, 0.4), (True, 1e9)):
        at = collections.defaultdict(list)
        for q in rest(b):
            at[q.page, q.key if same else None].append(q)
        for p in rest(a):
            l = [q for q in at[p.page, p.key if same else None] if id(q) not in done]
            q = min(l, key=lambda q: math.hypot(q.x - p.x, q.y - p.y), default=None)
            if q and math.hypot(q.x - p.x, q.y - p.y) <= reach * (1 if same else abs(p.m[3]) or 1):
                add(p, q)
    order = {id(g): i for i, g in enumerate(a)}
    pairs.sort(key=lambda t: order[id(t[0])])
    return pairs, rest(a), rest(b)


def size(g):
    return math.hypot(g.m[2], g.m[3])


def looks(p, q, why):
    """How a pair of glyphs differs, apart from its place: {kind: (Word's, Quire's)}."""
    r = {}
    if why:
        r["ligature"] = p.text, q.text
    elif p.out and q.out and not p.out.same(q.out):
        a, b = p.font.name, q.font.name
        if a != b:
            r["font"] = a, b
        elif p.font.version != q.font.version:
            r["font version"] = f"{a} {p.font.version}", f"{b} {q.font.version}"
        else:
            r["glyph"] = f"{a} {p.text}", f"{b} {q.text}"
    a, b = size(p), size(q)
    if abs(a - b) > TOL:
        r["size"] = round(a, 3), round(b, 3)
    else:
        # Stretched, slanted or turned text of the same height.
        if max(abs(u - v) for u, v in zip(p.m, q.m)) > max(TOL, a * 0.001):
            r["stretch"] = [round(v, 3) for v in p.m], [round(v, 3) for v in q.m]
    if max(abs(u - v) for u, v in zip(p.colour, q.colour)) > COLOUR or abs(p.alpha - q.alpha) > COLOUR:
        r["colour"] = (*p.colour, p.alpha), (*q.colour, q.alpha)
    if (p.weight is None) != (q.weight is None) or abs((p.weight or 0) - (q.weight or 0)) > TOL:
        r["false bold"] = p.weight, q.weight
    if p.times != q.times:
        r["painted twice"] = p.times, q.times
    if bool(p.clip) != bool(q.clip) or p.clip and max(abs(u - v) for u, v in zip(p.clip, q.clip)) > 0.05:
        if abs(p.x - q.x) < DOT and abs(p.y - q.y) < DOT:
            r["clipping"] = p.clip, q.clip
    return r


class Causes:
    """Differences grouped by kind and size, each with what it pushes along."""

    def __init__(self):
        self.d = {}

    def add(self, kind, key, page, seq, where, word, quire):
        # How large the difference is in points, where that can be said. The gate needs it.
        by = None
        if kind == "size":
            by = round(abs(word - quire), 3)
        elif isinstance(key, str) and re.fullmatch(r"[+-]\d+\.\d+", key):
            by = abs(float(key))
        c = self.d.setdefault(
            f"{kind}|{key}",
            dict(
                kind=kind,
                by=by,
                count=0,
                pushed=0,
                page=page + 1,
                seq=seq,
                where=where,
                word=word,
                quire=quire,
            ),
        )
        c["count"] += 1
        return c

    def list(self):
        return sorted(self.d.values(), key=lambda c: (c["page"], c["seq"]))


def step(v):
    return f"{v:+.2f}"


def compare_glyphs(A, B, causes, stats, marks):
    a, b = A.glyphs(), B.glyphs()
    pairs, only_a, only_b = pair_glyphs(a, b)
    stats["glyphs"] = len(a)
    hist = stats["distance"] = [0] * (len(BINS) + 1)
    stats["names"] = collections.Counter()
    rx = ry = 0.0  # the displacement explained so far
    last = cause = flow = None
    spoiled = False  # the previous glyph's look differs, so its width may
    b_index = {id(g): i for i, g in enumerate(b)}
    a_index = {id(g): i for i, g in enumerate(a)}

    for p, q, why in pairs:
        r = looks(p, q, why)
        if p.font.name != q.font.name and "font" not in r and p.out and q.out:
            stats["names"][f"{p.font.name} = {q.font.name}"] += 1
        where = p.text
        for k, (x, y) in r.items():
            c = causes.add(k, f"{x}>{y}" if k != "clipping" else "", p.page, p.seq, where, x, y)
        dx, dy = q.x - p.x, q.y - p.y
        moved = p.page != q.page or abs(dx) > tol(p.x) or abs(dy) > tol(p.y)
        near = last and a_index[id(p)] - a_index[id(last[0])] == 1 and b_index[id(q)] - b_index[id(last[1])] == 1
        new_line = True
        if near:
            u, v, s = last[0], last[1], size(p)
            down_a, down_b = p.y - u.y, q.y - v.y
            page_a, page_b = p.page != u.page, q.page != v.page
            wrap_a = page_a or down_a > 0.5 * s and p.x < u.x or p.x < u.x - s
            wrap_b = page_b or down_b > 0.5 * s and q.x < v.x or q.x < v.x - s
            new_line = wrap_a
            if page_a != page_b:
                cause = flow = causes.add(
                    "page break",
                    "",
                    p.page,
                    p.seq,
                    where,
                    f"page {p.page + 1}",
                    f"page {q.page + 1}",
                )
            elif wrap_a != wrap_b:
                cause = flow = causes.add(
                    "line break",
                    "",
                    p.page,
                    p.seq,
                    where,
                    *("new line" if w else "same line" for w in (wrap_a, wrap_b)),
                )
            elif wrap_a:
                flow = flow if p.page != q.page else None  # both start a line here: back in step
                rx = 0.0
            if page_a and page_b and p.page == q.page:
                ry = 0.0
        elif last and p.page != last[0].page:
            ry = 0.0
            flow = flow if p.page != q.page else None
        if not near:
            rx = 0.0
        # How far off the document is in all, in points; anything 2 pt off, lost or added counts as 2.
        stats["off"] += 2 if p.page != q.page else min(2, max(abs(dx), abs(dy))) if moved else 0
        if p.page != q.page:
            hist[-1] += 1
            if not flow:
                cause = flow = causes.add(
                    "page",
                    "",
                    p.page,
                    p.seq,
                    where,
                    f"page {p.page + 1}",
                    f"page {q.page + 1}",
                )
            cause["pushed"] += 1
        else:
            hist[bisect.bisect_left(BINS, max(abs(dx) - tol(p.x) + TOL, abs(dy) - tol(p.y) + TOL))] += 1
            if moved:
                known = True
                if flow:
                    pass
                else:
                    if abs(dy - ry) > tol(p.y):
                        k = "line height or spacing" if new_line else "baseline"
                        cause = causes.add(
                            k,
                            step(dy - ry),
                            p.page,
                            p.seq,
                            where,
                            round(p.y, 3),
                            round(q.y, 3),
                        )
                        known = False
                    if abs(dx - rx) > tol(p.x):
                        if new_line or not near:
                            cause = causes.add(
                                "line start",
                                step(dx - rx),
                                p.page,
                                p.seq,
                                where,
                                round(p.x, 3),
                                round(q.x, 3),
                            )
                            known = False
                        elif not spoiled:
                            u, v = last[0], last[1]
                            cause = causes.add(
                                "advance",
                                step(dx - rx),
                                p.page,
                                p.seq,
                                u.text,
                                round(p.x - u.x, 3),
                                round(q.x - v.x, 3),
                            )
                            known = False
                if known and cause:
                    cause["pushed"] += 1
            rx, ry = dx, dy
        if moved or r:
            stats["inexact"] += 1
            marks.append((p, q, [*r, *(["position"] if moved else [])]))
        spoiled = bool(r.keys() & {"font", "font version", "glyph", "ligature", "size", "stretch"})
        last = p, q
    # Both leftovers sit next to a neighbour that has a place in Word's order.
    for g in only_a:
        causes.add("missing glyph", "", g.page, g.seq, g.text, f"({g.x:.2f}, {g.y:.2f})", None)
        marks.append((g, None, ["missing"]))
    at, extra = {id(q): p.seq for p, q, _ in pairs}, {id(g) for g in only_b}
    seq = 0
    for g in b:
        seq = at.get(id(g), seq)
        if id(g) in extra:
            causes.add("extra glyph", "", g.page, seq, g.text, None, f"({g.x:.2f}, {g.y:.2f})")
    marks += [(None, g, ["extra"]) for g in only_b]
    stats["inexact"] += len(only_a) + len(only_b)
    stats["off"] += 2 * (len(only_a) + len(only_b))
    return pairs


# ---- lines, shapes and images -------------------------------------------------------------------


def dashes(x0, x1, pen):
    """The drawn parts of a line from x0 to x1."""
    d, phase = pen[3], pen[4]
    if not d or sum(d) <= 0:
        return [(x0, x1)]
    if len(d) % 2:
        d = d * 2
    out, x, i = [], x0 - phase % sum(d), 0
    while x < x1 and len(out) < 5000:
        if i % 2 == 0 and x + d[i % len(d)] > x0:
            out.append((max(x, x0), min(x + d[i % len(d)], x1)))
        x, i = x + d[i % len(d)], i + 1
    return out


def rectangles(p):
    """A path as filled upright rectangles, or None when it is any other shape. Lines are thin rectangles, so it doesn't
    matter whether a border was filled or stroked, or drawn in pieces."""
    _, ops, _, _, _, pen, _ = p
    subs, cur = [], []
    for o in ops:
        if o[0] == "c":
            return None
        if o[0] == "m":
            if len(cur) > 1:
                subs.append((cur, False))
            cur = [o[1]]
        elif o[0] == "l":
            cur.append(o[1])
        elif len(cur) > 1:
            subs.append((cur, True))
            cur = cur[:1]
    if len(cur) > 1:
        subs.append((cur, False))
    r = []
    for pts, closed in subs:
        if closed and pts[0] != pts[-1]:
            pts = pts + pts[:1]
        if any(abs(a[0] - b[0]) > 1e-3 and abs(a[1] - b[1]) > 1e-3 for a, b in zip(pts, pts[1:])):
            return None
        xs, ys = [p[0] for p in pts], [p[1] for p in pts]
        x0, y0, x1, y1 = min(xs), min(ys), max(xs), max(ys)
        if not pen:
            corners = {(round(x, 3), round(y, 3)) for x, y in pts}
            if len(corners) > 4 or len(subs) > 1 and p[4]:
                return None
            if x1 > x0 and y1 > y0:
                r.append((x0, y0, x1, y1))
            continue
        w = pen[0] / 2
        if w <= 0 or pen[1] == 1 and pen[0] > 0.5 or pen[2] == 1 and len(pts) > 2 and pen[0] > 0.5:
            return None  # hairlines and round ends
        for a, b in zip(pts, pts[1:]):
            # Corners are filled; open ends stop at the end point unless the cap is square.
            ends = [w if pen[1] == 2 or closed or (e not in (pts[0], pts[-1])) else 0 for e in (a, b)]
            if pen[3]:
                ends = [0, 0]
            i = 0 if abs(a[1] - b[1]) <= 1e-3 else 1
            if a[i] > b[i]:
                a, b, ends = b, a, ends[::-1]
            for u, v in dashes(a[i], b[i], pen):
                u, v = (
                    (u - ends[0] if u == a[i] else u),
                    (v + ends[1] if v == b[i] else v),
                )
                r.append((u, a[1] - w, v, a[1] + w) if i == 0 else (a[0] - w, u, a[0] + w, v))
    return r


def snap(vals, eps=0.021):
    """{value: a value shared by all closer than Word's rounding}"""
    r, first, prev = {}, None, None
    for v in sorted(set(vals)):
        if prev is None or v - prev > eps:
            first = v
        r[v] = first
        prev = v
    return r


def merge(rs):
    """The largest rectangles the given ones form together: [(box, first seq)]."""
    sx, sy = (
        snap([v for r in rs for v in (r[0][0], r[0][2])]),
        snap([v for r in rs for v in (r[0][1], r[0][3])]),
    )
    cur = {}
    for b, s in rs:
        k = sx[b[0]], sy[b[1]], sx[b[2]], sy[b[3]]
        if void(k):
            k = b
        cur[k] = min(s, cur.get(k, s))

    def along(d, i):
        lanes = collections.defaultdict(list)
        for k, s in d.items():
            lanes[k[1 - i], k[3 - i]].append((k[i], k[2 + i], s))
        out = {}
        for (u, v), l in lanes.items():
            l.sort()
            run = list(l[0])
            for x0, x1, s in l[1:] + [(math.inf, math.inf, 0)]:
                if x0 <= run[1]:
                    run[1], run[2] = max(run[1], x1), min(run[2], s)
                else:
                    out[(run[0], u, run[1], v) if i == 0 else (u, run[0], v, run[1])] = run[2]
                    run = [x0, x1, s]
        return out

    h, v = along(cur, 0), along(cur, 1)
    both = {**along(v, 0), **along(h, 1), **h, **v}
    ks = np.array(list(both))
    if len(ks) > 4000:
        return list(both.items())
    keep = []
    for i, k in enumerate(ks):
        inside = (ks[:, 0] <= k[0]) & (ks[:, 1] <= k[1]) & (ks[:, 2] >= k[2]) & (ks[:, 3] >= k[3])
        if inside.sum() == 1:
            keep.append((tuple(map(float, k)), both[tuple(k)]))
    return keep


def objects(page):
    """(rectangles by colour, other shapes) of a page."""
    rects, shapes = collections.defaultdict(list), []
    drawn = min(
        [g.seq for g in page["glyphs"]] + [i["seq"] for i in page["images"]],
        default=math.inf,
    )
    w, h = page["size"]
    for p in page["paths"]:
        seq, ops, colour, alpha, eo, pen, clip = p
        r = rectangles(p)
        if r is None:
            pts = [q for o in ops for q in o[1:]]
            e = pen[0] / 2 if pen else 0
            box = (
                min(q[0] for q in pts) - e,
                min(q[1] for q in pts) - e,
                max(q[0] for q in pts) + e,
                max(q[1] for q in pts) + e,
            )
            if not void(cut((box[0] - 0.01, box[1] - 0.01, box[2] + 0.01, box[3] + 0.01), clip)):
                shapes.append(
                    dict(
                        seq=seq,
                        ops=ops,
                        colour=colour,
                        alpha=alpha,
                        pen=pen,
                        box=box,
                        clip=clip,
                    )
                )
            continue
        for b in r:
            b = cut(b, clip)
            blank = (
                colour == (1.0, 1.0, 1.0)
                and seq < drawn
                and not rects
                and not shapes
                and b[2] - b[0] > w - 1
                and b[3] - b[1] > h - 1
            )
            if not void(b) and not blank:
                rects[tuple(round(c * 255) / 255 for c in colour), alpha].append((b, seq))
    return {k: merge(v) for k, v in rects.items()}, shapes


def nearest(a, b, dist, limit):
    """Greedy pairs of closest items: (pairs, left of a, left of b)."""
    out = []
    if len(a) * len(b) >= 4e6:  # too many to try every pair: first only what is within a point
        box = lambda t: t["box"] if isinstance(t, dict) else t[0]
        cell = lambda t: (math.floor(box(t)[0]), math.floor(box(t)[1]))
        at = collections.defaultdict(list)
        for j, y in enumerate(b):
            at[cell(y)].append(j)
        near = (
            (i, j)
            for i, x in enumerate(a)
            for u in (-1, 0, 1)
            for v in (-1, 0, 1)
            for j in at.get((cell(x)[0] + u, cell(x)[1] + v), ())
        )
        c = sorted(t for i, j in near if (t := (dist(a[i], b[j]), i, j))[0] <= min(limit, 1))
        out, a, b = greedy(a, b, c, limit)
    c = sorted((dist(x, y), i, j) for i, x in enumerate(a) for j, y in enumerate(b)) if len(a) * len(b) < 4e6 else []
    more, a, b = greedy(a, b, c, limit)
    return out + more, a, b


def greedy(a, b, c, limit):
    ia, ib, out = set(), set(), []
    for d, i, j in c:
        if d > limit:
            break
        if i not in ia and j not in ib:
            ia.add(i), ib.add(j), out.append((a[i], b[j]))
    return (
        out,
        [x for i, x in enumerate(a) if i not in ia],
        [x for j, x in enumerate(b) if j not in ib],
    )


def edges(a, b):
    return tuple(round(q - p, 3) for p, q in zip(a, b))


def far(a, b):
    return max(abs(p - q) for p, q in zip(a, b))


def same_area(a, b):
    """Do two sets of rectangles cover the same area, whatever pieces they are made of?"""
    if not a or not b or len(a) + len(b) > 600:
        return False
    sx, sy = (snap([v for r in a + b for v in (r[i], r[i + 2])]) for i in (0, 1))
    xs, ys = sorted(set(sx.values())), sorted(set(sy.values()))
    g = [np.zeros((len(ys), len(xs)), bool) for _ in "ab"]
    for m, l in zip(g, (a, b)):
        for r in l:
            m[
                ys.index(sy[r[1]]) : ys.index(sy[r[3]]),
                xs.index(sx[r[0]]) : xs.index(sx[r[2]]),
            ] = True
    return bool((g[0] == g[1]).all())


def pixels(im):
    p = mupdf.fz_get_pixmap_from_image(
        im[2], mupdf.FzIrect(0, 0, im[0], im[1]), mupdf.FzMatrix(im[0], 0, 0, im[1], 0, 0)
    )[0]
    x = pymupdf.Pixmap("raw", p)
    if x.colorspace and x.colorspace.n != 3:
        x = pymupdf.Pixmap(pymupdf.csRGB, x)
    return (
        np.frombuffer(x.samples, np.uint8)
        .reshape(x.height, x.stride)[:, : x.width * x.n]
        .reshape(x.height, x.width, x.n)
    )


def same_image(a, b):
    """'' for the same pixels, or what differs."""
    if a["alpha"] != b["alpha"]:
        return "transparency"
    if not a["pix"] or not b["pix"]:
        return ""
    if a["pix"][:2] != b["pix"][:2]:
        return f"{a['pix'][0]}x{a['pix'][1]} > {b['pix'][0]}x{b['pix'][1]} pixels"
    try:
        p, q = pixels(a["pix"]), pixels(b["pix"])
    except Exception as e:
        return f"can't decode ({type(e).__name__})"
    if p.shape[:2] != q.shape[:2]:
        return f"{p.shape[1]}x{p.shape[0]} > {q.shape[1]}x{q.shape[0]} pixels"
    n = min(p.shape[2], q.shape[2], 3)
    p, q = p[..., :n], q[..., :n]
    if np.array_equal(p, q):
        return ""
    d = (np.maximum(p, q) - np.minimum(p, q)).max(2)
    return f"{(d > 0).mean():.1%} of its pixels, by up to {d.max()}"


def compare_objects(n, pa, pb, pairs, causes, stats, marks, soft):
    """Lines, shapes and images of one page. `soft`: what differs within the tolerance, which can still change pixels."""
    tints = [collections.defaultdict(set) for _ in "ab"]
    shade = lambda c: tuple(round(v * 255) for v in c)
    for t, page in zip(tints, (pa, pb)):
        for p in page["paths"]:
            t[shade(p[2])].add(p[2])
    for p in pa["paths"]:
        if tints[1].get(shade(p[2]), {p[2]}) != tints[0][shade(p[2])]:
            soft.append(("colour rounding", cut(path_box(p), p[6])))
    here = sorted(
        ((p.y, q.x - p.x, q.y - p.y) for p, q, _ in pairs if p.page == n == q.page),
        key=lambda t: t[0],
    )
    ys = [t[0] for t in here]

    def pushed(box, d):
        """Does it move exactly like the text around it?"""
        i = bisect.bisect_left(ys, box[1])
        return any(
            far((d[0], d[1]), t[1:]) <= 2 * TOL or abs(d[0]) <= 2 * TOL and abs(d[1] - t[2]) <= 2 * TOL
            for t in here[max(0, i - 1) : i + 2] + here[max(0, bisect.bisect_left(ys, box[3]) - 1) :][:2]
        )

    def report(kind, a, b, seq):
        """One pair of objects whose boxes differ."""
        d = edges(a, b)
        c = causes.add(
            f"{kind} position",
            d,
            n,
            seq,
            "",
            [round(v, 3) for v in a],
            [round(v, 3) for v in b],
        )
        if far((d[0], d[1]), (d[2], d[3])) <= 2 * TOL and pushed(a, d):
            c["count"] -= 1
            c["pushed"] += 1
            c["kind"] = f"{kind} moved with the text"

    def bad(a, b, why):
        wrong.add((a, b))
        marks.append((a, b, [why]))

    wrong = set()
    ra, sa = objects(pa)
    rb, sb = objects(pb)
    kind = lambda b: "line" if min(b[2] - b[0], b[3] - b[1]) <= 6.1 else "fill"
    limit = 8 * TOL
    left_a, left_b = [], []
    for k in {**ra, **rb}:
        x, y = ra.get(k, []), rb.get(k, [])
        stats["objects"] += len(x)
        got, x, y = nearest(x, y, lambda p, q: far(p[0], q[0]), 4 * TOL)
        soft += [("rounding", p[0]) for p, q in got if far(p[0], q[0]) > 1e-4]
        if x and same_area([r[0] for r in x], [r[0] for r in y]):
            continue
        left_a += [(b, s, k) for b, s in x]
        left_b += [(b, s, k) for b, s in y]
    # First the same colour, then the same place in another colour.
    size_of = lambda b: (b[2] - b[0], b[3] - b[1])
    got, left_a, left_b = nearest(
        left_a,
        left_b,
        lambda p, q: far(p[0], q[0]) if p[2] == q[2] and kind(p[0]) == kind(q[0]) else 1e9,
        40,
    )
    for p, q in got:
        report(kind(p[0]), p[0], q[0], p[1])
        bad(p[0], q[0], "line or shape")
    got, left_a, left_b = nearest(left_a, left_b, lambda p, q: far(p[0], q[0]), 0.5)
    for p, q in got:
        causes.add(
            f"{kind(p[0])} colour",
            f"{p[2]}>{q[2]}",
            n,
            p[1],
            "",
            (*p[2][0], p[2][1]),
            (*q[2][0], q[2][1]),
        )
        bad(p[0], q[0], "colour")
    for p in left_a:
        causes.add(f"missing {kind(p[0])}", "", n, p[1], "", [round(v, 2) for v in p[0]], None)
        bad(p[0], None, "missing")
    for q in left_b:
        causes.add(f"extra {kind(q[0])}", "", n, q[1], "", None, [round(v, 2) for v in q[0]])
        bad(None, q[0], "extra")

    stats["objects"] += len(sa) + len(pa["images"])
    got, xa, xb = nearest(
        sa,
        sb,
        lambda p, q: far(p["box"], q["box"]) + (50 if (p["pen"] is None) != (q["pen"] is None) else 0),
        60,
    )
    for p, q in got:
        w = p["pen"], q["pen"]
        if far(p["box"], q["box"]) > limit / 2:
            report("shape", p["box"], q["box"], p["seq"])
            bad(p["box"], q["box"], "line or shape")
        elif [o[0] for o in p["ops"]] != [o[0] for o in q["ops"]] or any(
            far(u, v) > 2 * TOL for o, r in zip(p["ops"], q["ops"]) for u, v in zip(o[1:], r[1:])
        ):
            causes.add(
                "shape outline",
                "",
                n,
                p["seq"],
                "",
                f"{len(p['ops'])} steps",
                f"{len(q['ops'])} steps",
            )
            bad(p["box"], q["box"], "outline")
        if far(p["colour"], q["colour"]) > COLOUR or p["alpha"] != q["alpha"]:
            causes.add(
                "shape colour",
                f"{p['colour']}>{q['colour']}",
                n,
                p["seq"],
                "",
                (*p["colour"], p["alpha"]),
                (*q["colour"], q["alpha"]),
            )
            bad(p["box"], q["box"], "colour")
        if all(w) and (
            abs(w[0][0] - w[1][0]) > TOL
            or w[0][1:3] != w[1][1:3]
            or len(w[0][3]) != len(w[1][3])
            or far(w[0][3] or (0,), w[1][3] or (0,)) > 2 * TOL
        ):
            causes.add("pen", f"{w}", n, p["seq"], "", *w)
            bad(p["box"], q["box"], "outline")
    for p in xa:
        causes.add("missing shape", "", n, p["seq"], "", [round(v, 2) for v in p["box"]], None)
        bad(p["box"], None, "missing")
    for q in xb:
        causes.add("extra shape", "", n, q["seq"], "", None, [round(v, 2) for v in q["box"]])
        bad(None, q["box"], "extra")

    got, xa, xb = nearest(
        pa["images"],
        pb["images"],
        lambda p, q: far(p["box"], q["box"]) + (0 if p["kind"] == q["kind"] else 1e9),
        200,
    )
    for p, q in got:
        turned = far(p["m"], q["m"]) if p["pix"] else 0
        if far(p["box"], q["box"]) > 2 * TOL:
            report("image", p["box"], q["box"], p["seq"])
            bad(p["box"], q["box"], "image")
        elif turned > 4 * TOL:
            causes.add("image turned or cropped", "", n, p["seq"], "", p["m"], q["m"])
            bad(p["box"], q["box"], "image")
        if why := same_image(p, q):
            causes.add("image content", why, n, p["seq"], "", why, "")
            bad(p["box"], q["box"], "image")
    for p in xa:
        causes.add(
            f"missing {p['kind']}",
            "",
            n,
            p["seq"],
            "",
            [round(v, 2) for v in p["box"]],
            None,
        )
        bad(p["box"], None, "missing")
    for q in xb:
        causes.add(
            f"extra {q['kind']}",
            "",
            n,
            q["seq"],
            "",
            None,
            [round(v, 2) for v in q["box"]],
        )
        bad(None, q["box"], "extra")
    stats["objects_inexact"] += len(wrong)
    stats["off"] += sum(min(2, far(a, b)) if a and b else 2 for a, b in wrong)
    stats["objects"] += sum(a is None for a, _ in wrong)  # so that the share can't pass 100%


# ---- pixels -------------------------------------------------------------------------------------


def draw(page, dpi):
    x = page.get_pixmap(dpi=dpi, colorspace=pymupdf.csRGB, alpha=False, annots=False)
    return np.frombuffer(x.samples, np.uint8).reshape(x.height, x.width, 3)


WHY = ("missing", "extra", "font", "font version", "glyph", "ligature", "outline", "size", "stretch", "colour", "false bold",
       "painted twice", "clipping", "image", "line or shape", "position")  # fmt: skip


def crossed(tile, pa, pb, pairs):
    """Do two things overlap here that Word and Quire draw in the opposite order?"""
    over = lambda b: not void(cut(b, tile))
    items = [(p.box, p.seq, q.seq) for p, q, _ in pairs if over(p.box)]
    for a, b in zip(pa["images"], pb["images"]):
        if over(a["box"]):
            items.append((a["box"], a["seq"], b["seq"]))
    boxes = [[(b, p[0], p[2]) for p in pg["paths"] for b in [cut(path_box(p), p[6])] if over(b)] for pg in (pa, pb)]
    for x, y in nearest(*boxes, lambda p, q: far(p[0], q[0]) + (0 if far(p[2], q[2]) < COLOUR else 1e9), 1)[0]:
        items.append((x[0], x[1], y[1]))
    items = items[:200]
    return any(
        (a[1] - b[1]) * (a[2] - b[2]) < 0 and not void(cut(cut(a[0], b[0]), tile))
        for i, a in enumerate(items)
        for b in items[:i]
    )


def path_box(p):
    pts = [q for o in p[1] for q in o[1:]]
    e = p[5][0] / 2 if p[5] else 0
    return (
        min(q[0] for q in pts) - e,
        min(q[1] for q in pts) - e,
        max(q[0] for q in pts) + e,
        max(q[1] for q in pts) + e,
    )


def compare_pixels(n, A, B, dpi, pairs, marks, soft, png):
    """(pixels that differ, pixels, largest step, {why: pixels}) for a page."""
    x, y = draw(A.doc[n], dpi), draw(B.doc[n], dpi)
    total = max(x.shape[0], y.shape[0]) * max(x.shape[1], y.shape[1])
    if x.shape != y.shape:  # the part both have is still compared
        h, w = min(x.shape[0], y.shape[0]), min(x.shape[1], y.shape[1])
        x, y = (np.ascontiguousarray(v[:h, :w]) for v in (x, y))
        beyond = total - h * w
    else:
        beyond = 0
    if x.tobytes() == y.tobytes():
        return beyond, total, 255 if beyond else 0, {"page size": beyond} if beyond else {}
    d = np.maximum(x, y) - np.minimum(x, y)
    d = np.maximum(np.maximum(d[..., 0], d[..., 1]), d[..., 2])
    mask, s, why = d > 0, dpi / 72, collections.Counter()
    count = int(mask.sum()) + beyond
    if beyond:
        why["page size"] = beyond
    if png:
        v = np.full((*mask.shape, 3), 255, np.uint8)
        dark = x.min(2).astype(int) - y.min(2)
        v[mask & (dark < 0)], v[mask & (dark >= 0)] = (220, 0, 0), (0, 80, 255)
        out = np.concatenate([x, y, v], 1)
        pymupdf.Pixmap(pymupdf.csRGB, out.shape[1], out.shape[0], out.tobytes(), False).save(
            f"{png}-p{n + 1}-{dpi}dpi.png"
        )

    def take(box, name):
        x0, y0 = max(0, int(box[0] * s) - 2), max(0, int(box[1] * s) - 2)
        part = mask[
            y0 : max(0, math.ceil(box[3] * s) + 2),
            x0 : max(0, math.ceil(box[2] * s) + 2),
        ]
        if c := int(part.sum()):
            why[name] += c
            part[:] = False

    for _, name, box in marks.get(n, ()):
        take(box, name)
    if mask.any():  # within the tolerance, yet on the other side of a pixel or a shade
        for p, q, _ in pairs:
            if abs(p.x - q.x) > 1e-4 or abs(p.y - q.y) > 1e-4 or far(p.m, q.m) > 1e-4:
                take(p.box, "rounding")
            elif far(p.colour, q.colour) > 1e-4:
                take(p.box, "colour rounding")
        for name, box in soft:
            take(box, name)
    if mask.any():
        t = max(16, dpi // 8)
        for i in range(0, mask.shape[0], t):
            for j in range(0, mask.shape[1], t):
                part = mask[i : i + t, j : j + t]
                if c := int(part.sum()):
                    tile = (j / s, i / s, (j + t) / s, (i + t) / s)
                    why["drawing order" if crossed(tile, A.pages[n], B.pages[n], pairs) else "unexplained"] += c
    return count, total, int(d.max()), dict(why)


# ---- documents ----------------------------------------------------------------------------------


def compare(word, quire, dpis=(150,), png=None):
    """Everything about one document, as plain data."""
    A, B = Pdf(word), Pdf(quire)
    causes, stats, marks = Causes(), collections.Counter(), []
    stats["pages"] = [len(A.pages), len(B.pages)]
    for i, (p, q) in enumerate(zip(A.pages, B.pages)):
        if far(p["size"], q["size"]) > 2 * TOL:
            causes.add(
                "page size",
                f"{p['size']}>{q['size']}",
                i,
                -1,
                "",
                [round(v, 2) for v in p["size"]],
                [round(v, 2) for v in q["size"]],
            )
    pairs = compare_glyphs(A, B, causes, stats, marks)
    soft = collections.defaultdict(list)
    for i in range(max(stats["pages"])):
        if i >= min(stats["pages"]):
            causes.add("page count", "", i, math.inf, "", len(A.pages), len(B.pages))
            continue
        some = []
        compare_objects(i, A.pages[i], B.pages[i], pairs, causes, stats, some, soft[i])
        marks += [(a and (i, a), b and (i, b), k) for a, b, k in some]
    shown = causes.list()
    for c in shown:
        c.pop("seq")
    notes = [f"same outlines under another font name: {k} ({v})" for k, v in stats.pop("names").items()]
    ha, hb = ({f.name: f.hints for f in x.fonts.values() if f.file[0]} for x in (A, B))
    if lost := sorted(k for k in ha.keys() & hb.keys() if ha[k] != hb[k]):
        notes.append("hinting programs differ, which this renderer ignores but others may use: " + ", ".join(lost))
    r = dict(
        **{
            k: stats[k]
            for k in (
                "pages",
                "glyphs",
                "inexact",
                "objects",
                "objects_inexact",
                "distance",
            )
        },
        off=round(stats["off"], 2),
        layout=not shown,
        first=shown[0] if shown else None,
        causes=shown,
        notes=notes,
        pixels={},
    )
    here = collections.defaultdict(list)  # what differs on each page, worst first
    for a, b, k in marks:
        name = min(k, key=WHY.index)
        for g in (a, b):
            if g:
                page, box = (g.page, g.box) if isinstance(g, Glyph) else g
                here[page].append((WHY.index(name), name, box))
    for l in here.values():
        l.sort()
    on = collections.defaultdict(list)
    for t in pairs:
        if t[0].page == t[1].page:
            on[t[0].page].append(t)
    for dpi in dpis:
        t = dict(differ=0, total=0, step=0, pages=0, why=collections.Counter())
        for i in range(max(stats["pages"])):
            if i >= min(stats["pages"]):
                p = (A if i < len(A.pages) else B).pages[i]["size"]
                c = int(p[0] * p[1] * (dpi / 72) ** 2)
                res = c, c, 255, {"page count": c}
            else:
                res = compare_pixels(i, A, B, dpi, on[i], here, soft[i], png)
            t["differ"] += res[0]
            t["total"] += res[1]
            t["step"] = max(t["step"], res[2])
            t["pages"] += res[0] > 0
            t["why"].update(res[3])
        r["pixels"][str(dpi)] = t
    r["exact"] = r["layout"] and all(not t["differ"] for t in r["pixels"].values())
    return r


def job(a):
    name, word, quire, dpis, png = a
    pymupdf.TOOLS.set_aa_level(8)
    pymupdf.TOOLS.mupdf_display_errors(False)
    try:
        return name, compare(word, quire, dpis, png and f"{png}/{re.sub(r'[^A-Za-z0-9_.-]', '_', name)}")
    except Exception as e:
        return name, dict(error=f"{type(e).__name__}: {e}", exact=False, layout=False)


def build():
    if c := os.environ.get("QUIRE_CLI"):
        return c
    wt = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    r = subprocess.run(
        ["cargo", "build", "-q", "--profile", "fast", "-p", "quire-cli"],
        cwd=wt,
        capture_output=True,
        text=True,
    )
    if r.returncode:
        sys.exit("BUILD FAILED\n" + r.stderr[-5000:])
    return wt + "/target/fast/quire-cli"


def quire_pdfs(cli, docs):
    """{document: Quire's PDF}, in batches, since starting Quire costs more than most documents."""

    def batch(l):
        subprocess.run(
            [cli, "pdfs", "--accept"],
            input="".join(f"{d}\t{o}\n" for d, o in l),
            capture_output=True,
            text=True,
            timeout=60 + 10 * len(l),
        )

    for i in range(0, len(docs), 50):
        try:
            batch(docs[i : i + 50])
        except subprocess.TimeoutExpired:
            pass
        for d, o in docs[i : i + 50]:
            if not os.path.exists(o):  # one that crashes takes the rest of its batch along
                try:
                    subprocess.run([cli, "pdf", d, o, "--accept"], capture_output=True, timeout=60)
                except subprocess.TimeoutExpired:
                    pass


def find(paths):
    """[(name, Word's PDF, Quire's PDF or None, document or None)]"""
    r = []
    for p in paths:
        l = (
            sorted(glob.glob(glob.escape(p) + "/*.word.pdf"))
            if os.path.isdir(p)
            else [re.sub(r"(\.word\.pdf|\.\w+)$", "", p) + ".word.pdf"]
        )
        for w in l:
            stem = w[: -len(".word.pdf")]
            if not os.path.exists(w):
                sys.exit(f"no Word PDF for {p}")
            q = stem + ".q.pdf"
            doc = next(
                (stem + e for e in (".doc", ".docx", ".odt") if os.path.exists(stem + e)),
                None,
            )
            if p.lower().endswith((".doc", ".docx", ".odt")):
                doc = p
            r.append((os.path.basename(stem), w, q if os.path.exists(q) else None, doc))
    return r


def percent(a, b):
    """Never rounds up to 100."""
    v = 100 * a / b if b else 100.0
    return f"{math.floor(v * 10) / 10:.1f}%"


def say(c, text=True):
    s = f"{c['kind']}: page {c['page']}"
    if text and c["where"]:
        s += f", {c['where']!r}"
    if c["word"] is not None or c["quire"] is not None:
        s += f", Word {c['word']}, Quire {c['quire']}" if text or c["kind"] not in ("ligature", "glyph") else ""
    s += f"  x{c['count']}" if c["count"] != 1 else ""
    return s + (f", moves {c['pushed']} more" if c["pushed"] else "")


def show(name, r, n):
    if "error" in r:
        return print(f"{name}: FAILED {r['error']}")
    pix = "  ".join(f"{d} dpi: {t['differ']} px differ" for d, t in r["pixels"].items())
    good = r["glyphs"] - min(r["inexact"], r["glyphs"])
    print(f"{name}: {'EXACT' if r['exact'] else 'layout exact' if r['layout'] else 'differs'}  pages {r['pages'][1]}/{r['pages'][0]}  "
          f"glyphs exact {percent(good, r['glyphs'])} of {r['glyphs']}  objects wrong {r['objects_inexact']} of {r['objects']}  {pix}")  # fmt: skip
    if n:
        if r["first"]:
            print("   first:", say(r["first"]))
        rest = sorted(
            (c for c in r["causes"] if c is not r["first"]),
            key=lambda c: -c["count"] - c["pushed"],
        )
        for c in rest[:n]:
            print("   also: ", say(c))
        if len(rest) > n:
            print(f"   and {len(rest) - n} more kinds or sizes of difference")
        for d, t in r["pixels"].items():
            if t["differ"]:
                print(
                    f"   {d} dpi, largest step {t['step']}/255:",
                    ", ".join(f"{k} {v}" for k, v in collections.Counter(t["why"]).most_common()),
                )
        for x in r["notes"]:
            print("   note: ", x)


def summary(rs):
    ok = [r for r in rs.values() if "error" not in r]
    print(f"\n{len(rs)} documents, {len(rs) - len(ok)} failed. Exact: {sum(r['exact'] for r in ok)}. Layout exact: {sum(r['layout'] for r in ok)}. "
          f"Page counts right: {sum(r['pages'][0] == r['pages'][1] for r in ok)}. Renderer: {RENDERER}")  # fmt: skip
    if not ok:
        return
    n = sum(r["glyphs"] for r in ok)
    d = [sum(r["distance"][i] for r in ok) for i in range(len(BINS) + 1)]
    print(
        f"Glyphs: {n}, exact {percent(n - min(n, sum(r['inexact'] for r in ok)), n)}. Distance from Word's position, cumulative:"
    )
    c = 0
    names = [
        "the tolerance",
        "0.03 pt",
        "half a dot",
        "one dot",
        "0.25 pt",
        "0.75 pt",
        "2 pt",
        "further or another page",
    ]
    print("  " + ", ".join(f"{k} {percent(c := c + v, n)}" for k, v in zip(names, d)))
    print(f"Lines, shapes and images: {sum(r['objects'] for r in ok)}, wrong {sum(r['objects_inexact'] for r in ok)}")
    for dpi in ok[0]["pixels"]:
        t = [r["pixels"][dpi] for r in ok]
        print(
            f"Pixels at {dpi} dpi: {sum(x['differ'] for x in t)} of {sum(x['total'] for x in t)} differ, {sum(not x['differ'] for x in t)} documents have none"
        )
    kinds, docs, firsts = (
        collections.Counter(),
        collections.Counter(),
        collections.Counter(),
    )
    for r in ok:
        for k in {c["kind"] for c in r["causes"]}:
            docs[k] += 1
        for x in r["causes"]:
            kinds[x["kind"]] += x["count"]
        if r["first"]:
            firsts[r["first"]["kind"]] += 1
    print("Causes (times, documents, first in):")
    for k, v in kinds.most_common():
        print(f"  {k:30} {v:7} {docs[k]:5} {firsts[k]:5}")


def paired(old, new, names=True):
    """Compares two saved runs, document by document and kind by kind."""
    a, b = (json.load(open(f))["documents"] for f in (old, new))
    if a.keys() != b.keys():
        print(f"only in one run: {len(a.keys() ^ b.keys())}")
    both = [k for k in a if k in b]
    better, worse = [], []
    kinds = collections.defaultdict(lambda: [0, 0])
    for k in both:
        x, y = a[k], b[k]
        if "error" in x or "error" in y:
            if ("error" in x) != ("error" in y):
                (worse if "error" in y else better).append(f"{k}: {'now' if 'error' in y else 'no longer'} fails")
            continue
        for i, r in enumerate((x, y)):
            for c in r["causes"]:
                kinds[c["kind"]][i] += c["count"]
        px = lambda r: sum(t["differ"] for t in r["pixels"].values())
        s = lambda r: (
            r["exact"],
            r["layout"],
            r["pages"][0] == r["pages"][1],
            -(r["inexact"] + r["objects_inexact"]),
            -r["off"],
            -px(r),
        )
        if s(x) != s(y):
            l = f"{k if names else 'a document'}: wrong {x['inexact'] + x['objects_inexact']} > {y['inexact'] + y['objects_inexact']}, off {x['off']:.0f} > {y['off']:.0f} pt, pixels {px(x)} > {px(y)}"
            for t, f in (
                ("exact", lambda r: r["exact"]),
                ("layout exact", lambda r: r["layout"]),
                ("page count right", lambda r: r["pages"][0] == r["pages"][1]),
            ):
                if f(x) != f(y):
                    l += f", {'now' if f(y) else 'NO LONGER'} {t}"
            (better if s(y) > s(x) else worse).append(l)
    print(
        f"{len(both)} documents: {len(better)} better, {len(worse)} worse, {len(both) - len(better) - len(worse)} unchanged"
    )
    for t, l in (("worse", worse), ("better", better)):
        for x in l[:40]:
            print(f"  {t}  {x}")
    for k, (x, y) in sorted(kinds.items(), key=lambda t: t[1][1] - t[1][0]):
        if x != y:
            print(f"  {k:30} {x} > {y}")
    return worse


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("paths", nargs="+")
    p.add_argument("--paired", action="store_true")
    p.add_argument("--dpi", default="150")
    p.add_argument("--json")
    p.add_argument("--png")
    p.add_argument("--cli")
    p.add_argument("--totals", action="store_true")
    p.add_argument("-j", type=int, default=5)
    p.add_argument("-n", type=int, default=6, help="differences to list per document")
    a = p.parse_args()
    if a.paired:
        sys.exit(bool(paired(*a.paths, not a.totals)))
    dpis = [] if a.dpi == "none" else [int(x) for x in a.dpi.split(",")]
    if a.png:
        os.makedirs(a.png, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="exact-") as d:
        if len(a.paths) == 2 and all(x.endswith(".pdf") for x in a.paths):
            jobs = [("comparison", *a.paths)]
        else:
            todo, jobs = [], []
            for i, (name, w, q, doc) in enumerate(find(a.paths)):
                if not q or doc and a.cli:
                    if not doc:
                        sys.exit(f"{name}: neither a Quire PDF nor a document")
                    q = f"{d}/{i}.pdf"
                    todo.append((os.path.abspath(doc), q))
                jobs.append((name if name not in {j[0] for j in jobs} else f"{name}-{i}", w, q))
            if todo:
                quire_pdfs(a.cli or build(), todo)
        rs = {}
        with ProcessPoolExecutor(max(1, min(a.j, len(jobs)))) as ex:
            for name, r in ex.map(job, [(*j, dpis, a.png) for j in jobs]):
                rs[name] = r
                if not a.totals:
                    show(name, r, a.n)
    if len(rs) > 1 or a.totals:
        summary(rs)
    if a.json:
        with open(a.json, "w") as f:
            json.dump(dict(renderer=RENDERER, tolerance=TOL, documents=rs), f, default=str)
    sys.exit(not all(r["exact"] for r in rs.values()))


if __name__ == "__main__":
    main()

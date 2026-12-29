"""Standalone model of how Word 16 sets plain text and writes it to PDF.

Units: layout in 600 dpi printer dots ("dots", 1 dot = 2.4 twips = 0.12 pt), PDF space in 1/3000 inch.
No Word, PDF or lab code in here. crates/quire-place is the same model in Rust, and quire-corpus/sweep/phase2-place compares both with Word.
"""
import math, re
import numpy as np
f32 = np.float32

DOT = 0.12               # pt
CAP = 1023               # a correction window never ends past this many dots
SCALE = 1 + 1 / 12800    # layout position -> dots, inside a window

def rnd(v): return math.floor(v + .5)
def add(vs):
    t = 0.0                                              # plain additions; Python's sum() corrects rounding errors
    for v in vs: t += v
    return t
def em_dots(size): return rnd(size / DOT + 1e-9)

# ---- fonts -------------------------------------------------------------------------------------------------------
class Face:
    """units: char -> design advance (2048 em); native(char, em) -> the printer's own advance in dots;
    asc, desc, gap: line metrics in design units."""
    def __init__(s, units, native, asc, desc, gap): s.units, s.native, s.asc, s.desc, s.gap = units, native, asc, desc, gap

def line_metrics(hhea, os2, use_typo):
    """hhea/os2: (ascent, descent > 0, gap) and (typoAsc, typoDesc > 0, typoGap, winAsc, winDesc)."""
    if use_typo: return os2[:3]
    a, d = os2[3], os2[4]
    return a, d, max(0, hhea[2] - (a + d - hhea[0] - hhea[1]))

class Run:
    """advances: for kerned or ligated text, each character's shaped design advance (0 inside a ligature).
    old_kern: the kerning comes from an old `kern` table, all of it on the first letter of a pair."""
    def __init__(s, text, face, size, advances=None, old_kern=False): s.text, s.face, s.size, s.advances, s.old_kern = text, face, size, advances, old_kern
    def units(s, i): return s.advances[i] if s.advances else s.face.units(s.text[i])
    def natives(s, i, em):
        if s.old_kern: return s.face.native(s.text[i], em) + rnd((s.advances[i] - s.face.units(s.text[i])) * s.size / 2048 / DOT)     # scaled at the exact size, unlike shaped advances
        return rnd(s.advances[i] * em / 2048) if s.advances else s.face.native(s.text[i], em)

# ---- lines -------------------------------------------------------------------------------------------------------
def ideal(face, size, ch): return face.units(ch) * size / 2048 / DOT

def breaks(text):
    """Indices after which a line may end."""
    r = []
    for i, c in enumerate(text):
        if c == " " and text[i + 1:i + 2] != " ": r.append(i + 1)
        elif c == "-" and 0 < i and text[i - 1] not in " -" and text[i + 1:i + 2] not in ("", " ", "-"): r.append(i + 1)
    return r + [len(text)]

def wrap(runs, width_twips, squeeze=False):
    """[(start, end)] of the lines; the end includes trailing spaces.
    squeeze: justified text in compatibility mode 15, whose spaces may shrink to keep one more word."""
    text = "".join(r.text for r in runs)
    w = [r.units(i) * r.size * 20 / 2048 for r in runs for i in range(len(r.text))]      # twips
    out = []; a = 0; bs = breaks(text)
    fit = lambda a, b: sum(w[a:a + len(text[a:b].rstrip(" "))]) <= width_twips + 2 / 1024
    while a < len(text):
        c = [b for b in bs if b > a]; k = 0
        while k + 1 < len(c) and fit(a, c[k + 1]): k += 1
        b = c[k]
        if squeeze and k + 1 < len(c) and fit(a, b):
            on = text[a:c[k + 1]].rstrip(" "); off = text[a:b].rstrip(" "); n = on.count(" "); m = off.count(" ")
            sp = sum(w[a + i] for i, ch in enumerate(on) if ch == " "); over = sum(w[a:a + len(on)]) - width_twips
            free = width_twips - sum(w[a:a + len(off)])
            if n and over <= sp / 4 and (not m or over / n <= free / m / 2): b = c[k + 1]     # a quarter at most, and half the stretch
        if not fit(a, b) and b == c[k]:                                                         # a word wider than the line
            b = a + 1
            while fit(a, b + 1): b += 1
        out.append((a, b)); a = b
    return out

# ---- advances ----------------------------------------------------------------------------------------------------
def advances(ideals, natives):
    """Whole-dot advances of one line's glyphs from their layout widths and native widths, both in dots."""
    out = []; k = 0; n = len(ideals)
    while k < n:
        x = 0.0; j = k
        while j < n and (j == k or rnd((x + ideals[j]) * SCALE) <= CAP): x += ideals[j]; j += 1
        d = list(natives[k:j]); x = 0.0; p = 0
        for m in range(len(d)):
            x += ideals[k + m]; p += d[m]
            e = p - rnd(x * SCALE)
            if m and abs(e) >= 2:
                c = 1 if e > 0 else -1; d[m - 1] -= c; p -= c; e -= c
            if m == len(d) - 1: d[m] -= e
        out += d; k = j
    return out

U = 2457.6                                                    # layout unit: 1/1024 twip, per dot
V = 786432 / 600                                              # positions go through 1/8192 of 1/96 inch on their way to dots
def unit(v): return rnd(v * U) / U
def dots(v): return rnd(rnd(v * V) / V)

class Box:
    """One line's vertical parts in dots: space before, ascent (with the font's line gap and `lead`), descent, extra below.
    lead: the part of the ascent that "at least" spacing added."""
    def __init__(s, before, asc, desc, extra=0, lead=0):
        s.before, s.asc, s.desc, s.extra, s.lead = before, asc, desc, extra, lead; s.height = before + asc + desc + extra

def line_box(asc, desc, gap, rule="auto", line=240, before=0):
    """asc, desc, gap: exact, in dots, the largest on the line; line: w:line; before: space above in dots."""
    a = asc + gap
    if rule == "exact": H = rnd(line / 2.4 * V); d = H // 5; return Box(before, (H - d) / V, d / V)         # a fifth below the baseline, rounded down
    if rule == "atLeast": b = max(a, line / 2.4 - desc); return Box(before, b, desc, 0, b - a)     # extra goes above
    k = line / 240
    if k <= 1: return Box(before, unit(asc * k) + unit(gap * k), unit(desc * k))       # everything shrinks
    return Box(before, a, desc, unit(asc * k) + unit(gap * k) + unit(desc * k) - a - desc)   # extra goes below

def baseline(top, box, after=0):
    """Whole-dot baseline of a line whose exact top is `top`; `after`: exact paragraph space below it."""
    t = dots(top); d = dots(box.desc); a = dots(box.before) + dots(box.asc); below = box.extra + after
    H = box.height + after
    if below: return t + max(dots(box.before) + dots(box.lead) + dots(box.asc - box.lead), dots(H) - d - dots(below))
    if a + d > dots(H) and not box.before and box.desc % 1 < box.asc % 1 + 2 / V: d -= 1       # one dot too many; a tie cuts the descent
    return min(t + dots(H), dots(top + H)) - d

def fit_end(dx, k, end, justified):
    """The last visible glyph (k - 1) of a justified line ends on the margin; that of other lines may not pass it.
    Trailing spaces took part in the correction and hang."""
    g = sum(dx[:k]) - end
    if k and (justified and g or g > 0):
        if k > 1 and abs(g) >= 2: c = 1 if g > 0 else -1; dx[k - 2] -= c; g -= c
        dx[k - 1] -= g
    return dx

def place(ideals, natives, text, width, align="left", last=False, mode=15, end=None):
    """(shift in dots, advances) of one line. width: exact text width in dots; end: its whole-dot
    width, which is dots(text area) - dots(indent)."""
    end = dots(width) if end is None else end
    k = len(text.rstrip(" ")); u = list(ideals); v = list(natives)
    if align == "both" and not last:
        s = [i for i in range(k) if text[i] == " "]
        if s:
            free = width - add(u[:k]); total = add(u[i] for i in s)
            # From mode 15 on spaces grow in proportion to their widths, up to half; what's left is shared equally.
            part = min(free / total, .5) if mode >= 15 else 0
            for i in s: e = u[i] * part + (free - part * total) / len(s); u[i] += e; v[i] += rnd(e * SCALE)
            return 0, fit_end(advances(u, v), k, end, True)
    dx = fit_end(advances(u, v), k, end, False); free = end - sum(dx[:k])
    return {"right": free, "center": free // 2}.get(align, 0), dx

# ---- PDF ---------------------------------------------------------------------------------------------------------
class Page:
    """Whole dots -> the numbers in the PDF."""
    def __init__(s, wtw=12240, htw=15840):
        s.w, s.h = rnd(wtw / 2.4), rnd(htw / 2.4)
        H = lambda n: rnd(n * 2540 / 600)                    # the page in 0.01 mm
        s.sx = f32(5 * H(s.w) / (H(s.w) - 4)); s.sy = f32(5 * H(s.h) / (H(s.h) - 4))
        if s.h == 6600: s.sy = 5 * 27900 / 27896             # measured on Letter; the general rule is not known
    @staticmethod
    def units(d, scale):
        return math.floor(math.floor(float((f32(d) if isinstance(scale, f32) else d) * scale * 16) + .5) / 16 + .5)      # 1/3000 inch
    @staticmethod
    def num(u): return "%.5g" % (u * 72 / 3000)
    def x(s, d): return s.num(s.units(d, s.sx))
    def y(s, d): return s.num(s.h * 5 - s.units(d, s.sy))

def pt(d): return f32(d * 5) / f32(3000) * f32(72)

def text_op(widths, dx, em):
    """(Tc, adjustments). widths: the PDF font's integer /Widths of one operation's glyphs; dx: their whole-dot advances.
    adjustments[k] follows glyph k, 0 = none; the last glyph never has one."""
    size = pt(em); n = len(dx) - 1
    dev = [pt(d) - f32(w) / f32(1000) * size for w, d in zip(widths, dx)][:max(n, 0)]
    tc = f32(0)
    if n > 0 and all(abs(v - dev[0]) < .01 for v in dev[:7]) and abs(dev[0]) > 1e-5: tc = dev[0]
    p = q = f32(0); r = []
    for w, d in zip(widths[:n], dx):
        p += f32(w) / f32(1000) + tc / size; q += pt(d) / size; t = p - q
        if abs(t) >= f32(.003): r.append(math.trunc(float(t) * 1000 + .5)); p = q = f32(0)
        else: r.append(0)
    return ("%.3g" % tc if tc else "0"), r + [0] * (len(dx) > 0)

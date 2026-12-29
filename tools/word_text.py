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
    old_kern: the kerning comes from an old `kern` table, all of it on the first letter of a pair.
    spacing: letter spacing (w:spacing) in twips, added to every character."""
    def __init__(s, text, face, size, advances=None, old_kern=False, spacing=0):
        s.text, s.face, s.size, s.advances, s.old_kern = text, face, size, advances, old_kern; s.spacing = snap(spacing / 2.4)
        s.step = int(math.copysign(rnd(abs(spacing) / 2.4 + 1e-9), spacing))      # halves away from zero
    def units(s, i): return s.advances[i] if s.advances else s.face.units(s.text[i])
    def exact(s, i): return s.units(i) * s.size / 2048 / DOT + s.spacing
    def natives(s, i, em): return s.unspaced(i, em) + s.step
    def unspaced(s, i, em):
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
    w = [r.units(i) * r.size * 20 / 2048 + r.spacing * 2.4 for r in runs for i in range(len(r.text))]      # twips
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

V = 4096 * DOT                                                # 1/4096 pt, per dot: every height and position is a whole number of these
def units(v): return rnd(v * V + 1e-7)
def snap(v): return units(v) / V
def dots(v): return rnd(units(v) / V)

class Box:
    """One line's vertical parts in dots: space before, ascent (with the font's line gap and `lead`), descent, extra below.
    lead: the part of the ascent that "at least" spacing added. The next line's top is this one's plus `height` and snap(space after).
    fit: what has to fit on the page."""
    def __init__(s, before, asc, desc, extra=0, lead=0):
        s.before, s.asc, s.desc, s.extra, s.lead = snap(before), asc, desc, extra, lead
        s.fit = s.before + snap(asc + desc); s.height = s.before + snap(asc + desc + extra)

def line_box(asc, desc, gap, rule="auto", line=240, before=0, tall=None):
    """asc, desc, gap: exact, in dots, the largest on the line; line: w:line; before: space above in dots;
    tall: asc + gap + desc of the tallest single run, less than their sum when the largest come from different runs."""
    a = asc + gap
    if rule == "exact": H = units(line / 2.4); d = H // 5; return Box(before, (H - d) / V, d / V)   # a fifth below the baseline, rounded down
    if rule == "atLeast": b = max(a, line / 2.4 - desc); return Box(before, b, desc, 0, b - a)     # extra goes above
    k = line / 240
    more = (tall or a + desc) * (k - 1)                                 # the multiple counts the tallest run alone
    if k <= 1: return Box(before, a + desc + more - desc * k, desc * k)  # everything shrinks
    return Box(before, a, desc, more)                                   # extra goes below

def baseline(top, box, after=0):
    """Whole-dot baseline of a line whose exact top is `top`; `after`: exact paragraph space below it."""
    t = dots(top); d = dots(box.desc); a = dots(box.before) + dots(box.asc); below = box.extra + after
    H = box.height + snap(after)
    if dots(below):                                                   # the parts' whole dots may miss the height's; one dot of it moves the line
        a = dots(box.before + box.lead) + dots(box.asc - box.lead); off = dots(H) - dots(below) - d - a
        return t + a + (off > 0) - (off < -1)
    if a + d > dots(H) and not dots(box.before) and not dots(box.lead) and box.desc % 1 < box.asc % 1 + 1 / V: d -= 1       # one dot too many; a tie cuts the descent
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
    if align == "both" and (not last or mode >= 15 and add(u[:k]) > width):      # a last line can be squeezed too
        s = [i for i in range(k) if text[i] == " "]
        if s:
            free = width - add(u[:k]); total = add(u[i] for i in s)
            # From mode 15 on spaces grow in proportion to their widths, up to half; what's left is shared equally.
            part = min(free / total, .5) if mode >= 15 else 0
            for i in s: e = u[i] * part + (free - part * total) / len(s); u[i] += e; v[i] += rnd(e * SCALE)
            return 0, fit_end(advances(u, v), k, end, True)
    dx = fit_end(advances(u, v), k, end, False); free = end - sum(dx[:k])
    return {"right": free, "center": free // 2}.get(align, 0), dx

# ---- pages -------------------------------------------------------------------------------------------------------
class Par:
    """A paragraph for `paginate`: its lines' boxes without space before, and spacing in dots."""
    def __init__(s, boxes, before=0, after=0, widow=True, keep_lines=False, keep_next=False, page_break=False):
        s.boxes, s.before, s.after, s.widow, s.keep_lines, s.keep_next, s.page_break = boxes, before, after, widow, keep_lines, keep_next, page_break

def paginate(pars, area, mode=15):
    """[(page, exact baseline top, box, after)] per line, tops relative to the text area's; area: its exact height in dots."""
    L = []; prev = 0                                                  # (paragraph, line, net space before, space after)
    for p in pars:
        n = len(p.boxes)
        for l in range(n): L.append((p, l, snap(max(p.before - prev, 0)) if l == 0 else 0, snap(p.after) if l == n - 1 else 0))
        prev = p.after
    def legal(j, level, full):                                        # may a page end before line j, if line `full` didn't fit?
        p, l, *_ = L[j]; n = len(p.boxes)
        if l == 0: return level > 0 or not L[j - 1][0].keep_next or p.page_break
        if mode < 15 and not level and p.keep_next and L[full][0] is not p: return False     # moves whole to stay with the next
        return level > 2 or (level > 1 or not p.keep_lines) and (not p.widow or min(l, j - start) >= 2 and n - l >= 2)   # two lines on each page
    out = []; start = 0; page = 0; area = snap(area) + 1e-9
    while start < len(L):
        top = 0.0; j = start; res = []
        while j < len(L):
            p, l, b, a = L[j]; box = p.boxes[l]
            if j > start and l == 0 and p.page_break: break
            if j == start and page and not (mode < 15 and l == 0 and p.page_break): top -= b      # dropped, but it still rounds
            x = Box(b, box.asc, box.desc, box.extra, box.lead)
            if j > start and top + x.fit > area: break
            res.append((page, top, x, a)); top += x.height + a; j += 1
        if j < len(L) and not (L[j][1] == 0 and L[j][0].page_break):
            for level in range(4):
                c = [q for q in range(start + 1, j + 1) if legal(q, level, j)]
                if c: j = c[-1]; break
        out += res[:j - start]; start = j; page += 1
    return out

# ---- edges ---------------------------------------------------------------------------------------------------------
def tw(v): return snap(v / 2.4)

def column(margin, cols, k):
    """(left edge, width) of column k in whole dots. cols: [(width, space after)] in twips; equal columns are
    floor((text width - spaces) / n) wide."""
    return dots(tw(margin) + add(tw(w + s) for w, s in cols[:k])), dots(cols[k][0] / 2.4)

# ---- lines behind text ---------------------------------------------------------------------------------------------
def underline(parts, double=False):
    """[(top below the baseline, height)] in dots. parts: (post.underlinePosition as a positive number and
    underlineThickness in 1/2048 em, em, Windows' descent at em, printed width with trailing spaces) of every run it goes under.
    Each run's own line, height and gap, averaged by width."""
    P = []
    for up, th, em, d, w in parts:
        h = max(1, rnd(th * em / 2048)); p = rnd(up * em / 2048)
        if not double: P.append((min(p, d - h), h, w)); continue
        t = (h + 1) // 2; a = (p + 1) // 2; b = max(p + h // 2, a + t + 8); over = max(0, b + t - d); a -= over; b -= over     # 8 dots apart, above the descent
        if a < 0: a = 0; t = min(t, (d - 8) // 2); b = d - t
        P.append((a, t, b - a - t, w))
    W = sum(q[-1] for q in P); m = [rnd(sum(q[i] * q[-1] for q in P) / W) if W else P[0][i] for i in range(len(P[0]) - 1)]
    return [(m[0], m[1])] + ([(m[0] + m[1] + m[2], m[1])] if double else [])

def strike(position, size, em, double=False):
    """The same for strikethrough, from OS/2 yStrikeoutPosition and yStrikeoutSize. One per run."""
    h = max(1, rnd(size * em / 2048)); p = -rnd(position * em / 2048)
    return [(p - h, h), (p + h, h)] if double else [(p, h)]

def highlight(top, box, y, after=0):
    """(top, bottom) in dots of the highlight in a line whose baseline is y: its text's height, without the space before,
    below and that "at least" adds, in the same whole-dot parts as `baseline`."""
    t = dots(top); p = dots(box.before + box.lead); a = dots(box.asc - box.lead); d = dots(box.desc); below = dots(box.extra + after)
    H = box.height + snap(after); end = dots(top + H)
    up = min(t + p - (not below and t + dots(H) > end), y - a) if p else t
    return up, max(y + d, end - below + (dots(H) < p + a + d + below)) if below else end

# ---- PDF ---------------------------------------------------------------------------------------------------------
class Page:
    """Whole dots -> the numbers in the PDF."""
    def __init__(s, wtw=12240, htw=15840):
        s.w, s.h = rnd(wtw / 2.4), rnd(htw / 2.4)
        H = lambda n: rnd(n * 2540 / 600)                    # the page in 0.01 mm
        s.sx = f32(5 * H(s.w) / (H(s.w) - 4)); s.sy = f32(5 * H(s.h) / (H(s.h) - 4))
        if s.h == 6600: s.sy = 5 * 27900 / 27896             # measured: Letter and A4; the general rule is not known
        if s.h == 7016: s.sy = 5 + 4.7288 / 7016
        if s.w == 4961: s.sx = 5 + 4.728 / 4961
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

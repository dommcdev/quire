#!/usr/bin/env python3
"""Generates crates/quire-layout/src/word_fonts.txt, ligatures.txt, arabic_forms.txt and the pair kerning in font_kerns.txt from Word's
own font files: letter widths, line heights and kerning only, so text is laid out alike whether those
files are installed or not.

    uv run --with fonttools --with uharfbuzz tools/gen-word-fonts.py FOLDER...

The folders hold the files Word uses (Windows' and Office's, and those it downloads). Other fonts'
kerning in font_kerns.txt is kept."""

import sys, unicodedata
from collections import defaultdict
from pathlib import Path

import uharfbuzz as hb
from fontTools.ttLib import TTCollection, TTFont

SRC = Path(__file__).resolve().parent.parent / "crates/quire-layout/src"
FACES = ["Regular", "Bold", "Italic", "Bold Italic"]
# Letters whose width doesn't depend on those around them. Ideographs and Hangul are an em wide.
RANGES = [(0x20, 0x58F), (0x5BE, 0x5BE), (0x5C0, 0x5C0), (0x5C3, 0x5C3), (0x5D0, 0x5F4), (0x10A0, 0x10FF), (0x1D00, 0x1DBF), (0x1E00, 0x20CF),
          (0x2100, 0x2BFF), (0x2C60, 0x2C7F), (0x2E00, 0x2E7F), (0x3000, 0x33FF), (0xA720, 0xA7FF), (0xF000, 0xF0FF), (0xFB00, 0xFB06), (0xFB13, 0xFB17), (0xFB1D, 0xFB4F), (0xFE10, 0xFE6F), (0xFF00, 0xFFEF)]
# What Word kerns: letters, signs and spaces of Latin, Greek and Cyrillic.
KERNED = [*range(0x20, 0x7F), *range(0xA0, 0xAD), *range(0xAE, 0x180), *range(0x218, 0x21C), *range(0x37E, 0x3CF), *range(0x400, 0x460), 0x490, 0x491, *range(0x2010, 0x2023), 0x2026, 0x2039, 0x203A, 0x20AC, 0x2122]
# As measured in Word where its own rule isn't what it does: (ascent, descent, external leading).
MEASURED = {("agency fb", 0): (2015, 410, 0), ("agency fb", 1): (2042, 410, 0)}
# Word leaves this unkerned in ordinary documents although its file has pairs.
UNKERNED = {"yu mincho"}
# Nor these italics, whose pairs are only in an old `kern` table (measured for Segoe UI itself).
UNKERNED_ITALICS = {"segoe ui", "segoe ui light", "segoe ui semilight", "segoe ui semibold"}
# (Joins the letter beside it, and is nothing itself.)
JOIN = "\u200d"
DIGITS = [chr(c) for c in range(ord("#"), ord("~") + 1) if chr(c) not in "\\|"]


def two(v):
    return DIGITS[v // 90] + DIGITS[v % 90]


def heights(f, whole):
    """Word's ascent, with the external leading if `whole`, its descent, and that leading, in 2048ths."""
    os2, hh, em = f["OS/2"], f["hhea"], f["head"].unitsPerEm
    if os2.fsSelection >> 7 & 1:
        up, down, gap = os2.sTypoAscender, -os2.sTypoDescender, max(os2.sTypoLineGap, 0)
    else:
        up, down, gap = os2.usWinAscent, os2.usWinDescent, 0
        if getattr(os2, "ulCodePageRange1", 0) >> 17 & 0x1F:
            extra = int((up + down) * 0.15 + 0.5)
            up, down = up + extra, down + extra
        elif whole:
            gap = max(hh.ascent - hh.descent + max(hh.lineGap, 0) - up - down, 0)
    return round((up + gap) * 2048 / em), round(down * 2048 / em), round(gap * 2048 / em)


def rules(f):
    """Where its underline is and how thick, and the line that strikes text out."""
    post, os2 = f["post"], f["OS/2"]
    of = post.underlinePosition, post.underlineThickness, os2.yStrikeoutPosition, os2.yStrikeoutSize
    return " ".join(str(round(v * 2048 / f["head"].unitsPerEm)) for v in of)


def widths(f):
    cmap = f.getBestCmap() or f["cmap"].getcmap(3, 0).cmap
    em, hmtx = f["head"].unitsPerEm, f["hmtx"].metrics
    mark = lambda c: unicodedata.category(chr(c)) in ("Mn", "Me", "Cf") and c != 0xAD  # (Word gives no room to a zero-width space either.)
    # (A symbol font's codes without a sign show its box.)
    if 0xF020 in cmap:
        cmap = {**dict.fromkeys(range(0xF020, 0xF100), ".notdef"), **cmap}
    return {c: int(hmtx[cmap[c]][0] * 2048 / em + 0.5) for lo, hi in RANGES for c in range(lo, hi + 1) if c in cmap and not mark(c)}


def spans(chars):
    out = []
    for c in sorted(chars):
        if out and out[-1][1] == c - 1:
            out[-1][1] = c
        else:
            out.append([c, c])
    return " ".join(f"{a:X}" if a == b else f"{a:X}-{b:X}" for a, b in out)


def pairs(path, index, em, chars, joined):
    """The kerning of every two letters or ligatures, in 2048ths. Ligature `i` of `joined` goes by the
    character U+10F000 + i."""
    font = hb.Font(hb.Face(hb.Blob.from_file_path(str(path)), index))
    off = {"liga": False, "clig": False, "calt": False, "ccmp": False}

    def advances(text, kern):
        buf = hb.Buffer()
        buf.add_str(text)
        buf.direction, buf.script, buf.language = "ltr", "Latn", "en"
        hb.shape(font, buf, {"kern": kern, **off})
        return [p.x_advance for p in buf.glyph_positions]

    # (Some fonts have two glyphs for ŉ.)
    chars = [c for c in chars if len(advances(c, False)) == 1]
    got = {}
    for a in chars:
        text = "".join(f"{a}{b}\uffff" for b in chars)
        plain, kerned = advances(text, False), advances(text, True)
        assert len(plain) == len(kerned) == len(text), (path, a)
        for i, b in enumerate(chars):
            # (An old kern table's pairs move both letters by half.)
            if d := sum(kerned[3 * i : 3 * i + 2]) - sum(plain[3 * i : 3 * i + 2]):
                got[a, b] = round(d * 2048 / em)
    signs = {c: c for c in chars} | {chr(0x10F000 + i): letters for i, letters in enumerate(joined)}
    off["liga"] = True

    def width(text, kern):
        w = advances(text, kern)
        return sum(w), len(w)

    alone = {c: width(signs[c], True)[0] - width(signs[c], False)[0] for c in signs if c not in chars}
    for a, b in [(a, b) for j in alone for a, b in [*((j, c) for c in signs), *((c, j) for c in chars)]]:
        (kerned, n), (plain, _) = width(signs[a] + signs[b], True), width(signs[a] + signs[b], False)
        # (Letters may also join across the two.)
        if n == 2 and (d := kerned - plain - alone.get(a, 0) - alone.get(b, 0)):
            got[a, b] = round(d * 2048 / em)
    return got


def ligatures(f):
    """Its standard Latin ligatures, and how much wider each is than its letters."""
    if "GSUB" not in f or f["GSUB"].table.FeatureList is None:
        return []
    table, em, hmtx = f["GSUB"].table, f["head"].unitsPerEm, f["hmtx"].metrics
    letters = {g: chr(c) for c, g in sorted(f.getBestCmap().items(), reverse=True) if c < 0x180 and chr(c).isalpha()}
    lookups = {i for r in table.FeatureList.FeatureRecord if r.FeatureTag == "liga" for i in r.Feature.LookupListIndex}
    out = {}
    for sub in (getattr(s, "ExtSubTable", s) for i in sorted(lookups) for s in table.LookupList.Lookup[i].SubTable):
        for a, sets in getattr(sub, "ligatures", {}).items():
            for l in sets:
                parts = [a, *l.Component]
                if len(parts) > 1 and all(g in letters for g in parts):
                    out["".join(letters[g] for g in parts)] = round((hmtx[l.LigGlyph][0] - sum(hmtx[g][0] for g in parts)) * 2048 / em)
    return sorted(out.items())


def arabic(path, index, em, chars):
    """The widths of its Arabic letters alone, final, initial and medial (one number if they're alike),
    of lam and each alef alone and joined, and of لله and الله."""
    font = hb.Font(hb.Face(hb.Blob.from_file_path(str(path)), index))

    def width(text, at, all=False):
        buf = hb.Buffer()
        buf.add_str(text)
        buf.direction, buf.script, buf.language = "rtl", "Arab", "ar"
        hb.shape(font, buf, {"kern": False})
        got = zip(buf.glyph_infos, buf.glyph_positions)
        return round(sum(p.x_advance for i, p in got if all or i.cluster == at) * 2048 / em)

    out = []
    for c in chars:
        w = [width(c, 0), width(JOIN + c, 1), width(c + JOIN, 0), width(JOIN + c + JOIN, 1)]
        out.append(f"{ord(c):X} " + (str(w[0]) if len(set(w)) == 1 else " ".join(map(str, w))))
    lam = [f"{width('ل' + a, 0, True)} {width(JOIN + 'ل' + a, 0, True)}" for a in "اأإآ"]
    return [f"L {' '.join(lam)}", f"A {width('لله', 0, True)} {width('الله', 0, True)}", *out]


def grouped(got):
    """The lines of `font_kerns.txt` for these pairs."""
    firsts, seconds = sorted({a for a, _ in got}), sorted({b for _, b in got})
    rows = defaultdict(list)
    for a in firsts:
        rows[tuple(got.get((a, b), 0) for b in seconds)].append(a)
    cols = defaultdict(list)
    for j, b in enumerate(seconds):
        cols[tuple(r[j] for r in rows)].append(b)
    cells = "".join(two(4050 + v) for r in zip(*cols) for v in r)
    return ["\t".join("".join(g) for g in rows.values()), "\t".join("".join(g) for g in cols.values()), cells]


LEGACY_KERN_FONTS = {"aptos", "arial", "calibri", "times new roman", "verdana"}


def legacy_pairs(font, chars):
    """Pairs in the TrueType kern table, used when Word disables OpenType features."""
    table = font.get("kern")
    if table is None:
        return {}
    cmap = font.getBestCmap()
    em = font["head"].unitsPerEm
    by_glyph = defaultdict(list)
    for c in chars:
        by_glyph[cmap[ord(c)]].append(c)
    return {
        (a, b): round(value * 2048 / em)
        for subtable in table.kernTables
        if subtable.format == 0 and subtable.coverage == 1
        for (left, right), value in subtable.kernTable.items()
        if value
        for a in by_glyph.get(left, ())
        for b in by_glyph.get(right, ())
    }


def main(folders):
    fonts = {}
    for path in sorted(p for d in folders for p in Path(d).iterdir() if p.suffix.lower() in (".ttf", ".ttc")):
        count = len(TTCollection(path, lazy=True).fonts) if path.suffix.lower() == ".ttc" else 1
        for i in range(count):
            f = TTFont(path, fontNumber=i, lazy=True)
            name = lambda k: str(f["name"].getName(k, 3, 1, 0x409) or f["name"].getName(k, 3, 0, 0x409))
            face = FACES.index(name(2))
            fonts.setdefault(name(1).lower(), {})[face] = (f, path, i)
    out, kerns, legacy, joined, forms = [], {}, {}, [], []
    for name, faces in sorted(fonts.items()):
        # What Word emboldens or slants itself: the bold face of a bold italic if there is one.
        order = {0: [0], 1: [1, 0], 2: [2, 0], 3: [3, 1, 2, 0]}
        for k, like in order.items():
            of = next(i for i in like if i in faces)
            f, path, i = faces[of]
            up, down, gap = MEASURED.get((name, k)) or heights(f, whole=of == k)
            head = f"{name}|{k}|{up}|{down}|{gap}|{round(f['OS/2'].xAvgCharWidth * 2048 / f['head'].unitsPerEm)}|{rules(f)}"
            if of != k:
                out.append(f"{head}|{of}|")
                continue
            w = widths(f)
            assert max(w.values()) < 8099, name
            out.append(f"{head}|{spans(w)}|" + "".join(two(w[c]) for c in sorted(w)))
            if found := ligatures(f):
                joined.append(f"{name}|{k}|" + " ".join(f"{a}{d:+}" for a, d in found))
            em = f["head"].unitsPerEm
            letters = [chr(c) for c in range(0x600, 0x700) if c in f.getBestCmap() and unicodedata.category(chr(c)) in ("Lo", "Lm", "Nd", "Po", "So")] if f.getBestCmap() else []
            if "ب" in letters:
                forms.append(f"{name}|{k}|" + "|".join(arabic(path, i, em, letters)))
            got = {} if name in UNKERNED or k >= 2 and name in UNKERNED_ITALICS else pairs(path, i, em, [chr(c) for c in KERNED if c in w], [a for a, _ in found])
            print(f"{name} {FACES[k]}: {len(w)} letters, {len(got)} pairs", file=sys.stderr)
            if got:
                kerns[f"{name}|{k}"] = grouped(got)
            if name in LEGACY_KERN_FONTS:
                pairs_in_table = legacy_pairs(f, [chr(c) for c in KERNED if c in w])
                if pairs_in_table:
                    legacy[f"{name}|{k}"] = grouped(pairs_in_table)
    (SRC / "word_fonts.txt").write_text("\n".join(out) + "\n")
    (SRC / "ligatures.txt").write_text("\n".join(joined) + "\n")
    (SRC / "arabic_forms.txt").write_text("\n".join(forms) + "\n")
    for name, font_pairs in [("font_kerns.txt", kerns), ("font_kerns_legacy.txt", legacy)]:
        to = SRC / name
        lines = to.read_text().splitlines() if to.exists() else []
        for i in range(0, len(lines), 4):
            if lines[i].split("|")[0] not in fonts:
                font_pairs[lines[i]] = lines[i + 1 : i + 4]
        to.write_text("".join("\n".join([k, *v]) + "\n" for k, v in sorted(font_pairs.items())))


main(sys.argv[1:])

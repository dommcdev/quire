#!/usr/bin/env python3
"""Predict marker places for indents (area 18, question 1). See question-1.md."""
import json, math, os, re, subprocess, sys, zipfile
import xml.etree.ElementTree as ET
W = '{http://schemas.openxmlformats.org/wordprocessingml/2006/main}'
def q(t): return W + t
def wrap16(v):
    v = int(v) & 0xFFFF
    return v - 0x10000 if v >= 0x8000 else v
# measured baseline offset / line height ratios (single spacing), by font
METRICS = {  # font: (baseline/size, lineheight/size)
 'calibri': (0.9517, 1.2207), 'arial': (0.9417, 1.1499),
 'times new roman': (0.9317, 1.1499), 'cambria': (0.9517, 1.1724),
 'verdana': (1.0117, 1.2153)}
ADVANCES = {"calibri": [2048, 463, 667, 821, 1020, 1038, 1464, 1397, 452, 621, 621, 1020, 1020, 511, 627, 517, 791, 1038, 1038, 1038, 1038, 1038, 1038, 1038, 1038, 1038, 1038, 548, 548, 1020, 1020, 1020, 949, 1831, 1185, 1114, 1092, 1260, 1000, 941, 1292, 1276, 516, 653, 1064, 861, 1751, 1322, 1356, 1058, 1378, 1112, 941, 998, 1314, 1162, 1822, 1063, 998, 959, 628, 791, 628, 1020, 1020, 596, 981, 1076, 866, 1076, 1019, 625, 964, 1076, 470, 490, 931, 470, 1636, 1076, 1080, 1076, 1076, 714, 801, 686, 1076, 925, 1464, 887, 927, 809, 644, 943, 644, 1020], "arial": [2048, 569, 569, 727, 1139, 1139, 1821, 1366, 391, 682, 682, 797, 1196, 569, 682, 569, 569, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 569, 569, 1196, 1196, 1196, 1139, 2079, 1366, 1366, 1479, 1479, 1366, 1251, 1593, 1479, 569, 1024, 1366, 1139, 1706, 1479, 1593, 1366, 1593, 1479, 1366, 1251, 1479, 1366, 1933, 1366, 1366, 1251, 569, 569, 569, 961, 1139, 682, 1139, 1139, 1024, 1139, 1139, 569, 1139, 1139, 455, 455, 1024, 455, 1706, 1139, 1139, 1139, 1139, 682, 1024, 569, 1139, 1024, 1479, 1024, 1024, 1024, 684, 532, 684, 1196], "times new roman": [2048, 512, 682, 836, 1024, 1024, 1706, 1593, 369, 682, 682, 1024, 1155, 512, 682, 512, 569, 1024, 1024, 1024, 1024, 1024, 1024, 1024, 1024, 1024, 1024, 569, 569, 1155, 1155, 1155, 909, 1886, 1479, 1366, 1366, 1479, 1251, 1139, 1479, 1479, 682, 797, 1479, 1251, 1821, 1479, 1479, 1139, 1479, 1366, 1139, 1251, 1479, 1479, 1933, 1479, 1479, 1251, 682, 569, 682, 961, 1024, 682, 909, 1024, 909, 1024, 909, 682, 1024, 1024, 569, 569, 1024, 569, 1593, 1024, 1024, 1024, 1024, 682, 797, 569, 1024, 1024, 1479, 1024, 1024, 909, 983, 410, 983, 1108], "cambria": [2048, 451, 585, 805, 1268, 1036, 1822, 1408, 485, 782, 782, 875, 1134, 420, 680, 420, 1004, 1134, 1134, 1134, 1134, 1134, 1134, 1134, 1134, 1134, 1134, 540, 540, 1134, 1134, 1134, 865, 1813, 1276, 1252, 1152, 1355, 1178, 1099, 1251, 1406, 664, 628, 1289, 1099, 1670, 1394, 1338, 1163, 1338, 1272, 1016, 1214, 1327, 1236, 1887, 1170, 1168, 1101, 717, 1004, 717, 1134, 759, 583, 1000, 1121, 903, 1136, 999, 620, 1012, 1130, 569, 545, 1074, 556, 1704, 1143, 1087, 1139, 1120, 847, 880, 693, 1131, 1032, 1586, 990, 1032, 931, 793, 648, 793, 1459], "verdana": [2048, 720, 806, 940, 1676, 1302, 2204, 1488, 550, 930, 930, 1302, 1676, 745, 930, 745, 930, 1302, 1302, 1302, 1302, 1302, 1302, 1302, 1302, 1302, 1302, 930, 930, 1676, 1676, 1676, 1117, 2048, 1400, 1404, 1430, 1578, 1295, 1177, 1588, 1539, 862, 931, 1419, 1140, 1726, 1532, 1612, 1235, 1612, 1424, 1400, 1262, 1499, 1400, 2025, 1403, 1260, 1403, 930, 930, 930, 1676, 1302, 1302, 1230, 1276, 1067, 1276, 1220, 720, 1276, 1296, 562, 705, 1212, 562, 1992, 1296, 1243, 1276, 1276, 874, 1067, 807, 1296, 1212, 1676, 1212, 1212, 1076, 1300, 930, 1300, 1676]}
_fontcache = {}
def font_advances(name):
    """(unitsPerEm, {char: advance}, default advance) via fontconfig+fontTools, else None."""
    key = (name or '').lower()
    if key in _fontcache: return _fontcache[key]
    res = None
    try:
        path = subprocess.check_output(['fc-match', '-f', '%{file}', name or 'Calibri'],
                                       text=True, timeout=10).strip()
        from fontTools.ttLib import TTFont
        f = TTFont(path, fontNumber=0)
        cmap = f.getBestCmap(); hmtx = f['hmtx']; upm = f['head'].unitsPerEm
        adv = {}
        for code, glyph in cmap.items():
            try: adv[chr(code)] = hmtx[glyph][0]
            except Exception: pass
        res = (upm, adv, adv.get(' ', upm // 4))
    except Exception:
        res = None
    _fontcache[key] = res
    return res
def text_width(text, font, size):
    table = ADVANCES.get((font or '').lower())
    if table and all(32 <= ord(c) < 127 for c in text):
        return sum(table[ord(c) - 31] for c in text) * size / table[0]
    fa = font_advances(font)
    if fa:
        upm, adv, default = fa
        return sum(adv.get(c, default) for c in text) * size / upm
    return len(text) * size * 0.5
def val(el, attr):
    return el.get(q(attr)) if el is not None else None
class Doc:
    def __init__(self, path):
        z = zipfile.ZipFile(path)
        self.doc = ET.fromstring(z.read('word/document.xml'))
        self.styles = {}
        self.defaults_p = None; self.defaults_r = None; self.default_para_style = None
        if 'word/styles.xml' in z.namelist():
            root = ET.fromstring(z.read('word/styles.xml'))
            dd = root.find(q('docDefaults'))
            if dd is not None:
                p = dd.find(q('pPrDefault')); r = dd.find(q('rPrDefault'))
                self.defaults_p = p.find(q('pPr')) if p is not None else None
                self.defaults_r = r.find(q('rPr')) if r is not None else None
            for s in root.findall(q('style')):
                sid = val(s, 'styleId')
                self.styles[sid] = s
                if val(s, 'type') == 'paragraph' and val(s, 'default') in ('1', 'true', 'on'):
                    self.default_para_style = sid
    def style_chain(self, sid):
        chain, seen = [], set()
        while sid and sid in self.styles and sid not in seen:
            seen.add(sid); s = self.styles[sid]; chain.append(s)
            b = s.find(q('basedOn')); sid = val(b, 'val') if b is not None else None
        return list(reversed(chain))  # base first
    def levels(self, para):
        """pPr elements low->high: defaults, style chain, direct."""
        ppr = para.find(q('pPr'))
        sid = None
        if ppr is not None:
            ps = ppr.find(q('pStyle')); sid = val(ps, 'val') if ps is not None else None
        if sid is None: sid = self.default_para_style
        out = []
        if self.defaults_p is not None: out.append(self.defaults_p)
        for s in self.style_chain(sid):
            p = s.find(q('pPr'))
            if p is not None: out.append(p)
        if ppr is not None: out.append(ppr)
        return out
    def rpr_levels(self, para, run):
        out = []
        if self.defaults_r is not None: out.append(self.defaults_r)
        ppr = para.find(q('pPr')); sid = None
        if ppr is not None:
            ps = ppr.find(q('pStyle')); sid = val(ps, 'val') if ps is not None else None
        if sid is None: sid = self.default_para_style
        for s in self.style_chain(sid):
            r = s.find(q('rPr'))
            if r is not None: out.append(r)
        if ppr is not None:
            r = ppr.find(q('rPr'))
            if r is not None: out.append(r)
        if run is not None:
            r = run.find(q('rPr'))
            if r is not None: out.append(r)
        return out
def ind_slot(levels, names):
    """Highest level that sets any of names; within it, later name in list wins.
    Returns (value, is_chars) or None. names: [(attr, is_chars, sign)]"""
    found = None
    for ppr in levels:
        ind = ppr.find(q('ind'))
        if ind is None: continue
        for attr, is_chars, sign in names:
            v = ind.get(q(attr))
            if v is not None:
                found = (sign * wrap16(int(float(v))), is_chars)
    return found
def resolve_indents(levels, char_pt):
    """Return (left, right, first) in points. char_pt = points per 100 chars units... per 1.00 char."""
    # chars (nonzero, highest level setting any chars attr for the slot) beat twips at any level;
    # chars zero at a level cancels lower chars but lets twips through (measured, see .md)
    def slot(twips_names, chars_names):
        # find chars: scan levels high->low for any chars attr
        for ppr in reversed(levels):
            ind = ppr.find(q('ind'))
            if ind is None: continue
            got = None
            for attr, sign in chars_names:
                v = ind.get(q(attr))
                if v is not None: got = sign * wrap16(int(float(v)))
            if got is not None:
                if got != 0: return got / 100.0 * char_pt, True
                break  # zero cancels lower chars
        got = ind_slot(levels, [(a, False, s) for a, s in twips_names])
        if got: return got[0] / 20.0, False
        return 0.0, False
    left, _ = slot([('left',1),('start',1)], [('leftChars',1),('startChars',1)])
    right, _ = slot([('right',1),('end',1)], [('rightChars',1),('endChars',1)])
    first, first_chars = slot([('firstLine',1),('hanging',-1)],
                              [('firstLineChars',1),('hangingChars',-1)])
    return left, right, first, first_chars
def spacing_of(levels):
    before = after = 0.0; line = None; rule = 'auto'
    for ppr in levels:
        sp = ppr.find(q('spacing'))
        if sp is None: continue
        if sp.get(q('before')) is not None: before = wrap16(int(sp.get(q('before')))) / 20.0
        if sp.get(q('after')) is not None: after = wrap16(int(sp.get(q('after')))) / 20.0
        if sp.get(q('line')) is not None: line = int(sp.get(q('line')))
        if sp.get(q('lineRule')) is not None: rule = sp.get(q('lineRule'))
    return before, after, line, rule
def jc_of(levels):
    jc = 'left'
    for ppr in levels:
        e = ppr.find(q('jc'))
        if e is not None and val(e, 'val'): jc = val(e, 'val')
    return jc
def run_font_size(doc, para, run):
    font = 'Calibri'; size = 11.0
    for rpr in doc.rpr_levels(para, run):
        rf = rpr.find(q('rFonts'))
        if rf is not None:
            f = rf.get(q('ascii')) or rf.get(q('hAnsi'))
            if f: font = f
        sz = rpr.find(q('sz'))
        if sz is not None and val(sz, 'val'):
            size = int(val(sz, 'val')) / 2.0
    return font, size
def para_char_size(doc, para):
    # size behind *Chars: paragraph's font size (first run / mark / style / defaults)
    runs = para.findall(q('r'))
    font, size = run_font_size(doc, para, runs[0] if runs else None)
    return size
def main(path):
    doc = Doc(path)
    body = doc.doc.find(q('body'))
    sect = body.find(q('sectPr'))
    pgw, pgh = 12240, 15840; mar = dict(top=1440, right=1440, bottom=1440, left=1440)
    if sect is not None:
        sz = sect.find(q('pgSz'))
        if sz is not None:
            pgw = int(sz.get(q('w'), pgw)); pgh = int(sz.get(q('h'), pgh))
        m = sect.find(q('pgMar'))
        if m is not None:
            for k in mar:
                if m.get(q(k)) is not None: mar[k] = int(m.get(q(k)))
    page_w, page_h = pgw / 20.0, pgh / 20.0
    ml, mr, mt, mb = mar['left']/20, mar['right']/20, mar['top']/20, mar['bottom']/20
    marks = {}
    page = 1; y_top = mt  # top of next line box
    prev_after = 0.0
    for para in body.findall(q('p')):
        levels = doc.levels(para)
        left, right, first, first_chars = resolve_indents(levels, para_char_size(doc, para))
        left, right, first = [round(v / 0.12) * 0.12 for v in (left, right, first)]
        if first_chars and first < 0:
            left += -first  # hangingChars: left indent grows, first line at old left
        before, after, line, rule = spacing_of(levels)
        jc = jc_of(levels)
        # collect runs: (text, font, size, break_before)
        items = []
        for run in para.findall(q('r')):
            font, size = run_font_size(doc, para, run)
            for child in run:
                if child.tag == q('t'):
                    items.append([child.text or '', font, size, False])
                elif child.tag == q('br'):
                    if val(child, 'type') == 'page': items.append(['', font, size, 'page'])
                    else: items.append(['', font, size, True])
                elif child.tag == q('tab'):
                    items.append(['\t', font, size, False])
        if not items:
            font, size = run_font_size(doc, para, None)
            items = [['', font, size, False]]
        # split into words keeping markers attached
        # Build lines greedily
        y_top += max(prev_after, before) if marks or y_top > mt else before
        # (spacing collapse approximation; measured cases use 0)
        first_line = True
        # tokenise: words and spaces with font/size
        tokens = []  # (text,font,size,kind) kind: word/space/break/page
        for text, font, size, br in items:
            if br:
                tokens.append(('', font, size, 'page' if br == 'page' else 'break')); continue
            for part in re.split(r'( )', text):
                if part == '': continue
                tokens.append((part, font, size, 'space' if part == ' ' else 'word'))
        lines = []
        cur = []
        def line_edges(first_line):
            l = ml + left + (first if first_line else 0)
            r = page_w - mr - right
            return l, r
        def width(toks):
            return round(sum(text_width(t[0], t[1], t[2]) for t in toks) / 0.12) * 0.12
        i = 0
        while i < len(tokens):
            t = tokens[i]
            if t[3] in ('break', 'page'):
                lines.append((cur, t[3])); cur = []; i += 1; continue
            l, r = line_edges(len(lines) == 0)
            avail = r - l
            trial = cur + [t]
            rest_avail = (page_w - mr - right) - (ml + left)
            if rest_avail < text_width('W', t[1], t[2]) and t[3] == 'word' and len(t[0]) > 1:
                # no room for a word on any line: Word breaks between letters
                for j, ch in enumerate(t[0]):
                    if cur: lines.append((cur, None))
                    cur = [(t[0] if j == 0 else ch, t[1], t[2], 'word')]
                i += 1; continue
            if cur and width(trial) > avail and t[3] == 'word':
                lines.append((cur, None)); cur = [t]
            else:
                cur = trial
            i += 1
        lines.append((cur, None))
        for li, (toks, brk) in enumerate(lines):
            toks = [t for t in toks]
            while toks and toks[0][3] == 'space': toks = toks[1:]
            while toks and toks[-1][3] == 'space': toks = toks[:-1]
            if toks:
                maxsize = max(t[2] for t in toks)
                font0 = toks[0][1]
            else:
                font0, maxsize = run_font_size(doc, para, None)
            base_ratio, lh_ratio = METRICS.get((font0 or '').lower(), (0.95, 1.2))
            single = lh_ratio * maxsize
            if line is None:
                lh = single
            elif rule == 'exact':
                lh = line / 20.0
            elif rule == 'atLeast':
                lh = max(single, line / 20.0)
            else:
                lh = single * line / 240.0
            if y_top + lh > page_h - mb + 0.01 and y_top > mt:
                page += 1; y_top = mt
            baseline = y_top + base_ratio * maxsize + max(0.0, (lh - single)) * 0.5 if rule != 'exact' else y_top + base_ratio * maxsize
            if rule == 'exact':
                baseline = y_top + lh - (single - base_ratio * maxsize)
            baseline = math.floor(baseline / 0.12) * 0.12 + 0.02
            l, r = line_edges(li == 0)
            w = width(toks)
            if jc == 'right': x = max(l, r - w) if w > r - l else r - w
            elif jc == 'center': x = l + (r - l - w) / 2
            else: x = l
            # markers in this line
            cx = x
            for t in toks:
                for m in re.finditer(r'K\d{3}', t[0]):
                    mx = cx + text_width(t[0][:m.start()], t[1], t[2])
                    if 0 <= mx <= page_w and 0 <= baseline <= page_h:
                        marks[m.group()] = [page, round(mx * 1.0002, 3), round(baseline, 3), t[2]]
                cx += text_width(t[0], t[1], t[2])
            y_top += lh
            if brk == 'page':
                page += 1; y_top = mt
        prev_after = after
    print(json.dumps({'pages': page, 'marks': marks}))
if __name__ == '__main__':
    main(sys.argv[1])

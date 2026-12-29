"""Where Word puts plain Latin text: line breaks, baselines and every glyph. See docs/research/word-text.md.

Random text in eight fonts, 8 to 28 pt in half points, on Letter and A4 with random margins, indents, alignment, spacing,
kerning, ligatures and compatibility modes. The blind runs of the plain-text research used the same choices.
"""

import math

STYLED = ["Arial", "Times New Roman", "Calibri", "Aptos"]
REGULAR = ["Verdana", "Cambria", "Tahoma", "Courier New"]
COMMON = """the of and a to in is you that it he was for on are as with his they I at be this have from or one had by word
but not what all were we when your can said there use an each which she do how their if will up other about out many then
them these so some her would make like him into time has look two more write go see number no way could people my than first
water been call who oil its now find long down day did get come made may part This There When What Joining Very Quick Zebra
Major Question WAVE Type 1984 2,350.75 (see) end; that: well-known don't""".split()
PAIRS = """office first flow affluent difficult fjord waffle act strict often settle attic title fifty ffi tty AVATAR To Type
Wave Yo fi fl""".split()
KERN, LIGA = '<w:kern w:val="2"/>', '<w14:ligatures w14:val="standardContextual"/>'


def text(R, n, pairs=False):
    out = []
    for _ in range(n):
        if pairs and R.random() < 0.35:
            w = R.choice(PAIRS)
        elif R.random() < 0.55:
            w = R.choice(COMMON)
        else:
            w = "".join(R.choice("etaoinshrdlucmfwypvbgkjqxz"[: R.randint(8, 26)]) for _ in range(R.randint(1, 11)))
            w = w.capitalize() if R.random() < 0.15 else w
            w += R.choice(",.;:?!") if R.random() < 0.1 else ""
        out.append(w)
    return " ".join(out)


def runs(R, words, look):
    """Splits the text into runs with other fonts, sizes and styles."""
    out, words = [], words.split(" ")
    while words:
        n = R.randint(1, 8)
        part, words = words[:n], words[n:]
        font = R.choice([look["font"]] * 2 + [R.choice(STYLED)])
        styled = font in STYLED
        size = R.choice([look["size"]] * 2 + [min(28, look["size"] + 2)])
        out.append((" ".join(part) + " " * bool(words), dict(font=font, size=size, bold=styled and R.random() < 0.4, italic=styled and R.random() < 0.3)))
    return out


def case(R):
    kind = R.choice(["plain", "mixed", "justified", "kerned", "spaced"])
    w, h = (12240, 15840) if R.random() < 0.75 else (11906, 16838)
    left = right = top = 1440
    if R.random() < 0.6:
        left, right, top = R.randint(700, 2200), R.randint(700, 4500), R.randint(900, 1900)
    body, used, room = "", 0, (h - top - 1440) / 20 - 20
    while True:
        font, size = R.choice(STYLED + REGULAR), R.randint(16, 56) / 2
        styled = font in STYLED and kind != "kerned"
        look = dict(font=font, size=size, bold=styled and R.random() < 0.25, italic=styled and R.random() < 0.25)
        indent = R.choice([0, 0, R.randint(1, 900)])
        width = w - left - right - indent
        words = text(R, max(3, int(R.randint(20, 75) * 11 / size * width / 9360)), kind == "kerned")
        align = "both" if kind == "justified" else R.choice(["left", "left", "center", "right"])
        rule, line, before, after = "auto", 240, 0, 0
        if kind == "spaced":
            rule, line = R.choice([
                ("auto", R.choice([259, 276, 278, 300, 360, 480, R.randint(150, 500)])),
                ("exact", 12 * R.randint(int(size * 1.3), int(size * 2.5))),
                ("atLeast", R.randint(100, 700)),
            ])  # fmt: skip
            before, after = R.choice([0, 120, R.randint(0, 300)]), R.choice([0, 160, R.randint(0, 300)])
        # One page per case, so that a wrong height can't move text to another page: leave room to spare.
        tallest = (size + 2) * 1.35
        tall = max(tallest, line / 20) if rule != "auto" else tallest * max(1, line / 240)
        need = math.ceil(len(words) * (size + 2) * 0.62 / (width / 20) + 1) * tall + (before + after) / 20
        if used + need > room:
            if body:
                break
            continue
        used += need
        parts = runs(R, words, look) if kind == "mixed" else [(words, look)]
        extra = {}
        if kind == "kerned":
            kern = R.random() < 0.5
            extra = dict(before=KERN * kern, after=LIGA)
        ppr = (
            f'<w:spacing w:before="{before}" w:after="{after}" w:line="{line}" w:lineRule="{rule}"/>'
            f'<w:ind w:left="{indent}"/><w:jc w:val="{align}"/>'
        )
        body += para("".join(run(t, **k, **extra) for t, k in parts), ppr, **parts[0][1])
    return dict(body=body, sect=sect(w, h, left, right, top), mode=R.choice([15, 15, 15, 14, 12, 11]), tags=[kind])

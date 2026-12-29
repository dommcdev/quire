"""Word prints text in a whole number of 600 dpi dots: em = round(size / 0.12 pt), so 11 pt becomes 92 dots, 11.04 pt.

Plain Latin text, 5 to 72 pt in half points, in the fonts and compatibility modes documents use most.
"""

STYLED = ["Arial", "Times New Roman", "Calibri", "Aptos"]
REGULAR = ["Verdana", "Cambria", "Tahoma", "Courier New"]
WORDS = "the quick brown fox jumps over a lazy dog while seven wizards mix fluid jars of black quartz 1984".split()


def case(R):
    body = ""
    for _ in range(5):
        font, size = R.choice(STYLED + REGULAR), R.randint(10, 144) / 2
        look = dict(font=font, size=size, bold=font in STYLED and R.random() < 0.3, italic=font in STYLED and R.random() < 0.3)
        text = " ".join(R.choice(WORDS) for _ in range(max(1, int(40 / size))))
        body += para(run(text, **look), **look)
    return dict(body=body, mode=R.choice([15, 15, 14, 12, 11]))

"""Dashes, no-break spaces and groups of blanks restart Word's PDF text operations."""


def case(R):
    body = ""
    for _ in range(8):
        style = dict(
            font=R.choice(
                ["Arial", "Times New Roman", "Calibri", "Aptos", "Verdana", "Cambria"]
            ),
            size=R.randint(16, 32) / 2,
            bold=R.random() < 0.25,
            italic=R.random() < 0.25,
        )
        left = R.choice(["early", "Café", "First", "Today", "6", "We’ll"])
        right = R.choice(["time", "next year", "later", "again", "11", "today"])
        sign = R.choice(["—", "–", "-", "\xa0", "——", "–—", "\xa0\xa0"])
        gap = R.choice(["", " ", "  "])
        text = left + gap + sign + gap + right
        prefix = run("Here: ", font="Arial", size=10) if R.random() < 0.3 else ""
        align = R.choice(["left", "center", "right"])
        body += para(prefix + run(text, **style), f'<w:jc w:val="{align}"/>', **style)
    return dict(body=body, mode=R.choice([11, 12, 14, 15]), tags=["operations"])

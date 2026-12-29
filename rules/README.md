# Layout rules and their cases

Each rule is two files. `tools/gate.py` uses them to check the rule against Word; [docs/gate.md](../docs/gate.md) says what has to hold.

## `NAME.py`: the cases

```python
"""What Word does, in a sentence or two, and what the cases cover."""

def case(R):
    text = R.choice(["one", "two"])
    return dict(body=para(run(text, size=11), size=11), mode=R.choice([15, 14]), tags=["plain"])
```

- `case(R)` returns one small document. `R` is a seeded `random.Random`, and the only source of chance: the same seed must give the same documents. The gate calls it with seeds you never see.
- **Cover everything the rule claims**, at the frequencies that make failures likely: sizes, fonts, modes, neighbours. A case that Word lays out right by luck proves nothing.
- `body` is the XML of the paragraphs and tables. Optional: `sect` (inside of `sectPr`), `mode` (compatibility mode, 15 if left out), `styles`, `settings`, `numbering` (XML added to those parts), `tags` (words that leftovers can refer to), and `alone=True` for a case that names a font Word lacks.
- Helpers that are already there: `run(text, font, size, bold, italic, before, after)`, `para(runs, ppr, ...)`, `rpr(...)`, `sect(w, h, left, right, top, bottom)`, `escape`. Import from the standard library only.
- One case should fit on a page unless the rule is about pages.

`tools/cases.py rules/NAME.py SEED COUNT OUT` writes the documents, to look at them.

## `NAME.json`: what it claims

```json
{"fixes": ["size"], "done": false, "seed": 1, "cases": 80, "leftovers": []}
```

- `fixes`: the kinds of difference that must be gone, as `tools/exact.py` names them. Kinds the rule doesn't name are left alone.
- `seed` and `cases` choose the rule's own cases, at least 40. They aren't secret.
- `done`: the gate sets it when the rule merges. Until then the rule is a plan, and nothing has to hold.
- `leftovers`: small errors that remain in its own cases:

```json
{"id": "last-two-letters", "cause": "unknown", "kind": "advance", "max": 0.12, "only": ["justified"],
 "why": "The last two letters of a justified line share a dot differently; the line's end is right.",
 "ruled_out": "Kerning, the width of the last space, rounding of the shares at 1/8192 pixel.",
 "differences": 14, "cases": 9, "tests": [3, 41, 77]}
```

| Field | Meaning |
| --- | --- |
| `cause`, `why` | What causes it, with the evidence. `"unknown"` is allowed, but then `ruled_out`, `only` and three tests are needed. |
| `kind`, `max`, `only` | What the entry covers: this kind of difference, up to `max` points (0.25 at most, two dots), in cases with one of these tags. |
| `differences`, `cases` | How often it occurs in the rule's own cases. `gate.py rule NAME --write` fills them in, and the gate corrects them downwards. |
| `tests` | Numbers of own cases that show it. |

## `explained.json`: losses in real documents

A list of `{"id", "error", "why", "case"}`: a right rule brought another error into view. `case` is a small document in the form above that shows the rule is right and that the difference called `error` remains. Never name or quote the real document here; this repository is public.

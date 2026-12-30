#!/usr/bin/env -S uv run --quiet --script
# /// script
# requires-python = ">=3.12"
# dependencies = ["pymupdf==2.3", "numpy==2.5.5", "fonttools==4.69.1"]
# ///
"""Tests for find.py that need neither Word nor Quire: a made-up rule stands in for the difference."""

import sys, os

if not sys.flags.isolated:
    os.execv(sys.executable, [sys.executable, "-I", *sys.argv])

import io, json, unittest, zipfile
from xml.etree import ElementTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import find as F

FEATS = """script.latin table.any table.borders table.merged-across table.merged-down table.width-percent table.fixed-widths page.header page.footer
page.several-sections page.columns list.bullet list.nested-level object.inline-picture para.tab-center para.border para.indent-left text.bold
text.mixed-fonts-in-paragraph text.mixed-sizes-in-paragraph text.line-break field.page-number page.different-first-header text.kerning para.space-before""".split()
VALS = {"font-latin": {"Arial": 9, "Calibri": 4}, "size": {"11": 9, "14": 1}, "align": {"left": 5, "justify": 5}, "line": {"x1.15": 3, "exact 12": 1},
        "space-after": {"8.0": 3}, "list-format": {"bullet": 3, "lowerLetter": 1}, "style": {"heading 1": 2, "List Paragraph": 1}}  # fmt: skip
F.census = lambda: [(frozenset(FEATS), VALS)]
W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"


def shrink(doc, shows, most=200):
    """Runs a difference to its end; `shows` stands for Word and Quire. The state goes through JSON, as on disk."""
    s = F.Shrink.new(doc, "x").s
    for _ in range(most):
        s = json.loads(json.dumps(s))
        p = F.Shrink(s).plan()
        if p is None:
            return s
        tries = [(e, k, F.apply(s["doc"], e)) for e, k in p]
        F.Shrink(s).advance([(e, k, d, shows(d)) for e, k, d in tries])
    raise AssertionError("never ends")


class Documents(unittest.TestCase):
    def test_same_seed_same_file(self):
        for i in range(20):
            self.assertEqual(F.docx(F.make(f"s/{i}")), F.docx(F.make(f"s/{i}")))
        self.assertNotEqual(F.docx(F.make("s/1")), F.docx(F.make("s/2")))

    def test_sound(self):
        """Every part is well-formed, tables add up, and what is referred to exists, also after taking things away at random."""
        import random

        R = random.Random(1)
        for i in range(60):
            d = F.make(f"v/{i}")
            for _ in range(3):
                z = zipfile.ZipFile(io.BytesIO(F.docx(d)))
                parts = {n: ElementTree.fromstring(z.read(n)) for n in z.namelist() if n.endswith((".xml", ".rels"))}
                body = parts["word/document.xml"]
                styles = {s.get(W + "styleId") for s in parts["word/styles.xml"].iter(W + "style")}
                nums = {s.get(W + "numId") for s in parts["word/numbering.xml"].iter(W + "num")}
                self.assertLessEqual({s.get(W + "val") for s in body.iter(W + "pStyle")} | {s.get(W + "val") for s in body.iter(W + "tblStyle")}, styles)
                self.assertLessEqual({s.get(W + "val") for s in body.iter(W + "numId")}, nums)
                for t in body.iter(W + "tbl"):
                    cols = len(t.find(W + "tblGrid"))
                    for r in t.findall(W + "tr"):
                        spans = [c.find(f"{W}tcPr/{W}gridSpan") for c in r.findall(W + "tc")]
                        self.assertEqual(sum(1 if s is None else int(s.get(W + "val")) for s in spans), cols)
                for c in body.iter(W + "tc"):
                    self.assertEqual(c[-1].tag, W + "p")
                e = [e for p in F.PHASES for e in F.edits(d, p)]
                d = F.apply(d, R.sample(e, len(e) // 4))


class Shrinking(unittest.TestCase):
    def find(self, shows):
        return next(d for i in range(500) if shows(d := F.make(f"q/{i}")) and F.size(d)["paragraphs"] > 8)

    def test_one_setting(self):
        shows = lambda d: any(n["t"] == "p" and n["a"].get("jc") == "both" and any("-" in r.get("x", "") for r in n["c"]) for n in F.walk(d))
        s = shrink(self.find(shows), shows)
        self.assertEqual({k: s["doc"] and F.size(s["doc"])[k] for k in ("paragraphs", "runs", "words", "settings")}, dict(paragraphs=1, runs=1, words=1, settings=1))
        self.assertLess(s["tried"], 250)

    def test_two_parts_apart(self):
        """A table and a list that only matter together."""
        shows = lambda d: any(n["t"] == "tbl" for n in F.walk(d)) and any(n["a"].get("num") for n in F.walk(d) if n["t"] == "p")
        s = shrink(self.find(shows), shows)
        self.assertLessEqual(F.size(s["doc"])["paragraphs"], 1)
        self.assertEqual(sum(n["t"] == "tc" for n in F.walk(s["doc"])), 1)

    def test_values(self):
        shows = lambda d: any(n["t"] == "r" and n["a"].get("size", 0) > 20 for n in F.walk(d))
        s = shrink(self.find(shows), shows)
        self.assertEqual([n["a"]["size"] for n in F.walk(s["doc"]) if n["t"] == "r"], [22])

    def test_lift(self):
        """What doesn't need the header or table it is in, gets out."""
        shows = lambda d: any(n["t"] == "r" and "?" in n["x"] for n in F.walk(d))
        inside = lambda d: shows(d) and not any(c["t"] == "p" and shows(dict(d, c=[dict(d["c"][0], c=[c], hdr=[], ftr=[], hdr1=[], ftr1=[])])) for s in d["c"] for c in s["c"])
        d = next(d for i in range(3000) if inside(d := F.make(f"l/{i}")))
        s = shrink(d, shows)["doc"]
        self.assertEqual([[n["t"] for n in x["c"]] for x in s["c"]], [["p"]])
        self.assertFalse(set(s["c"][0]) & {"hdr", "ftr", "hdr1", "ftr1"})

    def test_nothing_helps(self):
        d = self.find(lambda d: True)
        self.assertEqual(shrink(d, lambda x: x == d)["doc"], d)

    def test_columns(self):
        c = lambda i, **a: dict(id=i, t="tc", a=a, c=[])
        t = dict(id=2, t="tbl", a=dict(grid=[1, 2, 3]), c=[dict(id=3, t="tr", a={}, c=[c(4, span=2), c(5)]), dict(id=6, t="tr", a={}, c=[c(7), c(8), c(9)])])
        d = dict(id=0, t="doc", a={}, styles=[], lists=[], c=[dict(id=1, t="sect", a={}, c=[t])])
        x = F.apply(d, [["col", 2, 0], ["col", 2, 2]])["c"][0]["c"][0]
        self.assertEqual(x["a"]["grid"], [2])
        self.assertEqual([[n["id"] for n in r["c"]] for r in x["c"]], [[4], [8]])
        self.assertEqual(x["c"][0]["c"][0]["a"], {})


class Results(unittest.TestCase):
    def test_signs(self):
        c = lambda kind, word, quire, by=None: dict(kind=kind, by=by, count=1, pushed=0, page=1, where="a", word=word, quire=quire)
        r = dict(layout=False, pixels={}, causes=[c("advance", 5, 5.12, 0.12), c("advance", 5, 5.02, 0.02), c("page", "page 1", "page 2"),
                 c("line position", [0, 0, 9, 1], [0, 3, 9, 4]), c("line moved with the text", [0] * 4, [1] * 4)])  # fmt: skip
        self.assertEqual(set(F.signs(r)), {"advance small", "advance tiny", "page break", "line position down large"})
        self.assertEqual(F.signs(dict(layout=True, causes=[], pixels={"150": dict(why={}, step=0)})), {})

    def test_groups(self):
        """More left than needed joins the group it includes; another kind doesn't."""
        d = lambda name, sig, *t: dict(name=name, sig=sig, traits=list(t), also=[], doc=F.make("g/1"))
        g = F.groups([d("a", "advance small", "para.indent-left"), d("b", "line start small", "para.indent-left", "text.kerning"), d("c", "line height or spacing small", "para.indent-left")])
        self.assertEqual(sorted(sorted(x["name"] for x in y["items"]) for y in g), [["a", "b"], ["c"]])


if __name__ == "__main__":
    unittest.main()

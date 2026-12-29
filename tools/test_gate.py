#!/usr/bin/env -S uv run --quiet --script
# /// script
# requires-python = ">=3.12"
# dependencies = ["pymupdf==2.3", "numpy==2.5.5", "pillow"]
# ///
"""Checks gate.py on a small repository with a stand-in for Word and a stand-in for Quire: what it accepts and rejects.
Run: tools/test_gate.py. No Word, no Cargo, no lab. The real exact.py does the comparing."""

import contextlib, io, json, os, random, re, subprocess, sys, tempfile, unittest, zipfile
from types import SimpleNamespace as NS
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import cases, gate, references

# Draws a document: each paragraph is `size x text`. A real layout engine isn't needed, only right and wrong numbers.
# RULE is what Word does; the variables above it are what a version of Quire gets wrong.
DRAW = '''#!{python}
import re, shutil, sys, zipfile, pymupdf
ROUND = {round}      # sizes in whole dots
OFF = {off}          # justified lines start this many dots off ...
EVERY = {every}      # ... when their number divides by this
BROKEN = {broken!r}  # a word that breaks the size rule
TITLE = {title}      # Title lines are 3 pt too low
NOTE = {note!r}      # only in the file, not on the page
def draw(src, out):
    x = zipfile.ZipFile(src).read("word/document.xml").decode()
    d = pymupdf.open(); page = d.new_page(); y = 60
    for size, jc, text in re.findall(r'<w:p><w:pPr><w:jc w:val="(?:\\w+)"/>.*?</w:p>', x) and [
            (float(re.search(r'<w:sz w:val="(\\d+)"', p)[1]) / 2, re.search(r'<w:jc w:val="(\\w+)"', p)[1], re.search(r">([^<]+)</w:t>", p)[1])
            for p in re.findall(r"<w:p>.*?</w:p>", x)]:
        em = int(size / .12 + .5) * .12 if ROUND and not (BROKEN and BROKEN in text) else size
        n = int(re.search(r"\\d+", text)[0])
        left = 72 + (OFF * .12 if jc == "both" and EVERY and n % EVERY == 0 else 0)
        y += 40
        page.insert_text((left, y + (3 if TITLE and "Title" in text else 0)), text, fontsize=em, fontname="helv")
    d.set_metadata(dict(title=NOTE))
    d.save(out, no_new_id=True)
a = sys.argv[1:]
if a[0] == "pdfs":
    for l in sys.stdin:
        s, o = l.rstrip("\\n").split("\\t"); draw(s, o)
elif a[0] == "pdf": draw(a[1], a[2])
elif a[0] == "convert": shutil.copy(a[1], a[2])
'''
WORD = dict(round=True, off=0, every=0, broken="", title=False, note="")
OLD = WORD | dict(round=False)
CASE = '''
def case(R):
    body = ""
    for k in range(3):
        size, jc = R.randint(20, 40) / 2, R.choice(["left", "both"])
        body += f'<w:p><w:pPr><w:jc w:val="{jc}"/></w:pPr>' + run(f"Line {R.randint(0, 999)} WORDS", size=size) + "</w:p>"
    return dict(body=body, tags=["justified"] * ('"both"' in body))
'''
WHY = "The start of a justified line is one dot off; seen in Word's own numbers for these cases."


def line(text, size=12.0, jc="left"):
    return f'<w:p><w:pPr><w:jc w:val="{jc}"/></w:pPr>{cases.run(text, size=size)}</w:p>'


def quire(**k):
    return DRAW.format(python=sys.executable, **(OLD | k))


class Fake(gate.Gate):
    """The gate with stand-ins for Cargo, Word and the machines."""

    outside_now = dict(word="1", windows="1", locale="en-US", ui="en-US", normal_dotm_sha256="AB", printer=dict(device="p,x", driver="d", ticket="t"), fonts_sha256_base64={"system\\a": "1"})  # fmt: skip
    failing_now = {"real": ["old::known"], "substitutes": []}
    exports = 0

    def build(self, wt):
        p = wt + "/crates/quire/src/quire.py"
        os.chmod(p, 0o755)
        return p

    def snapshot(self):
        return self.outside_now

    def inside(self):
        return dict(comparison=self.tool)

    def tests(self, wt):
        return self.failing_now

    def export(self, folder):
        for f in os.listdir(folder):
            if f.endswith(".docx"):
                Fake.exports += 1
                subprocess.run([self.word_cli, "pdf", f"{folder}/{f}", f"{folder}/{f[:-5]}.word.pdf"], check=True)


class GateTest(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(prefix="gate-test-", dir=os.environ.get("TMPDIR"))
        self.addCleanup(t.cleanup)
        self.t = t.name
        self.repo, self.corpus = self.t + "/repo", self.t + "/corpus"
        for d in ("lo", "web", "flat", "swarm/locks", "gate"):
            os.makedirs(f"{self.corpus}/{d}")
        self.tools = self.t + "/tools"  # its own environment.json
        subprocess.run(["cp", "-r", HERE, self.tools], check=True)
        p = mock.patch.object(gate, "HERE", self.tools)
        p.start(), self.addCleanup(p.stop)
        self.word = self.t + "/word.py"
        self.put(self.word, DRAW.format(python=sys.executable, **WORD))
        os.chmod(self.word, 0o755)
        Fake.word_cli = self.word
        # Real documents: one exact, some with wrong sizes, one with an error the wrong size hides.
        for n, body in {
            "a-exact": line("Line 1 fine"),  # 12 pt is a whole number of dots
            "b-sizes": line("Line 2 text", 11) + line("Line 3 more", 14.5),
            "c-title": line("Line 4 Title", 12),
        }.items():
            self.document(n, body)
        with open(self.corpus + "/flat/private.docx", "w") as f:
            f.write("never opened")
        os.chmod(self.corpus + "/flat", 0)
        self.addCleanup(os.chmod, self.corpus + "/flat", 0o700)
        for d in ("lo", "web"):
            references.record(f"{self.corpus}/{d}", dict(word="1", windows="1"))
        self.git("init", "-q", "-b", "main", self.repo, cwd=self.t)
        self.put("crates/quire/src/quire.py", quire())
        self.put("TODO.md", "# TODO\n")
        self.put("tools/x", "")
        self.put("tests/compat/x", "")
        self.put("rules/explained.json", "[]\n")
        self.commit("start")
        self.git("branch", "good")
        gate.save(self.corpus + "/gate/settings.json", dict(branch="good", jobs=2, worktree=self.t + "/wt"))
        g = self.gate()
        g.environment(record=True)
        with contextlib.redirect_stdout(io.StringIO()):
            g.baseline()

    def gate(self):
        return Fake(corpus=self.corpus, state=self.corpus + "/gate", repo=self.repo)

    def git(self, *a, cwd=None):
        r = subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a], cwd=cwd or self.repo, capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        return r.stdout

    def put(self, path, text):
        p = path if path[0] == "/" else f"{self.repo}/{path}"
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w") as f:
            f.write(text)

    def document(self, name, body):
        p = f"{self.corpus}/lo/{name}.docx"
        cases.docx(p, body)
        subprocess.run([self.word, "pdf", p, p[:-5] + ".word.pdf"], check=True)

    def commit(self, m="change"):
        self.git("add", "-A"), self.git("commit", "-q", "--allow-empty", "-m", m)

    def rule(self, name="sizes", leftovers=(), fixes=("size", "line start"), case=CASE, **k):
        self.put(f"rules/{name}.py", case)
        self.regression_test()
        gate.save(f"{self.repo}/rules/{name}.json", dict(fixes=list(fixes), seed=1, cases=40, leftovers=list(leftovers)) | k)

    def regression_test(self):
        self.put("crates/quire/tests/new.rs", os.urandom(4).hex())

    def leftover(self, **k):
        return dict(id="last-dot", cause="line ends", why=WHY, kind="line start", max=0.12, only=["justified"], differences=99, cases=40, tests=[]) | k

    def submit(self, rules=(), explain=(), agent="author", ok=True, says="REJ|MERG|REF"):
        self.commit()
        out = io.StringIO()
        with contextlib.redirect_stdout(out), mock.patch.dict(os.environ, OPENCODE_SESSION_ID="s1"):
            try:
                code = self.gate().submit(NS(m="change", rule=list(rules), explain=list(explain), agent=agent))
            except SystemExit as e:
                code = e.code
        out = out.getvalue()
        self.assertEqual(code, 0 if ok is True else 2 if ok is None else 1, out)
        self.assertRegex(out, says)
        merged = self.git("merge-base", "--is-ancestor", "HEAD", "good") == "" if ok is True else None
        if ok is True:
            self.assertTrue(merged)
            self.git("reset", "-q", "--hard", "good")
        return out

    def confirm(self, what, by="reviewer"):
        self.commit()
        self.git("branch", "-f", "author")
        with contextlib.redirect_stdout(io.StringIO()), mock.patch.dict(os.environ, OPENCODE_SESSION_ID="s2"):
            self.gate().confirm("author", what, by)

    def listed(self, fixed=None, **k):
        """A leftover with its true numbers and test cases."""
        g = self.gate()
        g.environment()
        self.rule(leftovers=[self.leftover()])
        made = g.make(self.repo, "sizes", 1, 40, "own")
        cli = self.t + "/try.py"
        self.put(cli, quire(round=True, **(fixed or {})))
        os.chmod(cli, 0o755)
        m = gate.load(self.repo + "/rules/sizes.json")
        left, stray = gate.tally(m, {n: r for n, (_, r) in g.measure(cli, made["items"]).items()}, made["tags"])
        n, cs = left["last-dot"]
        return self.leftover(**dict(differences=n, cases=len(cs), tests=sorted(int(c[-3:]) for c in cs)[:3]) | k), stray

    # -- accepted

    def test_right_rule(self):
        self.put("crates/quire/src/quire.py", quire(round=True))
        self.rule(fixes=["size"])
        before = len(gate.load(self.corpus + "/gate/exact.json"))
        out = self.submit(["sizes"], says="right in 40 own and 40 fresh cases")
        self.assertNotIn("private", out)
        self.assertTrue(gate.load(self.repo + "/rules/sizes.json")["done"])
        # The exact set grew by the document that became exact and by all cases.
        self.assertEqual(len(gate.load(self.corpus + "/gate/exact.json")), before + 81)

    def test_harmless_change(self):
        self.put("crates/quire/src/quire.py", quire(note="another title"))
        self.submit(says="written differently and look the same")
        self.put("docs/x.md", "words")
        self.submit(says="changed 0 of 3 documents")

    def test_listed_leftover_merges_and_then_only_shrinks(self):
        entry, _ = self.listed(dict(off=1, every=20))
        self.assertGreater(entry["differences"], 0)
        self.put("crates/quire/src/quire.py", quire(round=True, off=1, every=20))
        self.rule(leftovers=[entry | dict(differences=entry["differences"] + 5)])
        self.put("TODO.md", "- last-dot\n")
        # Cases must show each cause without the change: line starts were right before.
        self.confirm("sizes/last-dot")
        self.submit(["sizes"], ok=False, says="don't show line start")
        # The old version also had wrong line starts.
        self.reset_base(quire(off=3, every=1))
        self.put("crates/quire/src/quire.py", quire(round=True, off=1, every=20))
        self.rule(leftovers=[entry | dict(differences=entry["differences"] + 5)])
        self.put("TODO.md", "- last-dot\n")
        out = self.submit(["sizes"], says=r"left over: sizes/last-dot \(line ends\)")
        # The list now holds the measured number, not the author's.
        self.assertEqual(gate.load(self.repo + "/rules/sizes.json")["leftovers"][0]["differences"], entry["differences"])
        # It grows: rejected, whether the list is raised or not.
        self.regression_test()
        self.put("crates/quire/src/quire.py", quire(round=True, off=1, every=10))
        self.submit(["sizes"], ok=False, says="last-dot grew")
        self.rule(leftovers=[entry | dict(differences=entry["differences"] * 3, cases=39)], done=True)
        self.submit(["sizes"], ok=False, says="the list may only shrink")
        self.git("reset", "-q", "--hard", "good")
        # Counting in other cases doesn't start the list over: it needs a new confirmation.
        self.regression_test()
        gate.save(self.repo + "/rules/sizes.json", gate.load(self.repo + "/rules/sizes.json") | dict(cases=41))
        self.submit(["sizes"], ok=False, says="last-dot isn't confirmed by someone else")
        self.git("reset", "-q", "--hard", "good")
        # Another change can't make it grow either, though it names no such rule.
        self.put("crates/quire/src/quire.py", quire(round=True, off=1, every=10))
        self.rule("other", case=CASE.replace("WORDS", "OTHER"), fixes=["size"])
        self.submit(["other"], ok=False, says="sizes/last-dot grew in stored cases")
        self.git("reset", "-q", "--hard", "good")
        # It shrinks: the list follows by itself, and an entry that is gone disappears.
        self.put("crates/quire/src/quire.py", quire(round=True))
        self.regression_test()
        self.submit(["sizes"])
        self.assertEqual(gate.load(self.repo + "/rules/sizes.json")["leftovers"], [])

    def reset_base(self, text):
        self.git("checkout", "-q", "-B", "main", "good")
        self.git("clean", "-fdq")
        self.put("crates/quire/src/quire.py", text)
        self.commit()
        self.git("branch", "-f", "good")
        os.unlink(self.corpus + "/gate/exact.json")
        with contextlib.redirect_stdout(io.StringIO()):
            self.gate().baseline()

    # -- rejected

    def test_fails_on_fresh_cases(self):
        # Right on its own cases only: the numbers in the author's cases are known.
        g = self.gate()
        g.environment()
        self.rule(fixes=["size"])
        made = g.make(self.repo, "sizes", 1, 40, "own")
        seen = {x for d, _ in made["items"].values() for x in re.findall(r"Line (\d+) ", zipfile.ZipFile(d).read("word/document.xml").decode())}
        text = quire(round=True).replace("and not (BROKEN and BROKEN in text)", f"and re.search(r'\\d+', text)[0] in {sorted(seen)!r}")
        self.put("crates/quire/src/quire.py", text)
        out = self.submit(["sizes"], ok=False, says=r"fails on \d+ of 40 fresh cases")
        self.assertNotRegex(out, r"fresh/|Line \d")  # nothing about which
        # The same seed counts again next time, next to a new one.
        n = Fake.exports
        self.submit(["sizes"], ok=False, says=r"(?s)fails on \d+ of 40 fresh cases.*fails on \d+ of 40")
        self.assertEqual(Fake.exports - n, 40)

    def test_breaks_something_exact(self):
        self.put("crates/quire/src/quire.py", quire(round=True, title=True))
        self.rule(fixes=["size"])
        self.submit(["sizes"], ok=False, says="1 documents or cases stop being exact: lo/c-title.docx")

    def test_unlisted_leftover(self):
        self.reset_base(quire(off=3, every=1))
        entry, _ = self.listed(dict(off=1, every=20))
        self.put("crates/quire/src/quire.py", quire(round=True, off=1, every=20))
        self.rule()
        self.submit(["sizes"], ok=False, says=r"own cases are neither fixed nor listed:\n  case \d+: line start by 0.12 pt")
        # Listed for one dot, but two dots off.
        self.put("crates/quire/src/quire.py", quire(round=True, off=2, every=20))
        self.rule(leftovers=[entry])
        self.put("TODO.md", "last-dot")
        self.submit(["sizes"], ok=False, says="neither fixed nor listed")
        # Nobody else confirmed it; the author can't.
        self.put("crates/quire/src/quire.py", quire(round=True, off=1, every=20))
        self.submit(["sizes"], ok=False, says="isn't confirmed by someone else")
        self.confirm("sizes/last-dot", by="author2")
        self.submit(["sizes"], agent="author2", ok=False, says="isn't confirmed by someone else")

    def test_what_a_list_may_say(self):
        ok = dict(fixes=["line start"], seed=1, cases=40, leftovers=[self.leftover(tests=[1])])
        self.assertEqual(gate.valid("x", ok), [])
        bad = lambda **k: "\n".join(gate.valid("x", ok | dict(leftovers=[self.leftover(**dict(tests=[1]) | k)])))
        self.assertIn("isn't a small error", bad(max=0.5))
        self.assertIn("ruled_out", bad(cause="unknown"))
        self.assertIn("three test cases", bad(cause="unknown", ruled_out="x" * 50))
        self.assertEqual("", bad(cause="unknown", ruled_out="x" * 50, tests=[1, 2, 3]))
        self.assertIn("needs `only`", bad(cause="Unknown", only=[], ruled_out="x" * 50, tests=[1, 2, 3]))
        self.assertIn("say what causes it", bad(why="dots"))
        self.assertIn("needs no entry", bad(kind="colour"))
        two = ok | dict(leftovers=[self.leftover(tests=[1]), self.leftover(id="b", tests=[2])])
        self.assertIn("cover the same cases", gate.valid("x", two)[0])

    def test_too_many_leftovers(self):
        self.reset_base(quire(off=3, every=1))
        entry, _ = self.listed(dict(off=1, every=1))
        self.put("crates/quire/src/quire.py", quire(round=True, off=1, every=1))
        self.rule(leftovers=[entry])
        self.submit(["sizes"], ok=False, says="That is a missing rule, not a leftover")

    def test_more_common_than_listed(self):
        self.assertLess(gate.fisher(1, 100, 12, 100), gate.CHANCE)
        self.assertGreater(gate.fisher(5, 100, 9, 100), gate.CHANCE)
        self.assertGreater(gate.fisher(0, 100, 1, 100), gate.CHANCE)

    def test_unexplained_loss_and_its_explanation(self):
        # Sizes were wrong and hid that titles are too low: with the right size, three lines of one document move.
        hides = quire().replace('(3 if TITLE and', '(3 if TITLE and ROUND and').replace("TITLE = False", "TITLE = True")
        self.document("d-hides", "".join(line(f"Line {i} Title and some more words", 11) for i in range(9)))
        os.unlink(self.corpus + "/lo/c-title.docx"), os.unlink(self.corpus + "/lo/c-title.word.pdf")
        references.record(self.corpus + "/lo", dict(word="1", windows="1"))
        self.reset_base(hides)
        self.put("crates/quire/src/quire.py", hides.replace("ROUND = False", "ROUND = True"))
        self.rule(fixes=["size"])
        self.submit(["sizes"], ok=False, says=r"(?s)need.*explanation:\n  lo/d-hides.docx: its distance from Word grew from \d+ to \d+ pt")
        case = line("Line 1 Title", 11)
        gate.save(self.repo + "/rules/explained.json", [dict(id="title-height", error="line height or spacing", why="Titles are 3 pt too low", case=case)])
        self.submit(["sizes"], ["title-height=d-hides"], ok=False, says="(?s)isn't in TODO.md.*nobody else has confirmed it")
        self.put("TODO.md", "- title-height\n")
        self.confirm("title-height")
        self.submit(["sizes"], ["title-height=d-hides"], says="needing an explanation 1")
        self.assertTrue(os.path.exists(self.corpus + "/gate/cases/explained/title-height/set.json"))

    def test_names_no_rule(self):
        self.put("crates/quire/src/quire.py", quire(round=True))
        self.submit(ok=False, says="has to name a rule")

    def test_new_failing_test(self):
        self.put("crates/quire/src/quire.py", quire(note="x"))
        with mock.patch.object(Fake, "failing_now", {"real": ["old::known", "new::broken"], "substitutes": []}):
            self.submit(ok=False, says=r"tests fail: new::broken \(real fonts\)")

    def test_files_it_may_not_touch(self):
        self.put("tools/x", "changed")
        self.submit(ok=False, says="may not touch: tools/x")

    def test_wrong_environment(self):
        self.put("crates/quire/src/quire.py", quire(note="x"))
        for k, v in dict(word="2", fonts_sha256_base64={"system\\a": "2"}).items():
            with mock.patch.object(Fake, "outside_now", Fake.outside_now | {k: v}):
                self.submit(ok=None, says="REFUSED: this isn't the recorded environment")
        with open(self.corpus + "/lo/a-exact.word.pdf", "ab") as f:
            f.write(b" ")
        self.submit(ok=None, says="1 references changed since they were recorded")
        gate.save(self.corpus + "/lo/word-build.json", dict(word="0", windows="1", references={}))
        self.submit(ok=None, says="references are from Word 0")

    def test_more_office_fonts_are_fine(self):
        more = Fake.outside_now | dict(fonts_sha256_base64={"system\\a": "1", "office\\b": "1"})
        with mock.patch.object(Fake, "outside_now", more):
            self.assertEqual(self.gate().environment(), 1)

    def test_batch(self):
        """Two changes in one group; the second breaks a test, the first still merges."""
        self.put("docs/a.md", "a")
        self.commit()
        one = self.git("rev-parse", "HEAD").strip()
        self.git("checkout", "-q", "-B", "two", "good")
        self.put("docs/b.md", "b")
        self.commit()
        two = self.git("rev-parse", "HEAD").strip()
        g = self.gate()
        reqs = [(f"{i}-{os.getpid()}", dict(agent=a, session=None, commit=c, m=a, rules=[], explain=[], t=0)) for i, (a, c) in enumerate((("one", one), ("two", two)))]
        g.tests = lambda wt: {"real": ["broken"] if os.path.exists(wt + "/docs/b.md") else [], "substitutes": []}
        got = {}
        with mock.patch.object(gate.S, "waiting", lambda: reqs), mock.patch.object(gate.S, "answer", lambda t, ok, why: got.update({t[0]: ok})):
            g.run()
        self.assertEqual(got, {"0": True, "1": False})
        self.git("merge-base", "--is-ancestor", one, "good")

    # -- parts

    def test_same_seed_same_cases(self):
        self.rule(case="import random\n" + CASE.replace("R.randint(0, 999)", "random.randint(0, 9**9)"))
        g = self.gate()
        g.environment()
        with self.assertRaisesRegex(gate.Rejected, "other cases for the same seed"):
            g.make(self.repo, "sizes", 1, 40, "own")

    def test_reads_cargo(self):
        ok = "test result: ok. 3 passed"
        out = f"noise\n== real\n{ok}\nfailures:\n\n---- a::b stdout ----\n\nfailures:\n    a::b\n    c\n\ntest result: FAILED.\nerror: test failed, to rerun pass `-p x --test all`\nerror: 1 target failed:\n== substitutes\n{ok}\n"
        self.assertEqual(gate.Gate.failing(out), {"real": ["a::b", "c"], "substitutes": []})
        with self.assertRaises(gate.Rejected):
            gate.Gate.failing(f"== real\n{ok}\nerror[E0308]: mismatched types\n")

    def test_real_generators(self):
        for n in ("plain_text", "font_size"):
            with tempfile.TemporaryDirectory(dir=self.t) as d:
                p = subprocess.run([sys.executable, "-I", HERE + "/cases.py", f"{HERE}/../rules/{n}.py", "5", "3", d], capture_output=True, text=True)
                self.assertEqual(p.returncode, 0, p.stderr)
                self.assertEqual(len(os.listdir(d)), 4)
            self.assertEqual(gate.valid(n, gate.load(f"{HERE}/../rules/{n}.json")), [])


if __name__ == "__main__":
    unittest.main(warnings="ignore")

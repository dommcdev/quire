#!/usr/bin/env python3
"""The merge gate: is a layout rule right wherever Word was measured? docs/gate.md explains how it decides.

For authors, in their own worktree:
  gate.py rule NAME [--write]      try a rule on its own cases; --write puts the measured numbers in its list of leftovers
  gate.py submit -m MSG [--rule NAME]... [--explain ID=DOCUMENT]...    queue the committed work; merges or rejects it

For whoever confirms (never the author):
  gate.py confirm BRANCH ID --by NAME      a leftover (RULE/ID) or an explained loss (ID) on that branch is what it says

For the coordinator:
  gate.py environment [--record]   compare Word, Windows, printer and fonts with the recorded ones, or record them
  gate.py baseline                 build the integration branch, measure it and add what is exact to the exact set
  gate.py watch NAME               export a rule's own cases, so that they count from now on, before the rule is right
  gate.py set KEY VALUE            branch, jobs, or fonts (report | block)
  gate.py status                   what is exact, what is left over, and the latest decisions
"""

import argparse, collections, contextlib, fcntl, glob, hashlib, json, math, os, re, secrets, shutil, subprocess, sys
import tempfile, time
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import cases, references
import swarm as S  # the queue, its locks and the record are the old gate's

SMALL = 0.25  # a leftover is at most two printer dots
SLACK = 0.006  # exact.py's tolerance
SHARE = 0.01  # all leftovers of a rule together, of the glyphs in its own cases
FRESH = 40, 200  # fewest and most fresh cases
CHANCE = 0.01  # a leftover this unlikely to be only as common as listed is more common
WORSE = 1.05, 5  # total distance from Word: 5% and 5 pt
SAVED = 80, 40  # documents to save and reopen: changed ones, others
BATCH = 100  # documents per turn with Word
ALLOWED = re.compile(r"(crates|app|vendor|rules|docs)/|(TODO|PLAN|REFERENCES|README)\.md$")
MANIFEST = re.compile(r"(^|/)(Cargo\.(toml|lock)|AGENTS\.md|build\.rs)$")


class Rejected(Exception):
    pass


class WrongEnvironment(Exception):
    pass


def digest(data):
    return hashlib.sha256(data).hexdigest()


def of(path):
    with open(path, "rb") as f:
        return digest(f.read())


def load(path, default=None):
    try:
        with open(path) as f:
            return json.load(f)
    except FileNotFoundError:
        return default


def save(path, value):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(f"{path}.{os.getpid()}", "w") as f:
        json.dump(value, f, indent=1)
        f.write("\n")
    os.replace(f"{path}.{os.getpid()}", path)


def append(path, value):
    with open(path, "a") as f:
        f.write(json.dumps(value) + "\n")


def rows(path):
    with contextlib.suppress(FileNotFoundError), open(path) as f:
        return [json.loads(l) for l in f]
    return []


def fisher(a, n, b, m):
    """How likely b or more of m is, if a of n and b of m have the same rate."""
    k = a + b
    return sum(math.comb(m, i) * math.comb(n, k - i) for i in range(b, min(k, m) + 1)) / math.comb(n + m, k)


# ---- rules --------------------------------------------------------------------------------------


def valid(name, m):
    """What is wrong with a rule's list, as text."""
    bad = []
    say = lambda t: bad.append(f"rules/{name}.json: {t}")
    if not isinstance(m, dict) or not m.get("fixes") or not isinstance(m.get("cases"), int) or "seed" not in m:
        return [f"rules/{name}.json needs `fixes`, `seed`, `cases` and `leftovers`"]
    if m["cases"] < FRESH[0]:
        say(f"at least {FRESH[0]} cases")
    seen = set()
    for l in m.get("leftovers", []):
        i = l.get("id", "?")
        if missing := [k for k in ("id", "cause", "why", "kind", "max", "only", "differences", "cases", "tests") if k not in l]:
            say(f"leftover {i} lacks {', '.join(missing)}")
            continue
        if i in seen:
            say(f"two leftovers are called {i}")
        seen.add(i)
        if l["kind"] not in m["fixes"]:
            say(f"{i}: the rule doesn't fix {l['kind']!r}, so it needs no entry")
        if not 0 < l["max"] <= SMALL:
            say(f"{i}: `max` must be at most {SMALL} pt; anything larger isn't a small error")
        if len(l["why"]) < 40:
            say(f"{i}: say what causes it, with the evidence")
        unknown = l["cause"].strip().lower() in ("unknown", "unexplained", "?", "")
        if unknown and (not l["only"] or len(l.get("ruled_out", "")) < 40):
            say(f"{i}: an unknown cause needs `only` (the kind of case it occurs in) and `ruled_out` (what was tried)")
        if len(set(l["tests"])) < (3 if unknown else 1):
            say(f"{i}: needs {'three test cases' if unknown else 'a test case'}")
    ls = m.get("leftovers", [])
    for a, b in ((a, b) for n, a in enumerate(ls) for b in ls[:n]):
        if a.get("kind") == b.get("kind") and (not a.get("only") or not b.get("only") or set(a["only"]) & set(b["only"])):
            say(f"{b.get('id')} and {a.get('id')} cover the same cases; every cause needs its own")
    return bad


def match(m, d, tags):
    """The leftover a difference belongs to, or None."""
    for l in m.get("leftovers", []):
        if d["kind"] == l["kind"] and d["by"] is not None and d["by"] <= l["max"] + SLACK and (not l["only"] or set(l["only"]) & set(tags)):
            return l["id"]


def tally(m, results, tags):
    """({leftover: [differences, {cases}]}, {case: its unlisted differences}) for a rule's causes in its cases."""
    left, stray = collections.defaultdict(lambda: [0, set()]), {}
    for n, r in results.items():
        if "error" in r:
            stray[n] = [dict(kind=r["error"], count=1, page=0)]
            continue
        for d in r["causes"]:
            if d["kind"] in m["fixes"] and d["count"]:
                if i := match(m, d, tags[n]):
                    left[i][0] += d["count"]
                    left[i][1].add(n)
                else:
                    stray.setdefault(n, []).append(d)
    return left, stray


def entry_hash(name, e, basis=None):
    """What a confirmation covers: the entry and the cases it was counted in, but not the counts, which can only shrink."""
    return digest(json.dumps([name, basis, {k: v for k, v in e.items() if k not in ("differences", "cases", "tests")}], sort_keys=True).encode())


def basis(m, generator):
    """Which cases a rule's numbers come from. With others, every leftover has to be confirmed again."""
    return [m["seed"], m["cases"], digest(generator)]


def first(ds):
    d = ds[0]
    s = d["kind"] + (f" by {d['by']} pt" if d.get("by") else "") + f" on page {d.get('page')}"
    return s + (f" at {d['where']!r}: Word {d['word']}, Quire {d['quire']}" if d.get("where") else "") + (f", {len(ds) - 1} more" if len(ds) > 1 else "")


# ---- the gate -----------------------------------------------------------------------------------


class Gate:
    def __init__(self, state=None, corpus=S.CORPUS, repo=None):
        self.corpus = corpus
        self.state = state or os.environ.get("QUIRE_GATE_STATE") or corpus + "/gate"
        self.repo = repo or S.root()
        os.makedirs(self.state + "/queue", exist_ok=True)
        s = load(self.state + "/settings.json", {})
        self.branch, self.jobs, self.fonts = s.get("branch", S.BRANCH), int(s.get("jobs", 5)), s.get("fonts", "report")
        self.wt = s.get("worktree") or os.path.dirname(S.GATE_WT) + "/gate-exact"
        self.real, self.substitutes = f"{corpus}/fonts/reference.conf", HERE + "/ci-fonts.conf"
        self.tool = digest((of(HERE + "/exact.py") + "150").encode())[:12]
        S.STATE = self.state
        self.times, self.new = collections.Counter(), []

    @contextlib.contextmanager
    def timed(self, what):
        t = time.time()
        try:
            yield
        finally:
            self.times[what] += round(time.time() - t, 1)

    # -- parts that tests replace

    def build(self, wt):
        r = S.run("cargo", "build", "-q", "-j", str(self.jobs), "--profile", "fast", "-p", "quire-cli", cwd=wt)
        if r.returncode:
            raise Rejected("doesn't build\n" + r.stderr[-3000:])
        return wt + "/target/fast/quire-cli"

    def snapshot(self):
        """Word's side of the environment, with the hash of every font."""
        sys.path.insert(0, self.corpus + "/sweep")
        import environment

        for left in (2, 1, 0):  # Word may need a moment to let go of its template
            try:
                return environment.snapshot()
            except (subprocess.SubprocessError, ValueError) as e:
                if not left:
                    raise WrongEnvironment(f"can't read Word's side ({type(e).__name__})") from None
                time.sleep(5)

    @contextlib.contextmanager
    def turn(self):
        """This gate's turn with Word. Everything on that machine shares one lock."""
        with open(self.corpus + "/swarm/locks/word.0", "w") as f:
            with self.timed("waiting for Word"):
                fcntl.flock(f, fcntl.LOCK_EX)
            yield

    def export(self, folder):
        """Word's PDFs for the documents in a folder; the caller holds the lock."""
        b = os.path.basename(folder)
        r = S.run(HERE + "/word-render-remote.sh", "windows", folder, "", "120", env=dict(os.environ, POLL="1"))
        S.run("ssh", "-o", "LogLevel=ERROR", "windows", f"Remove-Item -Recurse -Force 'C:\\quire\\{b}'; schtasks /Delete /F /TN QuireRender-{b}")
        if r.returncode:
            raise WrongEnvironment((r.stderr or r.stdout)[-400:])

    def tests(self, wt):
        """{the names of failing tests with Word's fonts, and with the substitutes}; raises if they don't build."""
        # Shares the old gate's folder on the test machine.
        with open(self.corpus + "/swarm/locks/gate.0", "w") as f:
            fcntl.flock(f, fcntl.LOCK_EX)
            with contextlib.suppress(FileNotFoundError, subprocess.TimeoutExpired), open(self.corpus + "/swarm/test-host") as t:
                host, folder = t.read().strip().split(":")
                ssh = ("-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-o", "ServerAliveInterval=15")
                if S.run("rsync", "-a", "--delete", "--exclude=/target", "--exclude=.git", "-e", " ".join(("ssh", *ssh)), wt + "/", f"{host}:{folder}/src/").returncode == 0:
                    with open(HERE + "/gate-tests.sh") as x:
                        r = S.run("ssh", *ssh, host, f"bash -s {folder}", input=x.read(), timeout=2400)
                    if "GATE TESTS DONE" in r.stdout:
                        return self.failing(r.stdout)
        out = "".join(
            f"== {name}\n" + S.run("sh", "-c", f"exec 2>&1; cargo test -q -j {self.jobs} --no-fail-fast {what}", cwd=wt, env=dict(os.environ, FONTCONFIG_FILE=conf)).stdout
            for name, conf, what in (("real", self.real, "--workspace"), ("substitutes", self.substitutes, "-p quire-model -p quire-layout -p quire-formats"))
        )
        return self.failing(out)

    @staticmethod
    def failing(out):
        r = {}
        for part in re.split(r"^== ", out, flags=re.M)[1:]:
            name, text = part.split("\n", 1)
            if re.search(r"^error(\[E\d+\])?: (?!test failed|\d+ targets? failed|doctest failed)", text, re.M) or "test result:" not in text:
                raise Rejected("the tests don't build\n" + text[-3000:])
            r[name] = sorted(
                {x for l in re.findall(r"^failures:\n((?:    \S.*\n)+)", text, re.M) for x in l.split()}
                | {"crash of " + x for x in re.findall(r"process didn't exit successfully: `\S*/([\w-]+?)(?:-[0-9a-f]{16})?\b.*?\(signal", text)}
            )
        return r

    # -- environment

    def outside(self, snap):
        """The part of Word's side that has to stay as recorded. Office may download more fonts, but not change one."""
        fonts = snap["fonts_sha256_base64"]
        p = snap["printer"]
        return dict(
            word=snap["word"], windows=snap["windows"], locale=snap["locale"], interface=snap["ui"],
            normal_template=snap["normal_dotm_sha256"].lower(),
            printer=dict(device=p["device"].split(",")[0], driver=p["driver"], ticket=digest(p["ticket"].encode())),
            windows_fonts=digest(json.dumps({k: v for k, v in fonts.items() if not k.startswith("office")}, sort_keys=True).encode()),
        )  # fmt: skip

    def inside(self):
        """This side: Word's font files as Quire sees them, and the substitutes."""
        r = {}
        for name, conf in (("reference_fonts", self.real), ("substitute_fonts", self.substitutes)):
            out = S.run("fc-list", "--format", "%{file}\n", env=dict(os.environ, FONTCONFIG_FILE=conf)).stdout.split("\n")
            files = {f for f in out if f and (name == "substitute_fonts" or "microsoft" in f or f.startswith(self.corpus))}
            r[name] = dict(files=len(files), sha256=digest("".join(sorted(of(f) for f in files)).encode()))
        r["comparison"] = self.tool
        return r

    def environment(self, record=False):
        """Raises unless everything is as recorded: Word, Windows, printer, fonts on both sides, and all references."""
        path, full = HERE + "/environment.json", self.state + "/environment-full.json"
        with self.turn():
            snap = self.snapshot()
        now = dict(outside=self.outside(snap), inside=self.inside())
        if record:
            save(path, now)
            save(full, snap)
        was = load(path)
        if not was:
            raise WrongEnvironment("no recorded environment")
        bad = [f"{side}: {k} is {now[side][k]}, recorded {was[side].get(k)}" for side in now for k in now[side] if now[side][k] != was[side].get(k)]
        old, new = load(full, {}).get("fonts_sha256_base64", {}), snap["fonts_sha256_base64"]
        if lost := [k for k, v in old.items() if new.get(k) != v]:
            bad.append(f"{len(lost)} of Word's fonts changed or are gone")
        for d in ("lo", "web"):
            try:
                if not references.check(f"{self.corpus}/{d}", was["outside"]):
                    bad.append(f"no references in {d}")
            except references.Mixed as e:
                bad.append(f"{d}: {e}")
        try:
            references.check(self.repo + "/tests/compat", was["outside"])
        except references.Mixed as e:
            bad.append(f"tests/compat: {e}")
        if bad:
            raise WrongEnvironment("\n  ".join(["this isn't the recorded environment:", *bad]))
        self.env = digest(json.dumps(now["outside"], sort_keys=True).encode())[:16]
        return len(new) - len(old)

    # -- Word

    def word(self, docs, alone=()):
        """{document: Word's PDF, or None if Word can't open it}. Kept by content and environment."""
        store = f"{self.state}/word/{self.env}"
        os.makedirs(store, exist_ok=True)
        key = {d: of(d) for d in docs}
        have = lambda k: any(os.path.exists(f"{store}/{k}{e}") for e in (".pdf", ".failed"))
        todo = list({k: d for d, k in key.items() if not have(k)}.items())
        for i in range(0, len(todo), BATCH):
            with tempfile.TemporaryDirectory(prefix="gw-", dir=self.state) as t:
                for k, d in todo[i : i + BATCH]:
                    shutil.copyfile(d, f"{t}/{k}{os.path.splitext(d)[1]}")
                with open(t + "/word-render.alone", "w") as x:
                    x.writelines(k + os.path.splitext(d)[1] + "\n" for k, d in todo[i : i + BATCH] if d in alone)
                with self.turn(), self.timed("Word"):
                    self.export(t)
                    if self.outside(self.snapshot()) != load(HERE + "/environment.json")["outside"]:
                        raise WrongEnvironment("Word's side changed during the export")
                for k, _ in todo[i : i + BATCH]:
                    if os.path.exists(f"{t}/{k}.word.pdf"):
                        shutil.copyfile(f"{t}/{k}.word.pdf", f"{store}/{k}.new")
                        os.replace(f"{store}/{k}.new", f"{store}/{k}.pdf")
                    else:
                        open(f"{store}/{k}.failed", "w").close()
        return {d: f"{store}/{k}.pdf" if os.path.exists(f"{store}/{k}.pdf") else None for d, k in key.items()}

    # -- Quire

    def render(self, cli, docs, out, conf):
        """{name: PDF in `out`} for {name: document}; what fails is left out."""

        def some(l):
            lines = "".join(f"{docs[n]}\t{out}/{k}.pdf\n" for k, n in l)
            env = dict(os.environ, FONTCONFIG_FILE=conf)
            with contextlib.suppress(subprocess.TimeoutExpired):
                S.run(cli, "pdfs", "--accept", input=lines, timeout=60 + 5 * len(l), env=env)
            for k, n in l:
                if not os.path.exists(f"{out}/{k}.pdf"):  # one that crashes can take others along
                    with contextlib.suppress(subprocess.TimeoutExpired):
                        S.run(cli, "pdf", docs[n], f"{out}/{k}.pdf", "--accept", timeout=60, env=env)

        l = list(enumerate(docs))
        k = max(1, min(len(l), self.jobs * 8))
        with ThreadPoolExecutor(self.jobs) as e:
            list(e.map(some, [l[i::k] for i in range(k)]))
        return {n: f"{out}/{i}.pdf" for i, n in l if os.path.exists(f"{out}/{i}.pdf")}

    def compare(self, pairs):
        """{name: exact.py's result} for {name: (Word's PDF, Quire's)}."""
        if not pairs:
            return {}
        with tempfile.TemporaryDirectory(prefix="gx-", dir=self.state) as t:
            for i, (a, b) in enumerate(pairs.values()):
                os.symlink(a, f"{t}/{i}.word.pdf")
                os.symlink(b, f"{t}/{i}.q.pdf")
            r = S.run(HERE + "/exact.py", t, "--totals", "--json", t + "/r.json", "-j", str(self.jobs))
            d = load(t + "/r.json")
            if not d:
                raise RuntimeError("exact.py failed: " + r.stderr[-800:])
        return {n: self.brief(d["documents"][str(i)]) for i, n in enumerate(pairs)}

    @staticmethod
    def brief(r):
        if "error" in r:
            return dict(error=r["error"], exact=False, layout=False)
        kinds = collections.Counter()
        for c in r["causes"]:
            kinds[c["kind"]] += c["count"]
        keep = ("kind", "by", "count", "page", "where", "word", "quire")
        return dict(
            exact=r["exact"], layout=r["layout"], pages=r["pages"], glyphs=r["glyphs"], off=r["off"], kinds=kinds,
            moved=sum(r["distance"][1:]), objects=r["objects_inexact"],
            causes=[{k: c[k] for k in keep} for c in r["causes"][:2000]],
        )  # fmt: skip

    def measure(self, cli, items):
        """{id: (hash of Quire's PDF, result against Word)} for {id: (document, Word's PDF)}. Nothing is measured twice."""
        known = f"{self.state}/drawn/{of(cli)[:20]}.json"
        drawn, out = load(known, {}), {}
        key = {n: digest((of(d) + of(w)).encode())[:24] for n, (d, w) in items.items()}
        path = lambda n: f"{self.state}/compared/{self.tool}/{key[n][:2]}/{key[n]}-{drawn[key[n]][:20]}.json"
        todo = [n for n in items if key[n] not in drawn or not os.path.exists(path(n))]
        with tempfile.TemporaryDirectory(prefix="gq-", dir=self.state) as t:
            with self.timed("drawing"):
                got = self.render(cli, {n: items[n][0] for n in todo}, t, self.real)
            drawn |= {key[n]: of(got[n]) if n in got else "failed" for n in todo}
            for n in todo:
                if n not in got:
                    save(path(n), dict(error="Quire can't draw it", exact=False, layout=False))
            with self.timed("comparing"):
                new = self.compare({n: (items[n][1], got[n]) for n in todo if n in got and not os.path.exists(path(n))})
            for n, r in new.items():
                save(path(n), r)
        save(known, drawn)
        for n in items:
            out[n] = drawn[key[n]], load(path(n))
        return out

    # -- what is measured

    def documents(self):
        """Real documents and fixtures. Never the unseen set, the private folder or the held-back fifth."""
        r = {}
        skip = load(self.corpus + "/unusable.json", {})
        for d in ("lo", "web"):
            for f in sorted(os.listdir(f"{self.corpus}/{d}")):
                p = f"{self.corpus}/{d}/{f}"
                if f.lower().endswith((".docx", ".doc", ".odt")) and not S.hidden(f) and f"{d}/{f}" not in skip and os.path.exists(S.ref(p)):
                    r[f"{d}/{f}"] = p, S.ref(p)
        for p in sorted(glob.glob(self.repo + "/tests/compat/*.docx")):
            if os.path.exists(S.ref(p)):
                r["compat/" + os.path.basename(p)] = p, S.ref(p)
        return r

    def sets(self):
        """Stored cases: {set: {"rule", "done", "tags", "items"}}."""
        r = {}
        for p in sorted(glob.glob(self.state + "/cases/*/*/set.json")):
            d, x = os.path.dirname(p), load(p)
            n = os.path.relpath(d, self.state + "/cases")
            x["items"] = {f"case/{n}/{i}": (f"{d}/{i}.docx", f"{d}/{i}.word.pdf") for i in x["tags"]}
            x["tags"] = {f"case/{n}/{i}": t for i, t in x["tags"].items()}
            r[n] = x
        # Those of the changes accepted earlier in this group, which aren't stored yet.
        for n, rule, made in self.new:
            name = lambda i: f"case/{n}/{i.rsplit('/', 1)[1]}"
            r[n] = dict(rule=rule, done=True, items={name(i): v for i, v in made["items"].items()}, tags={name(i): v for i, v in made["tags"].items()})
        return r

    def store(self, name, rule, made, done):
        """Keeps cases for good: what is exact in them has to stay exact."""
        d = f"{self.state}/{name}" if name.startswith("pending/") else f"{self.state}/cases/{name}"
        t = d + ".new"
        shutil.rmtree(t, ignore_errors=True)
        os.makedirs(t)
        for n, (doc, pdf) in made["items"].items():
            i = n.rsplit("/", 1)[1]
            shutil.copyfile(doc, f"{t}/{i}.docx")
            shutil.copyfile(pdf, f"{t}/{i}.word.pdf")
        save(t + "/set.json", dict(rule=rule, done=done, tags={n.rsplit("/", 1)[1]: v for n, v in made["tags"].items()}))
        shutil.rmtree(d, ignore_errors=True)
        os.replace(t, d)

    def make(self, wt, name, seed, count, where):
        """A rule's cases with Word's PDFs."""
        key = [str(seed), str(count), self.env, of(f"{wt}/rules/{name}.py"), of(HERE + "/cases.py")]
        out = f"{self.state}/made/{digest(' '.join(key).encode())[:24]}"
        for d in () if os.path.exists(out + "/cases.json") else (out, out + ".again"):
            r = S.run(sys.executable, "-I", HERE + "/cases.py", f"{wt}/rules/{name}.py", str(seed), str(count), d, timeout=300)
            if r.returncode:
                raise Rejected(f"rules/{name}.py fails: " + r.stderr[-1500:])
        if os.path.isdir(out + ".again"):
            same = all(of(f) == of(f"{out}.again/{os.path.basename(f)}") for f in glob.glob(out + "/*"))
            shutil.rmtree(out + ".again")
            if not same:
                shutil.rmtree(out)
                raise Rejected(f"rules/{name}.py gives other cases for the same seed; use only the R it is given")
        return self.printed(load(out + "/cases.json"), out, where)

    def printed(self, cs, out, where):
        docs = {f"{where}/{i:03}": f"{out}/{i:03}.docx" for i in range(len(cs))}
        w = self.word(docs.values(), {d for d, c in zip(docs.values(), cs) if c.get("alone")})
        if bad := [n for n, d in docs.items() if not w[d]]:
            raise Rejected(f"Word can't open {len(bad)} of the {len(docs)} cases" + (f", first {bad[0]}" if where != "fresh" else ""))
        return dict(items={n: (d, w[d]) for n, d in docs.items()}, tags={n: c["tags"] for n, c in zip(docs, cs)})

    # -- decisions

    def confirmed(self, name, e, req, on=None):
        """Has someone else confirmed exactly this entry?"""
        h = entry_hash(name, e, on)
        return any(
            c["hash"] == h and c["by"] != req["agent"] and not (c.get("session") and c["session"] == req.get("session"))
            for c in rows(self.state + "/confirmations.jsonl")
        )

    def own(self, wt, name, m, was, cli, before, req, note):
        """Point 1: the rule on its own cases. Returns (problems, the cases)."""
        bad = valid(name, m)
        if bad:
            return bad, None
        made = self.make(wt, name, m["seed"], m["cases"], "own")
        new = {n: r for n, (_, r) in self.measure(cli, made["items"]).items()}
        left, stray = tally(m, new, made["tags"])
        if stray:
            n = sum(d["count"] for ds in stray.values() for d in ds)
            bad.append(f"{name}: {n} differences in {len(stray)} of its {m['cases']} own cases are neither fixed nor listed:")
            bad += [f"  case {k.rsplit('/', 1)[1]}: {first(ds)}" for k, ds in list(stray.items())[:8]]
        glyphs = sum(r.get("glyphs", 0) for r in new.values())
        if sum(v[0] for v in left.values()) > SHARE * glyphs:
            bad.append(f"{name}: its leftovers are {sum(v[0] for v in left.values())} differences in {glyphs} glyphs, more than {SHARE:.0%}. That is a missing rule, not a leftover")
        same = was and was.get("done") and all(was.get(k) == m.get(k) for k in ("seed", "cases")) and self.same_generator(wt, name)
        old = {l["id"]: l for l in was["leftovers"]} if same else {}
        with open(wt + "/TODO.md") as f:
            todo = f.read()
        with open(f"{wt}/rules/{name}.py", "rb") as f:
            on = basis(m, f.read())
        if was and was.get("done") and not same:
            note(f"{name} is measured on other cases than before; its stored ones still count")
        for l in m["leftovers"]:
            i, (n, cs) = l["id"], left.get(l["id"], (0, set()))
            if n > l["differences"] or len(cs) > l["cases"]:
                bad.append(f"{name}/{i} grew: {n} differences in {len(cs)} cases, listed {l['differences']} in {l['cases']}")
            if i in old and (l["differences"] > old[i]["differences"] or l["cases"] > old[i]["cases"]):
                bad.append(f"{name}/{i}: the list may only shrink; it was {old[i]['differences']} in {old[i]['cases']} cases")
            if n and (missing := [t for t in l["tests"] if f"own/{t:03}" not in cs]):
                bad.append(f"{name}/{i}: test cases {missing} don't show it")
            if i not in todo:
                bad.append(f"{name}/{i} isn't in TODO.md")
            known = i in old and entry_hash(name, l) == entry_hash(name, old[i])
            if not known and not self.confirmed(name, l, req, on):
                bad.append(f"{name}/{i} isn't confirmed by someone else yet (gate.py confirm)")
            if n:
                note(f"left over: {name}/{i} ({l['cause']}), {n} differences in {len(cs)} of {m['cases']} own cases")
        if old and sum(l["differences"] for l in m["leftovers"]) > sum(l["differences"] for l in old.values()):
            bad.append(f"{name}: a new leftover can only take over part of a listed one; the total grew")
        if not (was or {}).get("done"):
            base = self.measure(before, made["items"])
            seen = {k for _, r in base.values() for k in r.get("kinds", ())}
            if vain := [k for k in m["fixes"] if k not in seen]:
                bad.append(f"{name}: its cases don't show {', '.join(vain)} without the change, so they don't test it")
        made |= dict(left={i: (v[0], len(v[1])) for i, v in left.items()}, results=new)
        return bad, made

    def same_generator(self, wt, name):
        r = S.run("git", "show", f"{self.at_base}:rules/{name}.py", cwd=wt)
        with open(f"{wt}/rules/{name}.py") as f:
            return r.returncode == 0 and r.stdout == f.read()

    def fresh(self, wt, name, m, made, cli):
        """Point 2: the rule on cases nobody has seen, and on every fresh set it ever failed. Says only how many failed."""
        g, log = of(f"{wt}/rules/{name}.py"), self.state + "/fresh.jsonl"
        n = min(max(m["cases"], FRESH[0]), FRESH[1])
        old = [x["seed"] for x in rows(log) if x["rule"] == name and x["generator"] == g and not x["ok"]]
        bad, sets = [], []
        if earlier := sum(x["rule"] == name and x["generator"] != g and not x["ok"] for x in rows(log)):
            append(self.state + "/notes.jsonl", dict(t=time.time(), rule=name, note=f"failed on fresh cases {earlier} times before its generator changed"))
        for seed in dict.fromkeys([*old, secrets.token_hex(8)]):
            x = self.make(wt, name, seed, n, "fresh")
            res = {k: r for k, (_, r) in self.measure(cli, x["items"]).items()}
            left, stray = tally(m, res, x["tags"])
            grown = [l["id"] for l in m["leftovers"] if fisher(made["left"].get(l["id"], (0, 0))[1], m["cases"], len(left[l["id"]][1]), n) < CHANCE]
            if stray:
                bad.append(f"{name} fails on {len(stray)} of {n} fresh cases")
            if grown:
                bad.append(f"{name}: more common in fresh cases than listed: {', '.join(grown)}")
            if seed not in old:
                append(log, dict(t=time.time(), rule=name, generator=g, seed=seed, ok=not (stray or grown), failed=sorted(stray), left={i: [v[0], len(v[1])] for i, v in left.items()}))
            sets.append((f"fresh-{seed}", x | dict(results=res)))
        return bad, sets

    def losses(self, a, b, fixes):
        """Point 4: {document: why its loss needs an explanation}."""
        r = {}
        for n in a:
            x, y = a[n][1], b[n][1]
            if a[n][0] == b[n][0] or "error" in x:
                continue
            why = []
            if "error" in y:
                why.append("Quire can't draw it any more")
            else:
                if x["pages"][0] == x["pages"][1] != y["pages"][1]:
                    why.append(f"its page count was right ({x['pages'][0]}) and is now {y['pages'][1]}")
                if more := [f"{k} {x['kinds'].get(k, 0)} > {y['kinds'][k]}" for k in fixes if y["kinds"].get(k, 0) > x["kinds"].get(k, 0)]:
                    why.append("more of what the rule fixes: " + ", ".join(more))
                if y["off"] > x["off"] * WORSE[0] + WORSE[1]:
                    why.append(f"its distance from Word grew from {x['off']:.0f} to {y['off']:.0f} pt")
            if why:
                r[n] = "; ".join(why)
        return r

    def explained(self, wt, lost, new, fixes, cli, before, req):
        """Checks the explanations given for lost documents. Returns (problems, their cases)."""
        bad, keep, given = [], [], collections.defaultdict(list)
        for x in req["explain"]:
            i, d = x.split("=", 1)
            given[i] += [n for n in lost if d in (n, n.split("/", 1)[1], os.path.splitext(n.split("/", 1)[1])[0])]
        entries = {e["id"]: e for e in load(wt + "/rules/explained.json", [])}
        with open(wt + "/TODO.md") as f:
            todo = f.read()
        done = set()
        for i, docs in given.items():
            e, wrong = entries.get(i), []
            if not docs:
                continue
            if not e or any(k not in e for k in ("error", "why", "case")):
                bad.append(f"{i} isn't in rules/explained.json with `error`, `why` and `case`")
                continue
            with tempfile.TemporaryDirectory(prefix="ge-", dir=self.state) as t:
                cases.write([e["case"]], t)
                made = self.printed(load(t + "/cases.json"), t, "explained")
                x, y = (self.measure(c, made["items"])["explained/000"][1] for c in (before, cli))
                if "error" in y or not any(x.get("kinds", {}).get(k, 0) > 0 and not y["kinds"].get(k) for k in fixes):
                    wrong.append("its case doesn't show that the change is right")
                if e["error"] in fixes or not y.get("kinds", {}).get(e["error"]):
                    wrong.append(f"its case doesn't show the other error ({e['error']})")
                if other := [n for n in docs if not new[n][1].get("kinds", {}).get(e["error"])]:
                    wrong.append(f"{', '.join(other)} doesn't have that error")
                if i not in todo:
                    wrong.append("it isn't in TODO.md")
                if not self.confirmed("explained", e, req):
                    wrong.append("nobody else has confirmed it yet (gate.py confirm)")
                if wrong:
                    bad += [f"{i}: {w}" for w in wrong]
                    continue
                self.store(f"pending/{i}", i, made, False)
            keep.append(i)
            done |= set(docs)
        left = {n: w for n, w in lost.items() if n not in done}
        if left:
            bad.append(f"{len(left)} documents get worse in a way that needs an explanation:")
            bad += [f"  {n}: {w}" for n, w in list(left.items())[:20]]
        return bad, keep

    def same_drawing(self, cli, before, items):
        """Ids whose PDFs differ and also look different."""
        with tempfile.TemporaryDirectory(prefix="gs-", dir=self.state) as t:
            os.makedirs(t + "/a"), os.makedirs(t + "/b")
            a, b = (self.render(c, {n: d for n, (d, _) in items.items()}, f"{t}/{s}", self.real) for c, s in ((before, "a"), (cli, "b")))
            r = self.compare({n: (a[n], b[n]) for n in items if n in a and n in b})
        return [n for n in items if (n in a) != (n in b) or n in r and not r[n]["exact"]]

    def saved(self, cli, before, items):
        """Documents that look different after saving and reopening, and didn't before the change."""

        def bad(c, docs):
            with tempfile.TemporaryDirectory(prefix="gr-", dir=self.state) as t:
                os.makedirs(t + "/a"), os.makedirs(t + "/b")
                copy = {}

                def convert(x):
                    i, n = x
                    e = os.path.splitext(docs[n])[1].lower()
                    out = f"{t}/{i}{'.docx' if e == '.doc' else e}"
                    with contextlib.suppress(subprocess.TimeoutExpired):
                        S.run(c, "convert", docs[n], out, timeout=60)
                    if os.path.exists(out):
                        copy[n] = out

                with ThreadPoolExecutor(self.jobs) as ex:
                    list(ex.map(convert, enumerate(docs)))
                x, y = self.render(c, docs, t + "/a", self.real), self.render(c, copy, t + "/b", self.real)
                r = self.compare({n: (x[n], y[n]) for n in docs if n in x and n in y and of(x[n]) != of(y[n])})
                return [n for n in docs if n in x and (n not in y or n in r and not r[n]["exact"])]

        worse = bad(cli, {n: d for n, (d, _) in items.items()})
        return [n for n in worse if n not in bad(before, {n: items[n][0] for n in worse})] if worse else []

    def same_layout(self, cli, items):
        """Documents laid out differently when Word's fonts are replaced by the substitutes."""
        with tempfile.TemporaryDirectory(prefix="gf-", dir=self.state) as t:
            os.makedirs(t + "/a"), os.makedirs(t + "/b")
            a, b = (self.render(cli, {n: d for n, (d, _) in items.items()}, f"{t}/{s}", c) for c, s in ((self.real, "a"), (self.substitutes, "b")))
            r = self.compare({n: (a[n], b[n]) for n in items if n in a and n in b})
        return [n for n in items if n not in r or "error" in r[n] or r[n]["moved"] or r[n]["kinds"].get("missing glyph") or r[n]["kinds"].get("extra glyph") or r[n]["pages"][0] != r[n]["pages"][1]]

    def judge(self, req, wt, cli, before, exact):
        """Points 1 to 5, without the tests. Returns (report, what to keep if it merges) or raises Rejected."""
        out, bad = [], []
        note = out.append
        git = lambda *a: S.run("git", *a, cwd=wt).stdout
        files = git("diff", "--name-only", self.at_base, "HEAD").split()
        touched = {m[1] for f in files if (m := re.match(r"rules/(\w+)\.(json|py)$", f)) and m[1] != "explained"}
        names = sorted(touched | set(req["rules"]))
        rules, was = {}, {}
        for p in glob.glob(wt + "/rules/*.json"):
            n = os.path.basename(p)[:-5]
            if n != "explained":
                rules[n] = load(p)
                old = S.run("git", "show", f"{self.at_base}:rules/{n}.json", cwd=wt)
                was[n] = json.loads(old.stdout) if old.returncode == 0 else None
        if gone := [f for f in git("ls-tree", "--name-only", self.at_base, "rules/").split() if f.endswith((".json", ".py")) and not os.path.exists(f"{wt}/{f}")]:
            raise Rejected("rules can't be removed: " + " ".join(gone))
        if missing := [n for n in names if n not in rules or not os.path.exists(f"{wt}/rules/{n}.py")]:
            raise Rejected(f"no rules/{missing[0]}.py and .json")
        for n in names:
            if (was[n] or {}).get("done") and not rules[n].get("done"):
                bad.append(f"{n}: a finished rule stays finished")
            if (was[n] or {}).get("done") and set(was[n]["fixes"]) - set(rules[n]["fixes"]):
                bad.append(f"{n}: `fixes` may only grow")

        # Before and after, everywhere.
        docs, sets = self.documents(), self.sets()
        kept = {k: v for s in sets.values() for k, v in s["items"].items()}
        a, b = self.measure(before, docs | kept), self.measure(cli, docs | kept)
        changed = [n for n in a if a[n][0] != b[n][0]]
        # A new rule the branch only plans doesn't have to hold yet.
        planned = {n for n in touched if not rules[n].get("done") and n not in req["rules"] and not (was[n] or {}).get("done")}
        names = [n for n in names if n not in planned]
        if changed and not names:
            if seen := self.same_drawing(cli, before, {n: (docs | kept)[n] for n in changed}):
                raise Rejected(f"changes how {len(seen)} of {len(a)} documents and cases are drawn, so it has to name a rule (--rule)")
            note(f"{len(changed)} files are written differently and look the same")

        # Point 3.
        lost = [n for n in a for k in ("exact", "layout") if (a[n][1][k] or k in exact.get(n, ())) and not b[n][1][k]]
        if lost := list(dict.fromkeys(lost)):
            bad.append(f"{len(lost)} documents or cases stop being exact: " + " ".join(lost[:12]))

        # Points 1 and 2, and leftovers wherever they were ever measured.
        store = []
        for s, x in sets.items():
            n = x["rule"]
            if not x["done"] or n not in rules:
                continue
            m = rules[n]
            if any(k in changed for k in x["items"]) and n not in names:
                names.append(n)
            (p, _), (q, stray) = (tally(m, {k: r[k][1] for k in x["items"]}, x["tags"]) for r in (a, b))
            if stray:
                bad.append(f"{n}: differences that aren't listed, in {len(stray)} of its stored cases")
            bad += [f"{n}/{i} grew in stored cases: {p[i][0]} > {q[i][0]} differences" for i in list(q) if q[i][0] > p[i][0]]
        fixes = {k for n in names for k in rules[n]["fixes"]}
        mine = {}
        for n in names:
            with self.timed("own cases"):
                wrong, made = self.own(wt, n, rules[n], was[n], cli, before, req, note)
            bad += wrong
            mine[n] = made

        # Point 4.
        real = {n: v for n, v in b.items() if n in docs}
        lost = self.losses({n: a[n] for n in docs}, real, fixes)
        wrong, explained = self.explained(wt, lost, real, fixes, cli, before, req)
        bad += wrong
        x = [(a[n][1], b[n][1]) for n in docs if a[n][0] != b[n][0] and "error" not in a[n][1] and "error" not in b[n][1]]
        down = [n for n in docs if n in changed and b[n][1].get("off", 0) > a[n][1].get("off", 0) + 0.5]
        note(f"changed {sum(n in docs for n in changed)} of {len(docs)} documents and {sum(n in kept for n in changed)} of {len(kept)} stored cases; distance from Word {sum(p['off'] for p, _ in x):.0f} > {sum(q['off'] for _, q in x):.0f} pt; "
             f"further away {len(down)}, needing an explanation {len(lost)}")  # fmt: skip
        out += [f"  further: {n} {a[n][1]['off']:.1f} > {b[n][1]['off']:.1f} pt" for n in sorted(down, key=lambda n: a[n][1]["off"] - b[n][1]["off"])[:12]]
        for k in sorted(fixes):
            note(f"{k}: {sum(p['kinds'].get(k, 0) for p, _ in x)} > {sum(q['kinds'].get(k, 0) for _, q in x)} in the changed documents")

        # Point 5, but for the tests.
        every = docs | kept
        some = changed[:: max(1, len(changed) // SAVED[0])] + [n for n in list(every)[:: max(1, len(every) // SAVED[1])]]
        with self.timed("saving"):
            if worse := self.saved(cli, before, {n: every[n] for n in dict.fromkeys(some)}):
                bad.append("saving and reopening now changes: " + " ".join(worse[:8]))
        with self.timed("fonts"):
            plain = {n: v for n, v in docs.items() if n.startswith("compat/")} | {n: v for n, v in kept.items() if n.startswith("case/plain_text/")}
            if differ := self.same_layout(cli, plain):
                t = f"{len(differ)} of {len(plain)} fixtures and plain-text cases are laid out differently with substitute fonts"
                bad.append(t) if self.fonts == "block" else note(t + " (doesn't block yet)")
        if bad:
            raise Rejected("\n".join(bad + out))
        for n in names:  # last, since it costs Word's time and a seed
            wrong, x = self.fresh(wt, n, rules[n], mine[n], cli)
            if wrong:
                raise Rejected("\n".join(wrong + out))
            key = digest((of(f"{wt}/rules/{n}.py") + str(rules[n]["seed"]) + str(rules[n]["cases"])).encode())[:8]
            store += [(f"{n}/own-{key}", n, mine[n])] + [(f"{n}/{s}", n, y) for s, y in x]
            note(f"{n}: right in {len(mine[n]['items'])} own and {sum(len(y['items']) for _, y in x)} fresh cases")
        results = {n: r for n, (_, r) in b.items()}
        for s, _, x in store:
            results |= {f"case/{s}/{i.rsplit('/', 1)[1]}": r for i, r in x["results"].items()}
        return "\n".join(out), dict(names=names, rules=rules, own=mine, store=store, explained=explained, results=results)

    def write_back(self, wt, k):
        """The lists in the repo say what the gate measured: smaller numbers, and nothing that is gone."""
        paths = []
        for n in k["names"]:
            m, left = k["rules"][n], k["own"][n]["left"]
            new = [l | dict(differences=left[l["id"]][0], cases=left[l["id"]][1]) for l in m["leftovers"] if l["id"] in left]
            if new != m["leftovers"] or not m.get("done"):
                save(f"{wt}/rules/{n}.json", m | dict(done=True, leftovers=new))
                paths.append(f"rules/{n}.json")
        if paths:
            S.run("git", "add", *paths, cwd=wt)
            S.run("git", "commit", "-q", "--amend", "--no-edit", cwd=wt)

    def keep(self, k, exact):
        for name, rule, made in k["store"]:
            self.store(name, rule, made, True)
        for i in k["explained"]:
            os.makedirs(self.state + "/cases/explained", exist_ok=True)
            shutil.rmtree(f"{self.state}/cases/explained/{i}", ignore_errors=True)
            os.replace(f"{self.state}/pending/{i}", f"{self.state}/cases/explained/{i}")
        save(self.state + "/exact.json", self.grown(exact, k["results"]))

    @staticmethod
    def grown(exact, results):
        """The exact set with what is exact now; nothing ever leaves it."""
        exact = dict(exact)
        for n, r in results.items():
            if now := [x for x in ("layout", "exact") if r[x]]:
                exact[n] = sorted({*exact.get(n, ()), *now})
        return exact

    # -- the queue

    def checkout(self, rev):
        if not os.path.isdir(self.wt):
            r = S.run("git", "worktree", "add", "--detach", self.wt, self.branch, cwd=self.repo)
            if r.returncode:
                sys.exit(r.stderr)
        git = lambda *a: S.run("git", *a, cwd=self.wt)
        git("merge", "--abort")
        if git("checkout", "-q", "-f", "--detach", rev).returncode:
            raise RuntimeError(f"can't check out {rev}")
        git("clean", "-fdq", "-e", "target")
        return git("rev-parse", "HEAD").stdout.strip()

    def run(self, most=8):
        """Judges every waiting change on top of the accepted ones before it, tests them together, and merges."""
        S.trim(self.wt)
        self.new = []
        start = self.checkout(self.branch)
        base = load(self.state + "/baseline.json", {})
        if base.get("commit") != start:
            raise WrongEnvironment("the baseline isn't the tip of the integration branch; the coordinator has to run gate.py baseline")
        with self.timed("environment"):
            self.environment()
        exact, before, kept, tried = load(self.state + "/exact.json", {}), self.state + "/base-cli", [], set()

        def tell(k, ok, why):
            rec = k["rec"] | dict(ok=ok, why=why.splitlines()[0], secs=round(time.time() - k["rec"]["t"], 1), times=k.get("times", {}))
            S.record(rec)
            append(self.state + "/reports.jsonl", rec | dict(report=why))
            S.answer(k["ticket"], ok, why)

        with tempfile.TemporaryDirectory(dir=self.state) as d:
            while len(kept) < most:
                ticket, q = next(((t, q) for t, q in S.waiting() if t not in tried), (None, None))
                if not ticket:
                    break
                tried.add(ticket)
                k = dict(ticket=ticket, q=q, rec=dict(t=time.time(), wait=round(time.time() - q["t"], 1), agent=q["agent"], commit=q["commit"][:9], msg=q["m"], rules=q["rules"]))
                self.times = collections.Counter()
                try:
                    self.at_base = self.checkout(kept[-1]["rev"] if kept else start)
                    r = S.run("git", "merge", "-q", "--no-ff", "-m", q["m"], q["commit"], cwd=self.wt)
                    if r.returncode:
                        if kept:
                            continue
                        raise Rejected("merge conflict: merge the integration branch, resolve, submit again")
                    with self.timed("building"):
                        k["cli"] = shutil.copy2(self.build(self.wt), f"{d}/{len(tried)}")
                    k["report"], k["found"] = self.judge(q, self.wt, k["cli"], before, exact)
                    self.write_back(self.wt, k["found"])
                except Rejected as e:
                    k["times"] = dict(self.times)
                    tell(k, False, str(e))
                    continue
                except WrongEnvironment:
                    raise
                k["times"] = dict(self.times)
                k["rev"], before = S.run("git", "rev-parse", "HEAD", cwd=self.wt).stdout.strip(), k["cli"]
                # Later changes in this group are judged against these.
                exact = self.grown(exact, k["found"]["results"])
                self.new += k["found"]["store"]
                kept.append(k)

            known = load(self.state + "/failing-tests.json", {})

            def newly(k):
                self.checkout(k["rev"])
                S.combine_tests(self.wt)
                t = time.time()
                try:
                    k["failing"] = self.tests(self.wt)
                except Rejected as e:
                    return str(e)
                finally:
                    k["times"]["tests"] = round(time.time() - t, 1)
                new = [f"{x} ({w} fonts)" for w, l in k["failing"].items() for x in l if x not in known.get(w, [])]
                return "tests fail: " + " ".join(new[:20]) if new else ""

            if kept and (last := newly(kept[-1])):
                for i, k in enumerate(kept):  # the first version whose tests fail
                    if log := last if i == len(kept) - 1 else newly(k):
                        tell(k, False, log)
                        kept = kept[:i]
                        break
            if kept:
                k = kept[-1]
                if S.run("git", "update-ref", f"refs/heads/{self.branch}", k["rev"], start, cwd=self.wt).returncode:
                    raise RuntimeError(f"could not move {self.branch}")
                shutil.copy2(k["cli"], self.state + "/base-cli")
                save(self.state + "/baseline.json", dict(commit=k["rev"]))
                save(self.state + "/failing-tests.json", {w: [x for x in l if x in known.get(w, [])] for w, l in k["failing"].items()} if "failing" in k else known)
                for k in kept:
                    self.keep(k["found"], load(self.state + "/exact.json", {}))
                    tell(k, True, k["report"])

    # -- commands

    def submit(self, a):
        wt, git = self.repo, lambda *x: S.run("git", *x, cwd=self.repo).stdout
        if git("status", "--porcelain").strip():
            sys.exit("REJECTED: commit or remove your changes first")
        head = git("rev-parse", "HEAD").strip()
        req = dict(agent=a.agent or os.path.basename(wt), session=os.environ.get("OPENCODE_SESSION_ID"), commit=head, m=a.m, rules=a.rule, explain=a.explain, t=time.time())
        files = git("diff", "--name-only", f"{self.branch}...{head}").split()
        no = None
        if not files:
            no = "nothing to merge"
        elif stray := [f for f in files if not ALLOWED.match(f) or MANIFEST.search(f)]:
            no = "touches files a change may not touch: " + " ".join(stray[:10])
        elif S.run("git", "diff", "--quiet", self.branch, head, "--", "tools", "tests/compat", cwd=wt).returncode:
            no = f"your tools or fixtures are out of date: merge {self.branch}"
        elif any("=" not in x for x in a.explain):
            no = "--explain needs ID=DOCUMENT"
        elif a.rule and any("/src/" in f for f in files) and not any(re.match(r"crates/[^/]+/tests/\w+\.rs$", f) for f in files):
            no = "no regression test in crates/<crate>/tests/"
        if no:
            S.record(dict(t=req["t"], agent=req["agent"], commit=head[:9], msg=a.m, ok=False, why=no))
            print("REJECTED:", no)
            return 1

        def check(me):
            p = f"{self.state}/results/{me}"
            if (r := load(p)) is not None:
                os.unlink(p)
                print("MERGED:" if r["ok"] else "REJECTED:", r["why"])
                raise SystemExit(0 if r["ok"] else 1)

        with S.queue(check, req) as me:
            while True:
                check(me)
                try:
                    self.run()
                except WrongEnvironment as e:
                    print("REFUSED:", e)
                    return 2

    def baseline(self):
        with S.lock("gate"):
            commit = self.at_base = self.checkout(self.branch)
            self.environment()
            shutil.copy2(self.build(self.wt), self.state + "/base-cli")
            exact, r = load(self.state + "/exact.json", {}), self.measure(self.state + "/base-cli", self.documents() | {k: v for s in self.sets().values() for k, v in s["items"].items()})
            if lost := [n for n, l in exact.items() if n in r and any(not r[n][1][x] for x in l)]:
                sys.exit(f"{len(lost)} that were exact aren't any more, first {lost[0]}; the baseline stays")
            S.combine_tests(self.wt)
            save(self.state + "/failing-tests.json", self.tests(self.wt))
            save(self.state + "/exact.json", self.grown(exact, {n: v for n, (_, v) in r.items()}))
            save(self.state + "/baseline.json", dict(commit=commit))
        self.status()

    def watch(self, name):
        with S.lock("gate"):
            self.at_base = self.checkout(self.branch)
            self.environment()
            m = load(f"{self.wt}/rules/{name}.json")
            self.store(f"{name}/watched", name, self.make(self.wt, name, m["seed"], m["cases"], "own"), False)
        print(f"stored {m['cases']} cases; run gate.py baseline to add the exact ones to the exact set")

    def rule(self, name, write):
        self.environment()
        cli, path = self.build(self.repo), f"{self.repo}/rules/{name}.json"
        m = load(path)
        if not m:
            sys.exit(f"no {path}")
        made = self.make(self.repo, name, m["seed"], m["cases"], "own")
        left, stray = tally(m, {n: r for n, (_, r) in self.measure(cli, made["items"]).items()}, made["tags"])
        kinds = collections.Counter()
        for ds in stray.values():
            kinds.update({(d["kind"], d.get("by")): d["count"] for d in ds})
        print(f"{m['cases']} cases, {len(stray)} with differences that aren't listed")
        for (k, by), c in kinds.most_common(20):
            print(f"  {c:6} {k}{f' by {by} pt' if by else ''}")
        for n, ds in list(stray.items())[:10]:
            print(f"  case {n[4:]} {made['tags'][n]}: {first(ds)}\n     {made['items'][n][0]}")
        for l in m["leftovers"]:
            n, cs = left.get(l["id"], (0, set()))
            print(f"  {l['id']}: {n} differences in {len(cs)} cases, listed {l['differences']} in {l['cases']}; seen in cases {sorted(int(c[4:]) for c in cs)[:12]}")
            l.update(differences=n, cases=len(cs))
        if write:
            save(path, m)
        for w in valid(name, m):
            print(" ", w)

    def confirm(self, branch, what, by):
        """`what`: RULE/LEFTOVER, or the ID of an explained loss."""
        name, _, i = what.rpartition("/")
        path = f"rules/{name or 'explained'}.json"
        r = S.run("git", "show", f"{branch}:{path}", cwd=self.repo)
        if r.returncode:
            sys.exit(f"no {path} on {branch}")
        d = json.loads(r.stdout)
        e = next((e for e in (d["leftovers"] if name else d) if e["id"] == i), None)
        if not e:
            sys.exit(f"no {i} in {path} on {branch}")
        if by == branch or os.path.basename(self.repo) == branch:
            sys.exit("the author can't confirm their own entry; confirm from another worktree")
        on = basis(d, S.run("git", "show", f"{branch}:rules/{name}.py", cwd=self.repo).stdout.encode()) if name else None
        append(self.state + "/confirmations.jsonl", dict(t=time.time(), by=by, session=os.environ.get("OPENCODE_SESSION_ID"), branch=branch, what=what, hash=entry_hash(name or "explained", e, on)))
        print(json.dumps(e, indent=1)[:3000], f"\nconfirmed by {by}. Any change to it but the counts, or to the rule's cases, needs a new confirmation.")

    def status(self):
        exact, base = load(self.state + "/exact.json", {}), load(self.state + "/baseline.json", {})
        n, sets = len(self.documents()), self.sets()
        print(f"{self.branch} at {base.get('commit', 'no baseline')[:9]}; substitute fonts: {self.fonts}")
        for t, f, m in (("documents", lambda k: k[:5] != "case/", n), ("cases", lambda k: k[:5] == "case/", sum(len(s["items"]) for s in sets.values()))):
            l = [v for k, v in exact.items() if f(k)]
            print(f"exact {t}: {sum('exact' in v for v in l)} of {m}, layout only {sum('exact' not in v for v in l)}")
        print("tests known to fail:", {k: len(v) for k, v in load(self.state + "/failing-tests.json", {}).items()})
        for p in sorted(glob.glob(self.repo + "/rules/*.json")):
            if (m := load(p)) and isinstance(m, dict) and "leftovers" in m:
                print(f"rule {os.path.basename(p)[:-5]}: {'done' if m.get('done') else 'planned'}", *(f"\n  {l['id']} ({l['cause']}): {l['differences']} in {l['cases']} cases" for l in m["leftovers"]))
        for r in rows(self.state + "/notes.jsonl")[-4:]:
            print(f"look at {r['rule']}: {r['note']}")
        for r in rows(self.state + "/gate.jsonl")[-8:]:
            print(f"{'merged  ' if r['ok'] else 'rejected'} {r['agent']} {r['commit']} {r.get('secs', 0):.0f} s: {r['why'][:120]}")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sp = p.add_subparsers(dest="cmd", required=True)
    x = sp.add_parser("submit")
    x.add_argument("-m", required=True)
    x.add_argument("--rule", action="append", default=[])
    x.add_argument("--explain", action="append", default=[])
    x.add_argument("--agent", help=argparse.SUPPRESS)
    x = sp.add_parser("rule")
    x.add_argument("name"), x.add_argument("--write", action="store_true")
    x = sp.add_parser("confirm")
    x.add_argument("branch"), x.add_argument("what"), x.add_argument("--by", required=True)
    sp.add_parser("environment").add_argument("--record", action="store_true")
    sp.add_parser("watch").add_argument("name")
    x = sp.add_parser("set")
    x.add_argument("key", choices=("branch", "jobs", "fonts", "worktree")), x.add_argument("value")
    sp.add_parser("baseline"), sp.add_parser("status")
    a = p.parse_args()
    g = Gate()
    try:
        if a.cmd == "submit":
            sys.exit(g.submit(a))
        elif a.cmd == "rule":
            g.rule(a.name, a.write)
        elif a.cmd == "confirm":
            g.confirm(a.branch, a.what, a.by)
        elif a.cmd == "environment":
            more = g.environment(a.record)
            print("as recorded" + f"; Office has downloaded {more} more fonts since" * bool(more))
        elif a.cmd == "watch":
            g.watch(a.name)
        elif a.cmd == "set":
            if a.key == "fonts" and a.value not in ("report", "block"):
                sys.exit("fonts: report or block")
            save(g.state + "/settings.json", load(g.state + "/settings.json", {}) | {a.key: a.value})
        else:
            getattr(g, a.cmd)()
    except WrongEnvironment as e:
        sys.exit(f"REFUSED: {e}")
    except Rejected as e:
        sys.exit(f"REJECTED: {e}")


if __name__ == "__main__":
    main()

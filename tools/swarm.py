#!/usr/bin/env python3
"""Parallel Word-compatibility work: score documents against Word, probe Word, gate fixes.

  swarm.py score [FILE|NAME...]   build this worktree, score documents (default: the visible corpus)
  swarm.py look NAME [PAGE]       side-by-side PNG (Word | Quire | differences) + words that differ
  swarm.py word FILE...           render probe documents with real Word -> FILE.word.pdf (batched, cached)
  swarm.py submit -m MSG          commit this worktree, gate it on the whole corpus, merge or reject
  swarm.py baseline               score the integration branch and store the result
  swarm.py summary                totals for the stored baseline
  swarm.py next AGENT             diagnosis: hand out the next failing document with its evidence
  swarm.py report AGENT ...       diagnosis: record its cause (an existing --rule ID, a new one, or unknown)
  swarm.py task AGENT             fixing: hand out the most valuable open rule, move to the latest integration branch
  swarm.py skip AGENT --why WHY   fixing: give the rule up
  swarm.py rules [FEATURE]        rules found so far, by how much they explain

Error is the share of a document's ink that is missing, extra, misplaced or the wrong colour, in
percent. Words both PDFs place within 2pt count as matching, whatever font draws them. OK is <= 3%.
"""

import argparse, collections, contextlib, fcntl, glob, hashlib, html, json, os, re, shutil
import subprocess, sys, tempfile, time, unicodedata
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter

CORPUS = os.environ.get(
    "QUIRE_CORPUS", os.path.expanduser("~/dev/projects/quire-corpus")
)
STATE = CORPUS + "/swarm"
BRANCH = "swarm/main"
GATE_WT = os.path.expanduser("~/dev/projects/quire-swarm/gate")
DPI, PAGES, OK = 60, 40, 3.0
VERSION = "1"  # bump when scoring changes: invalidates cached scores
WORKERS = os.cpu_count() or 8


def run(*a, **k):
    return subprocess.run(a, capture_output=True, text=True, **k)


@contextlib.contextmanager
def lock(name, slots=1):
    """Holds one of `slots` machine-wide locks."""
    os.makedirs(STATE + "/locks", exist_ok=True)
    fs = [open(f"{STATE}/locks/{name}.{i}", "w") for i in range(slots)]
    while True:
        for f in fs:
            try:
                fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
                yield
                return
            except BlockingIOError:
                pass
        time.sleep(0.5)


def sha(p):
    with open(p, "rb") as f:
        return hashlib.sha1(f.read()).hexdigest()


def ref(doc):
    return os.path.splitext(doc)[0] + ".word.pdf"


def corpus():
    return sorted(
        d + "/" + f
        for d in ("flat", "lo")
        for f in os.listdir(f"{CORPUS}/{d}")
        if f.lower().endswith((".docx", ".doc", ".odt"))
        and os.path.exists(ref(f"{CORPUS}/{d}/{f}"))
    )


def hidden(name):
    """A fixed fifth of the corpus agents are never told about: catches overfitting."""
    # Numbered copies and variants of one document land on the same side.
    stem = re.sub(r"[\d_\W]+", "", os.path.splitext(os.path.basename(name))[0].lower())
    return int(hashlib.sha1(stem.encode()).hexdigest(), 16) % 5 == 0


def resolve(n):
    if os.path.exists(n):
        return os.path.abspath(n)
    hits = [f for f in corpus() if n in f and not hidden(f)]
    if not hits:
        sys.exit(f"no visible corpus document matches {n!r}")
    exact = [f for f in hits if os.path.basename(f) == n or f == n]
    return f"{CORPUS}/{(exact or hits)[0]}"


# ---- scoring ------------------------------------------------------------------------------------


def norm(t):
    t = (
        unicodedata.normalize("NFKC", html.unescape(t))
        .replace("\u2011", "-")
        .replace("\u00ad", "")
    )
    # Symbol-font glyphs keep private code points in Word's PDFs; their ink is compared instead.
    return "".join(c for c in t if not "\ue000" <= c <= "\uf8ff")


def words(pdf):
    out = run("pdftotext", "-bbox", "-l", str(PAGES), pdf, "-").stdout
    pages = []
    for line in out.splitlines():
        if "<page " in line:
            pages.append([])
        elif m := re.search(
            r'<word xMin="([-\d.]+)" yMin="([-\d.]+)" xMax="([-\d.]+)" yMax="([-\d.]+)">(.*)</word>',
            line,
        ):
            pages[-1].append((*map(float, m.groups()[:4]), norm(m[5])))
    return pages


def raster(pdf):
    with tempfile.TemporaryDirectory() as d:
        run("pdftoppm", "-r", str(DPI), "-l", str(PAGES), pdf, d + "/p")
        return [Image.open(f).convert("RGB") for f in sorted(glob.glob(d + "/p-*.ppm"))]


def word_side(doc):
    """Word's pages and words, cached."""
    p = f"{STATE}/ref/{sha(ref(doc))}.npz"
    if not os.path.exists(p):
        os.makedirs(os.path.dirname(p), exist_ok=True)
        im, w = raster(ref(doc)), words(ref(doc))
        t = f"{p}.{os.getpid()}.npz"
        np.savez_compressed(
            t,
            words=json.dumps(w),
            **{f"p{i:03}": np.asarray(x) for i, x in enumerate(im)},
        )
        os.replace(t, p)
    z = np.load(p)
    return [Image.fromarray(z[k]) for k in sorted(z.files) if k != "words"], json.loads(
        str(z["words"])
    )


def pair(a, b, tol=2.0):
    """Pairs of same-text words within `tol` points; returns (pairs, unmatched a, unmatched b)."""
    by = collections.defaultdict(list)
    for j, w in enumerate(b):
        by[w[4]].append(j)
    pairs, left = [], []
    for w in a:
        best = min(
            (j for j in by[w[4]] if all(abs(w[k] - b[j][k]) <= tol for k in (0, 2, 3))),
            key=lambda j: abs(w[0] - b[j][0]) + abs(w[3] - b[j][3]),
            default=None,
        )
        if best is None:
            left.append(w)
        else:
            by[w[4]].remove(best)
            pairs.append((w, b[best]))
    return pairs, left, [b[j] for v in by.values() for j in v]


def page_error(a, b, wa, wb):
    """(unmatched ink, total ink, missing image, extra image) for one page."""
    size = (max(a.width, b.width), max(a.height, b.height))
    inv = []
    for im in (a, b):
        c = Image.new("RGB", size, "white")
        c.paste(im)
        inv.append(ImageChops.invert(c))
    pairs, _, _ = pair(wa, wb)
    mask = Image.new("L", size, 255)
    dr, s = ImageDraw.Draw(mask), DPI / 72
    for p in pairs:
        for w in p:
            if w[4].strip():
                dr.rectangle(
                    (w[0] * s - 1, w[1] * s - 1, w[2] * s + 1, w[3] * s + 1), fill=0
                )
    keep = np.asarray(mask) > 0
    near = [x.filter(ImageFilter.MaxFilter(3)) for x in inv]
    arr = [np.asarray(x).astype(np.int16) for x in inv]
    miss = np.clip(arr[0] - np.asarray(near[1]) - 32, 0, None).max(2) * keep
    extra = np.clip(arr[1] - np.asarray(near[0]) - 32, 0, None).max(2) * keep
    return (
        miss.sum() + extra.sum(),
        arr[0].max(2).sum() + arr[1].max(2).sum(),
        miss,
        extra,
    )


def score(doc, pdf):
    """Error in percent of ink for one document against its Word PDF."""
    wi, ww = word_side(doc)
    qi, qw = raster(pdf), words(pdf)
    bad = total = 0.0
    blank = Image.new("RGB", (8, 8), "white")
    for i in range(max(len(wi), len(qi))):
        a, b = (x[i] if i < len(x) else blank for x in (wi, qi))
        u, t, _, _ = page_error(
            a, b, ww[i] if i < len(ww) else [], qw[i] if i < len(qw) else []
        )
        # A page only one side has is wrong even when it is blank.
        if i >= len(wi) or i >= len(qi):
            u, t = u + 20000, t + 20000
        bad, total = bad + u, total + t
    # A few stray pixels on a near-empty page aren't a failure.
    return round(float(100 * bad / max(total, 40000)), 3), len(qi), len(wi)


def score_cached(a):
    name, h = a
    p = f"{STATE}/scores/{VERSION}-{h}-{hashlib.sha1(name.encode()).hexdigest()[:10]}"
    if os.path.exists(p):
        return json.load(open(p))
    r = score(f"{CORPUS}/{name}", f"{STATE}/cas/{h}")
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(f"{p}.{os.getpid()}", "w") as f:
        json.dump(r, f)
    os.replace(f"{p}.{os.getpid()}", p)
    return r


# ---- building and rendering ---------------------------------------------------------------------


def root():
    return run("git", "rev-parse", "--show-toplevel").stdout.strip()


def build(wt):
    if os.environ.get("QUIRE_CLI"):  # score a given binary instead of this worktree
        return os.environ["QUIRE_CLI"]
    r = run("cargo", "build", "-q", "--profile", "fast", "-p", "quire-cli", cwd=wt)
    if r.returncode:
        sys.exit("BUILD FAILED\n" + r.stderr[-6000:])
    return wt + "/target/fast/quire-cli"


def to_pdf(cli, doc, out):
    try:
        r = subprocess.run([cli, "pdf", doc, out, "--accept"], capture_output=True, timeout=60)
        if r.returncode == 0:
            return True
    except subprocess.TimeoutExpired:
        pass
    open(out, "wb").close()
    return False


def render(cli, names):
    """{name: sha of Quire's PDF}, PDFs kept in the content store."""
    os.makedirs(STATE + "/cas", exist_ok=True)

    def one(n):
        t = tempfile.mktemp(dir=STATE + "/cas", suffix=".tmp")
        to_pdf(cli, f"{CORPUS}/{n}", t)
        h = sha(t)
        os.replace(t, f"{STATE}/cas/{h}")
        return h

    with ThreadPoolExecutor(WORKERS) as e:
        return dict(zip(names, e.map(one, names)))


def score_all(hashes):
    with ProcessPoolExecutor(WORKERS) as e:
        return dict(zip(hashes, e.map(score_cached, hashes.items(), chunksize=4)))


def roundtrip_ok(cli, name):
    """open -> save -> open -> pdf equals open -> pdf."""
    src = f"{CORPUS}/{name}"
    with tempfile.TemporaryDirectory() as d:
        copy = f"{d}/{os.path.basename(src)}"
        if copy.lower().endswith(".doc"):
            copy += "x"
        try:
            if subprocess.run(
                [cli, "convert", src, copy], capture_output=True, timeout=60
            ).returncode:
                return False
        except subprocess.TimeoutExpired:
            return False
        a, b = d + "/a.pdf", d + "/b.pdf"
        to_pdf(cli, src, a), to_pdf(cli, copy, b)
        if sha(a) == sha(b):
            return True
        x, y = raster(a), raster(b)
        return len(x) == len(y) and all(
            p.size == q.size and not ImageChops.difference(p, q).getbbox()
            for p, q in zip(x, y)
        )


def base():
    return json.load(open(STATE + "/baseline.json"))


def totals(scores):
    v = [s[0] for s in scores.values()]
    return dict(
        n=len(v),
        ok=sum(x <= OK for x in v),
        mean=round(sum(min(x, 100) for x in v) / max(len(v), 1), 3),
        pages=sum(s[1] == s[2] for s in scores.values()),
    )


# ---- commands -----------------------------------------------------------------------------------


def cmd_score(a):
    cli = build(root())
    b = base()["scores"] if os.path.exists(STATE + "/baseline.json") else {}
    names = []
    for f in a.files:
        p = resolve(f)
        names.append(os.path.relpath(p, CORPUS) if p.startswith(CORPUS + "/") else p)
    with lock("cpu", 3):
        if names and all(os.path.isabs(n) for n in names):
            for n in names:
                t = tempfile.mktemp(suffix=".pdf")
                to_pdf(cli, n, t)
                e, q, w = score(n, t)
                os.unlink(t)
                print(f"{e:7.2f}%  pages {q}/{w}  {n}")
            return
        s = score_all(render(cli, names or [n for n in corpus() if not hidden(n)]))
    print("visible:", totals(s))
    rows = sorted(s.items(), key=lambda x: -abs(x[1][0] - b.get(x[0], x[1])[0]))
    for n, (e, q, w) in (
        rows
        if names
        else [r for r in rows if abs(r[1][0] - b.get(r[0], r[1])[0]) > 0.3][:40]
    ):
        print(f"{b.get(n, [float('nan')])[0]:7.2f}% -> {e:7.2f}%  pages {q}/{w}  {n}")


def cmd_look(a):
    doc = resolve(a.name)
    cli = build(root())
    with tempfile.TemporaryDirectory() as d:
        to_pdf(cli, doc, d + "/q.pdf")
        (wi, ww), qi, qw = word_side(doc), raster(d + "/q.pdf"), words(d + "/q.pdf")
        e, qn, wn = score(doc, d + "/q.pdf")
        print(f"{doc}\nerror {e}%  pages Quire {qn} / Word {wn}")
        blank, res = Image.new("RGB", wi[0].size if wi else (510, 660), "#cccccc"), []
        for i in range(max(len(wi), len(qi))):
            im = [x[i] if i < len(x) else blank for x in (wi, qi)]
            t = [x[i] if i < len(x) else [] for x in (ww, qw)]
            res.append((im, t, page_error(*im, *t)))
        i = a.page - 1 if a.page else max(range(len(res)), key=lambda i: res[i][2][0])
        print(
            "unmatched ink per page:",
            " ".join(f"{k + 1}:{int(r[2][0] / 255)}" for k, r in enumerate(res)),
        )
        im, t, (_, _, miss, extra) = res[i]
        hi = [d + "/w", d + "/h"]
        for pdf, o in zip((ref(doc), d + "/q.pdf"), hi):
            run(
                "pdftoppm",
                "-r",
                "90",
                "-png",
                "-singlefile",
                "-f",
                str(i + 1),
                "-l",
                str(i + 1),
                pdf,
                o,
            )
        ims = [
            Image.open(o + ".png").convert("RGB")
            if os.path.exists(o + ".png")
            else blank
            for o in hi
        ]
        v = np.full((*miss.shape, 3), 255, np.uint8)
        v[miss > 0], v[extra > 0] = (220, 0, 0), (0, 80, 255)
        ims.append(
            Image.fromarray(v).resize(
                (int(miss.shape[1] * 1.5), int(miss.shape[0] * 1.5)), 0
            )
        )
        out = Image.new(
            "RGB", (sum(x.width + 6 for x in ims), max(x.height for x in ims)), "black"
        )
        x = 0
        for q in ims:
            out.paste(q, (x, 0))
            x += q.width + 6
        p = f"/tmp/look-{os.path.basename(root())}-{os.getpid()}-{re.sub(r'\W+', '_', os.path.basename(doc))}-p{i + 1}.png"
        out.save(p)
        print(f"page {i + 1}: {p}  (Word | Quire | red = missing, blue = extra)")
        _, wo, qo = pair(*t)
        rest = list(qo)
        print(
            "words Word has that Quire doesn't put in the same place (x, baseline-ish y in pt):"
        )
        for w in wo[: a.n]:
            c = min(
                (q for q in rest if q[4] == w[4]),
                key=lambda q: abs(q[0] - w[0]) + abs(q[3] - w[3]),
                default=None,
            )
            if c:
                rest.remove(c)
            print(
                f"  {w[4][:30]:30} Word ({w[0]:.1f}, {w[3]:.1f}) w {w[2] - w[0]:.1f}"
                + (
                    f"  Quire off by dx {c[0] - w[0]:+.1f} dy {c[3] - w[3]:+.1f} dw {c[2] - c[0] - w[2] + w[0]:+.1f}"
                    if c
                    else "  MISSING in Quire"
                )
            )
        extra_w = [w for w in rest if w[4].strip()]
        if extra_w:
            print("only in Quire:", " ".join(w[4] for w in extra_w[: a.n]))


def cmd_word(a):
    q, cache = STATE + "/word-queue", STATE + "/word-cache"
    os.makedirs(q, exist_ok=True), os.makedirs(cache, exist_ok=True)
    keys = {}
    for f in a.files:
        k = sha(f) + os.path.splitext(f)[1].lower()
        keys[f] = k
        if not os.path.exists(f"{cache}/{k}.pdf"):
            shutil.copy(f, f"{q}/{k}.tmp")
            os.replace(f"{q}/{k}.tmp", f"{q}/{k}")
    todo = lambda: [
        f for f, k in keys.items() if not os.path.exists(f"{cache}/{k}.pdf")
    ]
    if todo():
        # Whoever holds the lock renders everything queued so far: callers batch by themselves.
        with lock("word"):
            if todo():
                time.sleep(1)
                d = tempfile.mkdtemp(prefix="wq-", dir=STATE)
                for k in [x for x in os.listdir(q) if not x.endswith(".tmp")]:
                    os.replace(f"{q}/{k}", f"{d}/{k}")
                t0 = time.time()
                r = run(
                    os.path.dirname(os.path.abspath(__file__))
                    + "/word-render-remote.sh",
                    "windows",
                    d,
                    "",
                    "45",
                    env=dict(os.environ, POLL="2"),
                )
                pdfs = glob.glob(d + "/*.word.pdf")
                for p in pdfs:
                    stem = os.path.basename(p)[: -len(".word.pdf")]
                    for k in glob.glob(f"{d}/{stem}.*"):
                        if not k.endswith(".pdf"):
                            shutil.copy(p, f"{cache}/{os.path.basename(k)}.pdf")
                with open(STATE + "/word.log", "a") as f:
                    f.write(
                        json.dumps(
                            dict(
                                t=t0,
                                s=round(time.time() - t0, 1),
                                docs=len(
                                    [x for x in os.listdir(d) if not x.endswith(".pdf")]
                                ),
                                pdfs=len(pdfs),
                                rc=r.returncode,
                            )
                        )
                        + "\n"
                    )
                run(
                    "ssh",
                    "-o",
                    "LogLevel=ERROR",
                    "windows",
                    f"Remove-Item -Recurse -Force 'C:\\quire\\{os.path.basename(d)}'; schtasks /Delete /F /TN QuireRender-{os.path.basename(d)}",
                )
                shutil.rmtree(d)
    for f, k in keys.items():
        if os.path.exists(f"{cache}/{k}.pdf"):
            shutil.copy(f"{cache}/{k}.pdf", ref(f))
            print("ok     ", ref(f))
        else:
            print("FAILED ", f, "(Word could not open it: the XML is probably invalid)")


# Diagnosis state: {"todo": [[doc, feature]], "agents": {id: {"doc", "tag", "done"}}, "rules": [...], "unknown": [...]}


@contextlib.contextmanager
def diag():
    with lock("diag"):
        p = STATE + "/diag.json"
        d = json.load(open(p))
        yield d
        with open(p + ".new", "w") as f:
            json.dump(d, f, indent=1)
        os.replace(p + ".new", p)


def show_rules(d, tag, limit=40):
    sc = base()["scores"]
    r = [x for x in d["rules"] if not tag or tag in x["tags"]]
    r.sort(key=lambda x: -sum(sc[n][0] for n in x["docs"]))
    for x in r[:limit]:
        print(f"  {x['id']} [{len(x['docs'])} docs, {'/'.join(x['tags'])}] {x['rule'][:220]}")


QUOTA = 12


def cmd_next(a):
    with diag() as d:
        me = d["agents"].setdefault(a.agent, dict(doc=None, tag=None, done=0, t=time.time()))
        if not me["doc"]:
            if me["done"] >= QUOTA or not d["todo"]:
                print("ALL DONE: finish with your final message.")
                return
            busy = collections.Counter(x["tag"] for x in d["agents"].values() if x["doc"])
            left = collections.Counter(t for _, t in d["todo"])
            tag = me["tag"] if left[me["tag"]] else max(left, key=lambda t: left[t] / (1 + 12 * busy[t]))
            i = next(i for i, x in enumerate(d["todo"]) if x[1] == tag)
            me["doc"], me["tag"] = d["todo"].pop(i)
        doc, tag, n = me["doc"], me["tag"], me["done"] + 1
        print(f"DOCUMENT {n} of {QUOTA}: {doc}   (feature: {tag})\n\nRules already found for '{tag}':")
        show_rules(d, tag)
    print()
    sys.stdout.flush()
    os.environ.setdefault("QUIRE_CLI", STATE + "/base-cli")
    cmd_look(argparse.Namespace(name=f"{CORPUS}/{doc}", page=None, n=14))
    if doc.endswith(".docx"):
        import zipfile

        try:
            z = zipfile.ZipFile(f"{CORPUS}/{doc}")
            # The main part can have another name: take it from the package relationships.
            rel = next((r for r in re.findall(r"<Relationship [^>]*>", z.read("_rels/.rels").decode("utf8", "ignore")) if "/officeDocument\"" in r), "")
            m = re.search(r'Target="/?([^"]+)"', rel)
            x = z.read(m[1] if m else "word/document.xml").decode("utf8", "ignore")
        except (KeyError, zipfile.BadZipFile) as e:
            x = f"(could not read the main part: {e}; list the archive with unzip -l)"
        x = re.sub(r"<\?xml.*?\?>|\s(xmlns:\w+|mc:Ignorable|w:rsid\w*|w14:\w+Id)=(\"[^\"]*\"|'[^']*')", "", x)
        print(f"\ndocument.xml, namespaces and rsids removed ({len(x)} chars{', start only' if len(x) > 5000 else ''}):\n{x[:5000]}")
    print("\nNow open the PNG with the read tool, find the root cause, then run `swarm.py report`.")


def cmd_report(a):
    with diag() as d:
        me = d["agents"].get(a.agent)
        if not me or not me["doc"]:
            sys.exit("no document handed out: run `swarm.py next` first")
        doc = me["doc"]
        by = {r["id"]: r for r in d["rules"]}
        if a.rule:
            if a.rule not in by:
                sys.exit(f"no rule {a.rule}")
            r = by[a.rule]
            r["docs"].append(doc)
            r["evidence"].append(f"{doc}: {a.evidence or ''}")
            if me["tag"] not in r["tags"]:
                r["tags"].append(me["tag"])
        elif a.new:
            if not (a.quire and a.evidence and a.code) or not re.search(r"\d", a.evidence):
                sys.exit("--new needs --quire, --code and --evidence with the numbers (XML value, Word's position, Quire's position)")
            r = dict(id=f"R{len(d['rules']) + 1}", rule=a.new, quire=a.quire, evidence=[f"{doc}: {a.evidence}"], code=a.code, size=a.size, docs=[doc], tags=[me["tag"]], by=a.agent)
            d["rules"].append(r)
            print("recorded", r["id"])
        elif a.unknown:
            if len(a.unknown) < 60:
                sys.exit("--unknown needs what you saw and at least two causes you ruled out")
            d["unknown"].append([doc, a.unknown, a.agent])
        else:
            sys.exit("give --rule ID, --new RULE or --unknown WHY")
        me["doc"] = None
        me["done"] += 1
        left = QUOTA - me["done"]
    print(f"saved. {left} documents left: run `swarm.py next {a.agent}` now." if left else "saved. You are done: write your final message.")


def cmd_rules(a):
    d = json.load(open(STATE + "/diag.json"))
    show_rules(d, a.feature, 400)
    print(len(d["rules"]), "rules,", sum(len(r["docs"]) for r in d["rules"]), "documents explained,", len(d["unknown"]), "unknown,", len(d["todo"]), "to do")


def value(r, sc):
    """What fixing a rule could gain: error of its documents that are still wrong."""
    return sum(min(sc[n][0], 100) for n in set(r["docs"]) if sc[n][0] > OK)


TASKS = 4


def cmd_task(a):
    if os.path.basename(root()) != a.agent:
        sys.exit(f"run this inside your own worktree ({a.agent})")
    if run("git", "status", "--porcelain").stdout.strip():
        sys.exit("uncommitted changes: submit, or `skip`, first")
    sc = base()["scores"]
    with diag() as d:
        r = next((r for r in d["rules"] if r.get("owner") == a.agent and r.get("state") == "open"), None)
        if not r:
            mine = sum(r.get("owner") == a.agent for r in d["rules"])
            free = [r for r in d["rules"] if not r.get("owner") and not r.get("dup") and value(r, sc) >= 5]
            if mine >= TASKS or not free:
                print("ALL DONE: finish with your final message.")
                return
            # Keep agents off a source file somebody is already changing where possible.
            hot = {re.split(r"[:, ]", r["code"])[0] for r in d["rules"] if r.get("state") == "open"}
            r = max(free, key=lambda r: value(r, sc) * (0.5 if re.split(r"[:, ]", r["code"])[0] in hot else 1))
            r.update(owner=a.agent, state="open", start=time.time())
            run("git", "checkout", "-q", "-B", a.agent, BRANCH)
    print(f"RULE {r['id']}  (your worktree is at the latest {BRANCH})\n\nWord:  {r['rule']}\nQuire: {r['quire']}\nCode:  {r['code']}\nNote:  {r.get('note', '-')}\n\nDocuments:")
    for n in sorted(set(r["docs"]), key=lambda n: -sc[n][0]):
        print(f"  {sc[n][0]:6.2f}%  {n}")
    print("\nEvidence:\n  " + "\n  ".join(x[:600] for x in r["evidence"][:8]))


def close(agent, state, **k):
    with diag() as d:
        r = next((r for r in d["rules"] if r.get("owner") == agent and r.get("state") == "open"), None)
        if r:
            r.update(state=state, end=time.time(), **k)
        return r


def cmd_skip(a):
    r = close(a.agent, "skipped", why=a.why)
    if not r:
        sys.exit("you have no open rule")
    run("git", "add", "-A"), run("git", "commit", "-qm", f"WIP {r['id']} (skipped)")
    run("git", "branch", "-f", f"skipped/{r['id']}")
    print(f"{r['id']} skipped. Run `swarm.py task {a.agent}`.")


def cmd_baseline(_):
    ensure_gate()
    with lock("gate"):
        run("git", "checkout", "-q", "-f", "--detach", BRANCH, cwd=GATE_WT)
        cli = build(GATE_WT)
        h = render(cli, corpus())
        s = score_all(h)
        save_base(
            run("git", "rev-parse", "HEAD", cwd=GATE_WT).stdout.strip(), h, s, cli
        )
    cmd_summary(_)


def save_base(commit, h, s, cli):
    shutil.copy(cli, STATE + "/base-cli.new")
    os.replace(STATE + "/base-cli.new", STATE + "/base-cli")
    with open(STATE + "/baseline.new", "w") as f:
        json.dump(dict(commit=commit, hashes=h, scores=s), f)
    os.replace(STATE + "/baseline.new", STATE + "/baseline.json")


def cmd_summary(_):
    b = base()
    s = b["scores"]
    print(b["commit"][:9])
    for label, f in (
        ("all", lambda n: True),
        ("visible", lambda n: not hidden(n)),
        ("hidden", hidden),
        ("school", lambda n: n[0] == "f"),
        ("lo", lambda n: n[0] == "l"),
    ):
        print(f"{label:8}", totals({n: v for n, v in s.items() if f(n)}))


def ensure_gate():
    if not os.path.isdir(GATE_WT):
        r = run("git", "worktree", "add", "--detach", GATE_WT, BRANCH)
        if r.returncode:
            sys.exit(r.stderr)


def cmd_submit(a):
    wt = root()
    if run("git", "status", "--porcelain").stdout.strip():
        run("git", "add", "-A")
        r = run("git", "commit", "-qm", a.m)
        if r.returncode:
            sys.exit(r.stdout + r.stderr)
    head = run("git", "rev-parse", "HEAD").stdout.strip()
    build(wt)  # fail before queueing
    t_queue = time.time()
    ensure_gate()
    with lock("gate"):
        t0 = time.time()
        rec = dict(
            t=t0,
            wait=round(t0 - t_queue, 1),
            agent=os.path.basename(wt),
            commit=head[:9],
            msg=a.m,
        )

        def done(ok, why):
            rec.update(ok=ok, why=why.splitlines()[0], secs=round(time.time() - t0, 1))
            with open(STATE + "/gate.jsonl", "a") as f:
                f.write(json.dumps(rec) + "\n")
            print(("MERGED: " if ok else "REJECTED: ") + why)
            if ok:
                r = close(rec["agent"], "merged", commit=rec["commit"], gain=rec["gain"])
                print(f"Now run `swarm.py task {rec['agent']}`." if r else "")
            sys.exit(0 if ok else 1)

        git = lambda *x: run("git", *x, cwd=GATE_WT)
        git("merge", "--abort")
        git("checkout", "-q", "-f", "--detach", BRANCH)
        git("clean", "-fdq", "-e", "target")
        old = git("rev-parse", "HEAD").stdout.strip()
        b = base()
        if b["commit"] != old:
            done(False, "the baseline is stale; tell the coordinator")
        files = git("diff", "--name-only", f"{old}...{head}").stdout.split()
        if any(
            f.startswith(("tools/", "tests/compat/", "."))
            or f in ("Cargo.toml", "Cargo.lock", "AGENTS.md")
            for f in files
        ):
            done(False, "touches tools, fixtures or manifests: " + " ".join(files))
        if not any("/src/" in f for f in files):
            done(False, "no source change")
        if not any("/tests/" in f for f in files):
            done(False, "no regression test (add a new file in crates/<crate>/tests/)")
        if git("merge", "-q", "--no-ff", "-m", a.m, head).returncode:
            c = git("diff", "--name-only", "--diff-filter=U").stdout.split()
            git("merge", "--abort")
            done(
                False,
                f"merge conflict in {' '.join(c)}: run `git merge {BRANCH}`, resolve, submit again",
            )
        r = run(
            "cargo", "build", "-q", "--profile", "fast", "-p", "quire-cli", cwd=GATE_WT
        )
        if r.returncode:
            done(False, "doesn't build after merging\n" + r.stderr[-3000:])
        cli = GATE_WT + "/target/fast/quire-cli"
        h = render(cli, list(b["hashes"]))
        ch = {n: x for n, x in h.items() if x != b["hashes"][n]}
        new = score_all(ch)
        d = {n: min(b["scores"][n][0], 100) - min(v[0], 100) for n, v in new.items()}
        gain = sum(x for x in d.values() if x > 0.3)
        loss = -sum(x for x in d.values() if x < -0.3)
        fixed = [n for n in new if b["scores"][n][0] > OK >= new[n][0]]
        broke = [n for n in new if b["scores"][n][0] <= OK < new[n][0]]
        rec.update(
            changed=len(ch),
            better=sum(x > 0.3 for x in d.values()),
            worse=sum(x < -0.3 for x in d.values()),
            gain=round(gain, 1),
            loss=round(loss, 1),
            fixed=len(fixed),
            broke=len(broke),
            hidden_gain=round(sum(x for n, x in d.items() if hidden(n) and x > 0.3), 1),
            hidden_loss=round(
                -sum(x for n, x in d.items() if hidden(n) and x < -0.3), 1
            ),
        )
        rep = [
            f"changed {len(ch)} documents: {rec['better']} better (+{gain:.1f}), {rec['worse']} worse (-{loss:.1f}); {len(fixed)} now OK, {len(broke)} no longer OK"
        ]
        for n, x in sorted(d.items(), key=lambda x: x[1]):
            if x < -0.3:
                rep.append(
                    f"  worse {b['scores'][n][0]:.1f}% -> {new[n][0]:.1f}%  "
                    + ("(a hidden document)" if hidden(n) else n)
                )
        rep = "\n".join(rep[:16])
        if gain < 1:
            done(False, "no measurable improvement; " + rep)
        if loss > gain / 3 or len(broke) > len(fixed) / 4 + (gain > 20 * loss):
            done(False, "too many regressions; " + rep)
        some = sorted(ch)[:: max(1, len(ch) // 80)]
        with ThreadPoolExecutor(WORKERS) as e:
            bad = [
                n
                for n, ok in zip(some, e.map(lambda n: roundtrip_ok(cli, n), some))
                if not ok
            ]
        bad = [n for n in bad if roundtrip_ok(STATE + "/base-cli", n)]
        if bad:
            done(
                False,
                "saving and reopening now changes: "
                + " ".join("(hidden)" if hidden(n) else n for n in bad[:5]),
            )
        r = run("cargo", "test", "--workspace", "-q", cwd=GATE_WT)
        if r.returncode:
            done(
                False,
                "cargo test fails after merging\n" + (r.stdout + r.stderr)[-4000:],
            )
        rev = git("rev-parse", "HEAD").stdout.strip()
        # update-ref, not `branch -f`: that refuses while another worktree has the branch checked out.
        if git("update-ref", f"refs/heads/{BRANCH}", rev, old).returncode:
            done(False, f"could not move {BRANCH}; tell the coordinator")
        b["hashes"].update(ch), b["scores"].update({n: list(v) for n, v in new.items()})
        save_base(rev, b["hashes"], b["scores"], cli)
        done(True, rep)


p = argparse.ArgumentParser(
    description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
)
sp = p.add_subparsers(dest="cmd", required=True)
x = sp.add_parser("score")
x.add_argument("files", nargs="*")
x = sp.add_parser("look")
(
    x.add_argument("name"),
    x.add_argument("page", nargs="?", type=int),
    x.add_argument("-n", type=int, default=25),
)
x = sp.add_parser("word")
x.add_argument("files", nargs="+")
x = sp.add_parser("submit")
x.add_argument("-m", required=True)
x = sp.add_parser("next")
x.add_argument("agent")
x = sp.add_parser("report")
x.add_argument("agent")
for o in ("--rule", "--new", "--quire", "--evidence", "--code", "--unknown"):
    x.add_argument(o)
x.add_argument("--size", choices=("small", "medium", "large"), default="medium")
x = sp.add_parser("task")
x.add_argument("agent")
x = sp.add_parser("skip")
x.add_argument("agent"), x.add_argument("--why", required=True)
x = sp.add_parser("rules")
x.add_argument("feature", nargs="?")
sp.add_parser("baseline"), sp.add_parser("summary")
if __name__ == "__main__":
    a = p.parse_args()
    globals()["cmd_" + a.cmd](a)

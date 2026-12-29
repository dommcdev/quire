#!/usr/bin/env python3
"""Whether Quire lays documents out alike whichever fonts are installed.

    tools/font_setups.py A.conf B.conf FOLDER|FILE... [--cli PATH] [--tol 0.002] [--jobs 5] [--list]

Lays every .docx and .doc out twice, with FONTCONFIG_FILE set to each file ("-" for the machine's
own fonts), and compares every line, letter and object (`quire-cli positions`; text isn't read).
Prints how many documents differ, and the fonts in which the first difference of each is. `--list`
names the documents. The tolerance is in points."""

import argparse, collections, os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


def lay_out(cli, conf, files, out, jobs):
    env = dict(os.environ)
    env.pop("FONTCONFIG_FILE", None)
    if conf != "-":
        # (Fontconfig looks for a relative path in /etc/fonts, and without a word uses its default.)
        env["FONTCONFIG_FILE"] = str(Path(conf).resolve(strict=True))
    out.mkdir()

    def some(k):
        lines = "".join(f"{f}\t{out / str(i)}\n" for i, f in enumerate(files) if i % jobs == k)
        subprocess.run([cli, "positions", "--accept"], input=lines, text=True, env=env, stderr=subprocess.DEVNULL)

    with ThreadPoolExecutor(jobs) as ex:
        list(ex.map(some, range(jobs)))


def near(a, b, tol):
    a, b = a.split(), b.split()
    return len(a) == len(b) and a[0] == b[0] and all(abs(float(x) - float(y)) <= tol for x, y in zip(a[1:], b[1:]))


def first(a, b, tol):
    """What differs first: the kind, and the font it's in."""
    a, b = (p.read_text().splitlines() if p.exists() else None for p in (a, b))
    if a == b:
        return None
    if a is None or b is None:
        return "failed", ""
    for x, y in zip(a, b):
        if x == y:
            continue
        x, y = x.split("|"), y.split("|")
        font = x[1].split()[-1] if len(x) > 1 else ""
        # (Letters first: a line's height follows from them, and its place from the lines before.)
        for p, q in zip(x[1:], y[1:]):
            (*p, f), (*q, _) = p.split(), q.split()
            if p[0] != q[0]:
                return "letters", f
            if any(abs(float(m) - float(n)) > tol for m, n in zip(p[2:], q[2:])):
                return "width", f
        if len(x) != len(y):
            return "break", font
        if not near(x[0], y[0], tol):
            m, n = x[0].split(), y[0].split()
            tall = m[0] == "L" and any(abs(float(i) - float(j)) > tol for i, j in zip(m[3:], n[3:]))
            return ("height" if tall else "place"), font
        if any(abs(float(p.split()[1]) - float(q.split()[1])) > tol for p, q in zip(x[1:], y[1:])):
            return "place", font
    return None if len(a) == len(b) else ("pages", "")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("a")
    p.add_argument("b")
    p.add_argument("files", nargs="+", type=Path)
    p.add_argument("--cli", default=str(Path(__file__).resolve().parent.parent / "target/release/quire-cli"))
    p.add_argument("--tol", type=float, default=0.002)
    p.add_argument("--jobs", type=int, default=5)
    p.add_argument("--list", action="store_true")
    a = p.parse_args()
    files = sorted(f.resolve() for x in a.files for f in ([x] if x.is_file() else [*x.glob("*.docx"), *x.glob("*.doc")]))
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as d:
        d = Path(d)
        lay_out(a.cli, a.a, files, d / "a", a.jobs)
        lay_out(a.cli, a.b, files, d / "b", a.jobs)
        found = {f: first(d / "a" / str(i), d / "b" / str(i), a.tol) for i, f in enumerate(files)}
    differ = {f: x for f, x in found.items() if x}
    print(f"{len(differ)} of {len(files)} documents differ")
    for (kind, font), n in collections.Counter(differ.values()).most_common():
        print(f"{n:5}  {kind:8} {font}")
    if a.list:
        for f, (kind, font) in differ.items():
            print(f"{f}\t{kind}\t{font}")
    return bool(differ)


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Step 1 of PLAN.md: does every item of Microsoft's file format belong to an area?

  scope.py             totals, items without an area, rules that match nothing
  scope.py left [TEXT] every item without an area (containing TEXT)
  scope.py area N      every item of area N, and which aren't named in plans/areas/N-*.md
  scope.py none        every item marked as not changing the page, with the reason
  scope.py split       items that one file gives an area and another calls "none"

plans/formats/*.tsv hold the rules: PATTERN <tab> AREAS. An item is an element (w:CT_Ind/w:ind), an attribute
(w:CT_Ind/w:ind@w:left) or a value (w:ST_Jc=both). PATTERN may use * and ?. In each file the longest pattern that
matches counts. An item gets the areas of all files, and is "none" only if no file gives it an area.
AREAS are numbers of plans/step-1.md separated by commas, or "none: REASON" if the item can't change how a page looks.
"""
import collections, fnmatch, glob, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ITEMS = os.path.join(os.path.dirname(ROOT), "quire-corpus/census/ooxml/items.tsv")
if not os.path.exists(ITEMS):
    ITEMS = os.path.expanduser("~/dev/projects/quire-corpus/census/ooxml/items.tsv")


def load():
    rules = []
    for f in sorted(glob.glob(ROOT + "/plans/formats/*.tsv")):
        for n, line in enumerate(open(f), 1):
            if line.strip() and not line.startswith("#"):
                p, a = line.rstrip("\n").split("\t")
                if not re.fullmatch(r"none: .+|\d+(,\d+)*", a):
                    sys.exit(f"{f}:{n}: {a!r} is neither areas nor 'none: REASON'")
                rules.append([p, a, re.compile(fnmatch.translate(p)), 0, f])
    rules.sort(key=lambda r: -len(r[0]))
    items = []
    for line in open(ITEMS):
        part, kind, name, note = line.rstrip("\n").split("\t")
        hit = {}
        for r in rules:
            if r[4] not in hit and r[2].match(name):
                hit[r[4]] = r[1]
                r[3] += 1
        areas = sorted({int(n) for a in hit.values() if a[0] != "n" for n in a.split(",")})
        why = [a for a in hit.values() if a[0] == "n"]
        items.append((part, kind, name, note, ",".join(map(str, areas)) or (why[0] if why else None), areas and why))
    return rules, items


def main(a):
    rules, items = load()
    left = [i for i in items if not i[4]]
    if not a:
        c = collections.Counter(i[1] for i in items)
        print(", ".join(f"{n} {k}s" for k, n in c.items()))
        print("no area:", len(left), dict(collections.Counter(i[0] for i in left).most_common(12)))
        print("don't change the page:", sum(bool(i[4]) and i[4].startswith("none") for i in items))
        print("rules that match nothing:", [r[0] for r in rules if not r[3]][:20])
    elif a[0] == "left":
        print(*("\t".join(i[:4]) for i in left if len(a) < 2 or a[1] in "\t".join(i)), sep="\n")
    elif a[0] == "none":
        print(*(f"{i[2]}\t{i[4]}" for i in items if i[4] and i[4].startswith("none")), sep="\n")
    elif a[0] == "split":
        print(*(f"{i[2]}\t{i[4]}\t{i[5][0]}" for i in items if i[5]), sep="\n")
    elif a[0] == "area":
        text = "".join(open(f).read() for f in glob.glob(f"{ROOT}/plans/areas/{int(a[1]):02}-*.md"))
        for part, kind, name, note, area, _ in items:
            if area and a[1] in area.split(","):
                last = re.split(r"[/@=]", name)[-1]
                last = last.split(":")[-1] or name
                named = re.search(r"(?<!\w)" + re.escape(last) + r"(?!\w)", text)
                print("  " if named else "? ", kind, name, note, sep="\t")


main(sys.argv[1:])

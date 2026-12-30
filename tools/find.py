#!/usr/bin/env -S uv run --quiet --script
# /// script
# requires-python = ">=3.12"
# dependencies = ["pymupdf==2.3", "numpy==2.5.5", "fonttools==4.69.1", "pillow"]
# ///
"""Finds documents that Quire lays out differently from Word, shrinks them and groups them by likely cause.

  find.py run [--cli QUIRE] [--seed N] [--docs 800] [--shrink 100] [--hours H]   find and shrink; run again to go on
  find.py report [RUN]            the groups, most common features first, each with its smallest document
  find.py score [RUN]             how well the finder itself works, from the saved data
  find.py recheck --cli QUIRE [RUN]   which groups does another build fix? Needs no Word
  find.py replay RUN BUILDS       which known errors of older builds (tools/find-errors.json) did this run find again?
  find.py check [RUN] ID real|false|group [NOTE]   record what a person found when checking a difference
  find.py make SEED COUNT OUT     only write random documents

A run is named SEED-CLI (the first digits of the executable's hash) unless --name says otherwise. RUN defaults to the
latest. Results are in $QUIRE_FINDER/runs (default quire-corpus/finder/runs). Everything on the way is in memory,
in $QUIRE_FINDER_TEMP (default /tmp/opencode/finder), with Word's PDFs in word/, which all runs share.
See docs/mismatch-finder.md.
"""

import sys, os

if not sys.flags.isolated:  # PDFs are untrusted: never import from the working directory
    os.execv(sys.executable, [sys.executable, "-I", *sys.argv])

import argparse, collections, copy, fcntl, signal, functools, glob, hashlib, io, json, math, random, re, shutil, statistics, struct
import subprocess, tempfile, time, zipfile, zlib
from concurrent.futures import ProcessPoolExecutor
from xml.sax.saxutils import escape

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from cases import DECL, HEAD, NS

CORPUS = os.environ.get("QUIRE_CORPUS", os.path.expanduser("~/dev/projects/quire-corpus"))
HOME = os.environ.get("QUIRE_FINDER", CORPUS + "/finder")  # on disk: only finished results, and logs that grow
TEMP = os.environ.get("QUIRE_FINDER_TEMP", "/tmp/opencode/finder")  # in memory: everything on the way there
BATCH = 100  # documents per turn with Word
WIDE = 9  # parts to try at once for one difference
ACTIVE = 40  # differences shrunk side by side


# ---- documents ----------------------------------------------------------------------------------
# A document is a tree of nodes {id, t: type, a: {property: value}, children}. Lengths are twips, sizes half points.
# A property that is absent has its plainest value, so shrinking means deleting nodes and properties.

KIDS = "styles", "lists", "lv", "hdr", "ftr", "hdr1", "ftr1", "c"


def walk(n):
    yield n
    for k in KIDS:
        for c in n.get(k, ()):
            yield from walk(c)


def on(v):
    return "" if v else ' w:val="0"'


def border(tag, sides):
    return f"<w:{tag}>" + "".join(
        f'<w:{s} w:val="{sides[s][0]}" w:sz="{sides[s][1]}" w:space="{sides[s][2]}" w:color="auto"/>'
        for s in ("top", "left", "bottom", "right", "insideH", "insideV") if s in sides
    ) + f"</w:{tag}>"  # fmt: skip


def rpr(a, pre=""):
    """Run properties in the schema's order. A paragraph mark's own ones start with m_."""
    g = lambda k: a.get(pre + k)
    x = ""
    if g("font"):
        x += '<w:rFonts w:ascii="{0}" w:eastAsia="{0}" w:hAnsi="{0}" w:cs="{0}"/>'.format(g("font"))
    x += "".join(f"<w:{k}{on(g(k))}/>" for k in ("b", "i", "caps", "smallCaps", "strike") if g(k) is not None)
    for k in ("color", "spacing", "w", "kern", "position"):
        if g(k) is not None:
            x += f'<w:{k} w:val="{g(k)}"/>'
    if g("size"):
        x += f'<w:sz w:val="{g("size")}"/><w:szCs w:val="{g("size")}"/>'
    if g("highlight"):
        x += f'<w:highlight w:val="{g("highlight")}"/>'
    if g("u"):
        x += f'<w:u w:val="{g("u")}"/>'
    if g("shd"):
        x += f'<w:shd w:val="clear" w:color="auto" w:fill="{g("shd")}"/>'
    if g("vert"):
        x += f'<w:vertAlign w:val="{g("vert")}"/>'
    if g("lig"):
        x += f'<w14:ligatures w14:val="{g("lig")}"/>'
    return f"<w:rPr>{x}</w:rPr>" if x else ""


def attrs(a, names):
    return "".join(f' w:{x}="{a[k]}"' for k, x in names if a.get(k) is not None)


def ppr(a, sect="", mark=True):
    x = f'<w:pStyle w:val="{a["style"]}"/>' if a.get("style") else ""
    x += "".join(f"<w:{k}{on(a[k])}/>" for k in ("keepNext", "keepLines", "pageBreakBefore", "widowControl") if a.get(k) is not None)
    if a.get("num"):
        x += f'<w:numPr><w:ilvl w:val="{a["num"][1]}"/><w:numId w:val="{a["num"][0]}"/></w:numPr>'
    if a.get("bdr"):
        x += border("pBdr", a["bdr"])
    if a.get("pshd"):
        x += f'<w:shd w:val="clear" w:color="auto" w:fill="{a["pshd"]}"/>'
    if a.get("tabs"):
        x += "<w:tabs>" + "".join(f'<w:tab w:val="{v}" w:leader="{l}" w:pos="{p}"/>' for p, v, l in sorted(a["tabs"])) + "</w:tabs>"
    if s := attrs(a, (("before", "before"), ("beforeAuto", "beforeAutospacing"), ("after", "after"), ("afterAuto", "afterAutospacing"))):
        x += f"<w:spacing{s}{line(a)}/>"
    elif a.get("line"):
        x += f"<w:spacing{line(a)}/>"
    if s := attrs(a, (("left", "left"), ("right", "right"), ("hanging", "hanging"), ("first", "firstLine"))):
        x += f"<w:ind{s}/>"
    if a.get("contextual") is not None:
        x += f"<w:contextualSpacing{on(a['contextual'])}/>"
    if a.get("jc"):
        x += f'<w:jc w:val="{a["jc"]}"/>'
    x += (rpr(a, "m_") if mark else "") + sect
    return f"<w:pPr>{x}</w:pPr>" if x else ""


def line(a):
    return f' w:line="{a["line"][0]}" w:lineRule="{a["line"][1]}"' if a.get("line") else ""


BREAKS = {"\t": "<w:tab/>", "\n": "<w:br/>", "\f": '<w:br w:type="page"/>', "\v": '<w:br w:type="column"/>', "\u2011": "<w:noBreakHyphen/>", "\u00ad": "<w:softHyphen/>"}  # fmt: skip


def run(n):
    f, a = rpr(n["a"]), n["a"]
    if n["t"] == "field":
        r = lambda x: f"<w:r>{f}{x}</w:r>"
        ch = '<w:fldChar w:fldCharType="%s"/>'
        return (r(ch % "begin") + r(f'<w:instrText xml:space="preserve"> {n["x"]} </w:instrText>') + r(ch % "separate")
                + r("<w:t>1</w:t>") + r(ch % "end"))  # fmt: skip
    if n["t"] == "pic":
        w, h, i = a["cx"] * 635, a["cy"] * 635, n["id"]
        return (
            f'<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{w}" cy="{h}"/><wp:docPr id="{i}" name="Picture {i}"/>'
            f'<a:graphic><a:graphicData uri="{NS["pic"]}"><pic:pic><pic:nvPicPr><pic:cNvPr id="{i}" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr>'
            f'<pic:blipFill><a:blip r:embed="img{a.get("img", 0)}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/>'
            f'<a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>'
        )
    body = "".join(BREAKS.get(t) or f'<w:t xml:space="preserve">{escape(t)}</w:t>' for t in re.split("([\t\n\f\v\u2011\u00ad])", n["x"]) if t)
    return f"<w:r>{f}{body}</w:r>"


def width(tag, v):
    """[number, type]"""
    return f'<w:{tag} w:w="{v[0]}" w:type="{v[1]}"/>'


def margins(tag, m):
    return f"<w:{tag}>" + "".join(f'<w:{s} w:w="{m[s]}" w:type="dxa"/>' for s in ("top", "left", "bottom", "right") if s in m) + f"</w:{tag}>"


def table(n):
    a = n["a"]
    x = f'<w:tblStyle w:val="{a["style"]}"/>' if a.get("style") else ""
    x += width("tblW", a.get("w", [0, "auto"]))
    x += f'<w:jc w:val="{a["jc"]}"/>' if a.get("jc") else ""
    x += width("tblInd", [a["ind"], "dxa"]) if a.get("ind") is not None else ""
    x += border("tblBorders", a["borders"]) if a.get("borders") else ""
    x += '<w:tblLayout w:type="fixed"/>' if a.get("fixed") else ""
    x += margins("tblCellMar", a["mar"]) if a.get("mar") else ""
    x += '<w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/>'
    x = f"<w:tbl><w:tblPr>{x}</w:tblPr><w:tblGrid>" + "".join(f'<w:gridCol w:w="{w}"/>' for w in a["grid"]) + "</w:tblGrid>"
    for r in n["c"]:
        b = r["a"]
        t = "<w:cantSplit/>" * bool(b.get("cantSplit"))
        t += f'<w:trHeight w:val="{b["h"][0]}" w:hRule="{b["h"][1]}"/>' if b.get("h") else ""
        t += "<w:tblHeader/>" * bool(b.get("header"))
        x += "<w:tr>" + (f"<w:trPr>{t}</w:trPr>" if t else "")
        at = 0
        for c in r["c"]:
            d = c["a"]
            s = d.get("span", 1)
            y = width("tcW", d["w"]) if d.get("w") else width("tcW", [sum(a["grid"][at : at + s]), "dxa"])
            y += f'<w:gridSpan w:val="{s}"/>' if s > 1 else ""
            y += {"start": '<w:vMerge w:val="restart"/>', "on": "<w:vMerge/>"}.get(d.get("merge"), "")
            y += border("tcBorders", d["borders"]) if d.get("borders") else ""
            y += f'<w:shd w:val="clear" w:color="auto" w:fill="{d["cshd"]}"/>' if d.get("cshd") else ""
            y += "<w:noWrap/>" if d.get("noWrap") else ""
            y += margins("tcMar", d["mar"]) if d.get("mar") else ""
            y += f'<w:vAlign w:val="{d["valign"]}"/>' if d.get("valign") else ""
            x += f"<w:tc><w:tcPr>{y}</w:tcPr>{blocks(c['c'])}</w:tc>"
            at += s
        x += "</w:tr>"
    return x + "</w:tbl>"


def blocks(l, sect=""):
    """Paragraphs and tables. The last paragraph carries the section's properties, if any."""
    l = list(l)
    if not l or l[-1]["t"] != "p":  # Word needs a paragraph at the end of a cell, a header and a body
        l.append(dict(t="p", a={}, c=[]))
    return "".join(table(n) if n["t"] == "tbl" else f"<w:p>{ppr(n['a'], sect if n is l[-1] else '')}{''.join(map(run, n['c']))}</w:p>" for n in l)


def section(n, i):
    a = n["a"]
    x = "".join(
        f'<w:{e} w:type="{t}" r:id="{k}{i}"/>'
        for k, e, t in (
            ("hdr", "headerReference", "default"),
            ("hdr1", "headerReference", "first"),
            ("ftr", "footerReference", "default"),
            ("ftr1", "footerReference", "first"),
        )
        if n.get(k)
    )
    x += f'<w:type w:val="{a["type"]}"/>' if a.get("type") else ""
    w, h = a.get("paper", [12240, 15840])
    m = a.get("margins", [1440] * 4)
    x += f'<w:pgSz w:w="{w}" w:h="{h}"' + ' w:orient="landscape"' * (w > h) + "/>"
    x += f'<w:pgMar w:top="{m[0]}" w:right="{m[1]}" w:bottom="{m[2]}" w:left="{m[3]}" w:header="{a.get("header", 720)}" w:footer="{a.get("footer", 720)}" w:gutter="0"/>'
    x += f'<w:pgNumType w:start="{a["start"]}"/>' if a.get("start") else ""
    x += f'<w:cols w:num="{a["cols"][0]}" w:space="{a["cols"][1]}"/>' if a.get("cols") else ""
    x += "<w:titlePg/>" if n.get("hdr1") or n.get("ftr1") else ""
    x += '<w:docGrid w:linePitch="360"/>'
    return f"<w:sectPr>{x}</w:sectPr>"


GRID = {s: ["single", 4, 0] for s in ("top", "left", "bottom", "right", "insideH", "insideV")}


def styles(d):
    a = d["a"]
    base = dict(font=a.get("font", "Arial"), size=a.get("size", 22))
    x = f"<w:docDefaults><w:rPrDefault>{rpr(base | {k: a[k] for k in ('kern', 'lig') if k in a}).replace('</w:rPr>', '')}"
    x = (
        x.replace("<w14:", '<w:lang w:val="en-US" w:eastAsia="en-US" w:bidi="ar-SA"/><w14:')
        if a.get("lig")
        else x + '<w:lang w:val="en-US" w:eastAsia="en-US" w:bidi="ar-SA"/>'
    )
    x += f"</w:rPr></w:rPrDefault><w:pPrDefault>{ppr({k: a[k] for k in ('after', 'line') if k in a})}</w:pPrDefault></w:docDefaults>"
    x += '<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>'
    x += '<w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/></w:style>'
    x += '<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:uiPriority w:val="99"/><w:semiHidden/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/>'
    x += margins("tblCellMar", dict(top=0, left=108, bottom=0, right=108)) + "</w:tblPr></w:style>"
    for s in d["styles"]:
        b = s["a"]
        if s["t"] == "tstyle":
            x += f'<w:style w:type="table" w:styleId="{s["name"]}"><w:name w:val="Table Grid"/><w:basedOn w:val="TableNormal"/><w:uiPriority w:val="39"/>'
            x += f"{ppr({k: b[k] for k in ('after', 'line') if k in b})}<w:tblPr>{border('tblBorders', b['borders']) if b.get('borders') else ''}</w:tblPr></w:style>"
        else:
            x += f'<w:style w:type="paragraph" w:styleId="{s["name"]}"><w:name w:val="{NAMES.get(s["name"], s["name"])}"/><w:basedOn w:val="{b.get("based", "Normal")}"/><w:qFormat/>'
            x += ppr({k: v for k, v in b.items() if k != "based"}, mark=False) + rpr(b) + "</w:style>"
    return x


BULLETS = dict(Symbol="\uf0b7", Wingdings="\uf0a7")


def lists(d):
    x = ""
    for l in d["lists"]:
        x += f'<w:abstractNum w:abstractNumId="{l["n"]}"><w:multiLevelType w:val="hybridMultilevel"/>'
        for i, v in enumerate(l["lv"]):
            a = v["a"]
            x += f'<w:lvl w:ilvl="{i}"><w:start w:val="{a.get("start", 1)}"/><w:numFmt w:val="{a.get("fmt", "decimal")}"/>'
            x += f'<w:suff w:val="{a["suff"]}"/>' if a.get("suff") else ""
            x += f'<w:lvlText w:val="{escape(a.get("text") or (BULLETS.get(a.get("font"), "•") if a.get("fmt") == "bullet" else f"%{i + 1}."))}"/><w:lvlJc w:val="{a.get("ljc", "left")}"/>'
            x += ppr({k: a[k] for k in ("left", "hanging") if k in a}) + rpr(a) + "</w:lvl>"
        x += "</w:abstractNum>"
    return x + "".join(f'<w:num w:numId="{l["n"]}"><w:abstractNumId w:val="{l["n"]}"/></w:num>' for l in d["lists"])


@functools.cache
def picture(i):
    """Plain pictures, so that differences come from the layout and not from how Word compresses photos."""
    w, h = ((40, 30), (64, 64), (120, 20))[i]
    colours = (b"\xc0\x20\x20", b"\x20\x60\xc0", b"\x20\x90\x40", b"\xe0\xb0\x20")
    rows = b"".join(b"\0" + b"".join(colours[(x * 2 // w) + 2 * (y * 2 // h)] for x in range(w)) for y in range(h))
    chunk = lambda t, b: struct.pack(">I", len(b)) + t + b + struct.pack(">I", zlib.crc32(t + b))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


def docx(d):
    """The document as a DOCX file. The same tree always gives the same bytes."""
    main = "application/vnd.openxmlformats-officedocument.wordprocessingml."
    pack, rel = "http://schemas.openxmlformats.org/package/2006/", NS["r"] + "/"
    u = 'w:uri="http://schemas.microsoft.com/office/word"'
    mode = d["a"].get("mode", 15)
    names = ["overrideTableStyleFontSizeAndJustification", "enableOpenTypeFeatures", "doNotFlipMirrorIndents"] + ["differentiateMultirowTableHeaders"] * (
        mode == 15
    )
    compat = (
        f'<w:compat><w:compatSetting w:name="compatibilityMode" {u} w:val="{mode}"/>'
        + "".join(f'<w:compatSetting w:name="{n}" {u} w:val="1"/>' for n in names)
        + "</w:compat>"
    )
    body, extra = "", {}
    for i, s in enumerate(d["c"]):
        last = i == len(d["c"]) - 1
        body += blocks(s["c"], "" if last else section(s, i)) + (section(s, i) if last else "")
        for k in ("hdr", "hdr1", "ftr", "ftr1"):
            if s.get(k):
                extra[f"{k}{i}"] = f"<w:{k[:3]} {DECL}>{blocks(s[k])}</w:{k[:3]}>"
    linked = ["styles", "settings", "numbering"]
    images = sorted({n["a"].get("img", 0) for n in walk(d) if n["t"] == "pic"})
    pics = "".join(f'<Relationship Id="img{i}" Type="{rel}image" Target="media/{i}.png"/>' for i in images)
    rels = lambda x: f'<Relationships xmlns="{pack}relationships">{x}</Relationships>'
    part = lambda n, t: f'<Override PartName="/word/{n}.xml" ContentType="{main}{t}+xml"/>'
    kind = lambda k: "header" if k[0] == "h" else "footer"
    parts = {
        "[Content_Types].xml": f'<Types xmlns="{pack}content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="png" ContentType="image/png"/>'
        + '<Default Extension="xml" ContentType="application/xml"/>' + part("document", "document.main") + "".join(part(n, n) for n in linked) + "".join(part(k, kind(k)) for k in extra) + "</Types>",
        "_rels/.rels": rels(f'<Relationship Id="rId1" Type="{rel}officeDocument" Target="word/document.xml"/>'),
        "word/_rels/document.xml.rels": rels("".join(f'<Relationship Id="s{n}" Type="{rel}{n}" Target="{n}.xml"/>' for n in linked) + "".join(f'<Relationship Id="{k}" Type="{rel}{kind(k)}" Target="{k}.xml"/>' for k in extra) + pics),
        "word/document.xml": f"<w:document {DECL}><w:body>{body}</w:body></w:document>",
        "word/styles.xml": f"<w:styles {DECL}>{styles(d)}</w:styles>",
        "word/settings.xml": f'<w:settings {DECL}><w:defaultTabStop w:val="{d["a"].get("tabstop", 720)}"/><w:characterSpacingControl w:val="doNotCompress"/>{compat}</w:settings>',
        "word/numbering.xml": f"<w:numbering {DECL}>{lists(d)}</w:numbering>",
    }  # fmt: skip
    for k, x in extra.items():
        parts[f"word/{k}.xml"] = x
        if pics:
            parts[f"word/_rels/{k}.xml.rels"] = rels(pics)
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for n, t in parts.items():
            z.writestr(zipfile.ZipInfo(n, (2020, 1, 1, 0, 0, 0)), HEAD + t, zipfile.ZIP_DEFLATED)
        for i in images:
            z.writestr(zipfile.ZipInfo(f"word/media/{i}.png", (2020, 1, 1, 0, 0, 0)), picture(i))
    return out.getvalue()


# ---- random documents ---------------------------------------------------------------------------

FONTS = """Times New Roman|Calibri|Arial|Cambria|Verdana|Aptos|Arial Narrow|Calibri Light|Tahoma|Courier New|Segoe UI|Comic Sans MS|Garamond|
Arial Black|Century Gothic|Palatino Linotype|Bookman Old Style|Book Antiqua|Century|Trebuchet MS|Georgia|Consolas""".replace("\n", "").split("|")
NAMES = {f"Heading{i}": f"heading {i}" for i in range(1, 5)} | dict(ListParagraph="List Paragraph", BodyText="Body Text", NoSpacing="No Spacing", Title="Title", Subtitle="Subtitle", FootnoteText="footnote text", Quote="Quote", Header="header", Footer="footer")  # fmt: skip
WORD = """the of and to in is that for it with as was on be at by this have from or one had not but what all were when we there can an your which their
said if do will each about how up out them then she many some so these would other into has more her two like him see time could no make than first been its who
now people my made over did down only way find use may water long little very after words called just where most know get through back much before go good new
write our used me man too any day same right look think also around another came come work three word must because does part even place well such here take why
things help put years different away again off went old number great tell men say small every found still between name should home big give air line set own under
read last never us left end along while might next sound below saw something thought both few those always looked show large often together asked house world going
want school important until form food keep children feet land side without boy once animals life enough took sometimes four head above kind began almost live page
got earth need far hand high year mother light parts country father let night following picture being study second eyes soon times story boys since white days ever
paper hard near sentence better best across during today others however sure means knew try told young miles sun ways thing whole hear example heard several change
answer room sea against top turned learn point city play toward five using himself usually money seen car morning quality project management agreement information
department application requirements development organization services available financial responsible participants according evaluation January Monday Kovář""".split()
PLACES = "London Paris Berlin Vienna York Toronto Avery Wagner Taylor LLC Ltd. Ave. WHO UNESCO PDF VAT TOTAL AVAILABLE Yes No Mr. Dr. A B X".split()
LONG = "responsibilities interdisciplinary telecommunications misunderstanding characterization internationalization counterrevolutionaries Donaudampfschifffahrtsgesellschaft electroencephalographically".split()
ACCENTS = "café résumé naïve Zürich São façade München Łódź señor über Ångström première Dvořák año à è garçon".split()


def special(R):
    n = R.randint
    kind = R.choices("number price date url mail hyphen dash quote paren caps one long accent slash percent range apos sign time code".split(),
                     [14, 5, 7, 2, 1, 12, 7, 9, 9, 9, 6, 4, 8, 4, 4, 5, 8, 3, 2, 3])[0]  # fmt: skip
    w = lambda: R.choice(WORD)
    return {
        "number": lambda: R.choice([f"{n(0, 99)}", f"{n(1, 999)},{n(0, 999):03}", f"{n(0, 99)}.{n(0, 99)}", f"{n(1990, 2030)}", f"{n(1, 9)}.{n(1, 9)}.{n(1, 9)}"]),
        "price": lambda: R.choice([f"${n(1, 999)}.{n(0, 99):02}", f"€{n(1, 99)},{n(100, 999)}", f"£{n(1, 999)}", f"${n(1, 99)},{n(0, 999):03}.00"]),
        "date": lambda: R.choice([f"{n(1, 28)}/{n(1, 12)}/{n(2000, 2030)}", f"2026-{n(1, 12):02}-{n(1, 28):02}", f"{n(1, 28)} March {n(1990, 2030)}", f"{n(1, 28):02}.{n(1, 12):02}.2025"]),
        "url": lambda: R.choice(["https://www.example.org/", "www.example.com/", "http://example.net/a/"]) + "/".join(w() for _ in range(n(1, 4))) + R.choice(["", ".html", "?id=12&page=3", "-2026"]),
        "mail": lambda: f"{w()}.{w()}@example.com",
        "hyphen": lambda: R.choice(["well-known", "e-mail", "long-term", "up-to-date", "self-assessment", "co-operation", "non-profit", f"{w()}-{w()}", "T-shirt"]),
        "dash": lambda: R.choice(["–", "—", f"{w()}—{w()}", "-", f"{w()}–{w()}"]),
        "quote": lambda: R.choice([f"“{w()} {w()}”", f"“{w()}”", f'"{w()}"', f"‘{w()}’", f"“{w()},”"]),
        "paren": lambda: R.choice([f"({w()})", f"({w()} {w()} {w()})", f"({n(1, 99)})", f"[{n(1, 40)}]", "(s)", f"({R.choice(PLACES)})"]),
        "caps": lambda: R.choice(PLACES),
        "one": lambda: R.choice(["a", "I", "A", "x", "&", "/", "+", "b)"]),
        "long": lambda: R.choice(LONG),
        "accent": lambda: R.choice(ACCENTS),
        "slash": lambda: R.choice(["and/or", "he/she", f"{w()}/{w()}", "n/a", "24/7"]),
        "percent": lambda: R.choice([f"{n(1, 100)}%", f"{n(1, 99)}.{n(0, 9)} %"]),
        "range": lambda: R.choice([f"{n(1, 50)}–{n(51, 99)}", f"{n(1, 50)}-{n(51, 99)}", f"pp. {n(1, 50)}–{n(51, 99)}"]),
        "apos": lambda: R.choice(["it’s", "don’t", "company’s", "we’re", "employees’", "l’année", "can't"]),
        "sign": lambda: R.choice(["©", "™", "°C", "±", "×", "•", "…", "§", "½", "≥", "→"]),
        "time": lambda: R.choice([f"{n(0, 23)}:{n(0, 59):02}", f"{n(1, 12)} p.m.", f"{n(1, 12)}:30 AM"]),
        "code": lambda: R.choice([f"No. {n(1, 99)}", f"AB-{n(100, 9999)}", f"file_{n(1, 9)}.txt", f"#{n(1, 99)}", f"+1 555 {n(100, 999)} {n(1000, 9999)}"]),
    }[kind]()  # fmt: skip


def text(R, n, nbsp=False):
    """About n words with punctuation, like prose with many exceptions."""
    out, start = [], R.random() < 0.8
    for i in range(n):
        w = special(R) if R.random() < 0.16 else WORD[min(int(R.expovariate(1 / 90)), len(WORD) - 1)]
        if start:
            w = w[:1].upper() + w[1:]
        start = False
        if i < n - 1 and R.random() < 0.09 and w[-1].isalnum():
            w += R.choice([",", ",", ",", ";", ":"])
        elif w[-1].isalnum() and (R.random() < 0.07 or i == n - 1 and n > 4):
            w += R.choice("....?!")
            start = True
        out.append(w)
    s = " ".join(out)
    if nbsp and " " in s:
        p = R.choice([m.start() for m in re.finditer(" ", s)])
        s = s[:p] + "\u00a0" + s[p + 1 :]
    return s


@functools.cache
def census():
    """What each of the counted web documents uses: features and how much text has which value. No text, no names."""
    out = []
    for l in open(CORPUS + "/census/counts/web-docx.jsonl", encoding="utf-8"):
        r = json.loads(l)
        if r["ok"]:
            out.append((frozenset(r["feats"]), r["vals"]))
    return out


class Maker:
    """Writes a new document with the habits of one real document, so that features come together as they do in practice."""

    def __init__(self, seed):
        R = self.R = random.Random(seed)
        self.ids = 0
        latin = [r for r in census() if "script.latin" in r[0]]
        self.has, self.vals = R.choice(latin)

    def node(self, t, a=None, **k):
        self.ids += 1
        return dict(id=self.ids, t=t, a=a or {}, **k)

    def ch(self, p, feature=None):
        return self.R.random() < p and (feature is None or feature in self.has)

    def pick(self, name, ok=lambda k: True, default=None):
        """One of the document's values, the common ones more often."""
        v = {k: math.sqrt(n) for k, n in self.vals.get(name, {}).items() if ok(k)}
        return self.R.choices(list(v), list(v.values()))[0] if v else default

    def font(self):
        if self.ch(0.1):
            return self.R.choice(FONTS)
        return self.pick("font-latin", lambda f: f in FONTS) or self.R.choice(["Times New Roman", "Calibri", "Arial"])

    def size(self):
        return round(2 * float(self.pick("size", lambda s: 5 <= float(s) <= 48, "11")))

    def space(self, which):
        v = self.pick("space-" + which, lambda s: s == "auto" or float(s) <= 72, "0")
        return {which + "Auto": 1, which: 100} if v == "auto" else {which: round(20 * float(v))}

    def line(self):
        ok = lambda s: float(s[1:]) >= 0.7 if s[0] == "x" else float(s.split()[1]) >= (0 if s[0] == "a" else 8)
        v = self.pick("line", ok, "x1.00")
        return [round(240 * float(v[1:])), "auto"] if v[0] == "x" else [round(20 * float(v.split()[1])), v.split()[0]]

    def look(self, base=0.0):
        """Direct formatting of a run."""
        R, ch, a = self.R, self.ch, {}
        if ch(0.2, "text.bold"):
            a["b"] = 1
        if ch(0.15, "text.italic"):
            a["i"] = 1
        if ch(0.12, "text.underline"):
            a["u"] = "single" if ch(0.95) else R.choice(["double", "dotted", "thick"])
        if ch(0.2, "text.colour"):
            a["color"] = R.choice(["FF0000", "0563C1", "1F3864", "808080"])
        if ch(0.25, "text.mixed-fonts-in-paragraph"):
            a["font"] = self.font()
        if ch(0.25, "text.mixed-sizes-in-paragraph"):
            a["size"] = self.size()
        if ch(0.1, "text.all-caps"):
            a["caps"] = 1
        elif ch(0.1, "text.small-caps"):
            a["smallCaps"] = 1
        if ch(0.25, "text.spacing-condensed") or ch(0.25, "text.spacing-expanded"):
            a["spacing"] = round(20 * float(self.pick("charspacing", lambda v: -1 <= float(v) <= 5, "-0.1"))) or -2
        if ch(0.15, "text.scaled-width"):
            a["w"] = R.choice([80, 90, 95, 105, 120])
        if ch(0.2, "text.kerning"):
            a["kern"] = R.choice([0, 2, 24, 28, 32])
        if ch(0.1, "text.raised-or-lowered"):
            a["position"] = R.choice([-6, -4, 4, 6])
        if ch(0.1, "text.highlight"):
            a["highlight"] = "yellow"
        if ch(0.1, "text.shading"):
            a["shd"] = "D9D9D9"
        if ch(0.1, "text.superscript"):
            a["vert"] = "superscript"
        elif ch(0.1, "text.subscript"):
            a["vert"] = "subscript"
        if ch(0.03):
            a["strike"] = 1
        return a

    def runs(self, n):
        R, ch, out = self.R, self.ch, []
        parts = R.choice([1, 1, 1, 2, 3, 5]) if n > 1 else 1
        for i in range(parts):
            x = text(R, max(1, round(n / parts * R.uniform(0.4, 1.6))), ch(0.2, "text.no-break-space"))
            if ch(0.12, "text.line-break"):
                x += "\n"
            elif ch(0.12, "para.tab-default-stops") or ch(0.05):
                x += "\t"
            elif i < parts - 1 and ch(0.93):
                x += " "
            if ch(0.03, "text.page-break"):
                x = "\f" + x
            if ch(0.1, "text.soft-hyphen") and len(x) > 6:
                x = x[:4] + "\u00ad" + x[4:]
            out.append(self.node("r", self.look(), x=x))
        if ch(0.1, "object.inline-picture"):
            out.insert(R.randint(0, len(out)), self.picture())
        return out

    def picture(self):
        R = self.R
        return self.node("pic", dict(cx=R.randint(150, 5000), cy=R.randint(150, 3000), img=R.randint(0, 2)))

    def paragraph(self, n, where="body"):
        R, ch, a = self.R, self.ch, {}
        if self.names and ch(0.3 if where == "body" else 0.1):
            a["style"] = R.choice(self.names)
        if self.lists and ch(0.3 if where == "body" else 0.08):
            l = R.choice(self.lists)
            a["num"] = [l["n"], min(int(R.expovariate(1.5)), len(l["lv"]) - 1) if ch(1, "list.nested-level") else 0]
        jc = self.pick("align", lambda v: v in ("left", "center", "justify", "right"), "left")
        if jc != "left" and ch(0.8):
            a["jc"] = {"justify": "both"}.get(jc, jc)
        if ch(0.3, "para.space-before"):
            a |= self.space("before")
        if ch(0.3, "para.space-after"):
            a |= self.space("after")
        if ch(0.25):
            a["line"] = self.line()
        if ch(0.25, "para.indent-left"):
            a["left"] = R.choice([283, 360, 426, 567, 708, 720, 1080, 1440, R.randint(1, 2500)])
            if ch(0.15, "para.indent-negative"):
                a["left"] = -R.choice([108, 142, 284, 720])
        if ch(0.2, "para.indent-right"):
            a["right"] = R.choice([-142, 284, 567, 720, R.randint(1, 2000)])
        if ch(0.25, "para.indent-first-line"):
            a["first"] = R.choice([284, 360, 567, 708, 720, R.randint(1, 1500)])
        elif ch(0.2, "para.indent-hanging"):
            a["hanging"] = R.choice([284, 357, 360, 720])
        for k, f, p in (
            ("keepNext", "para.keep-with-next", 0.12),
            ("keepLines", "para.keep-lines", 0.15),
            ("contextual", "para.contextual-spacing", 0.2),
            ("pageBreakBefore", "para.page-break-before", 0.1),
        ):
            if ch(p, f):
                a[k] = 1
        if ch(0.3, "para.widow-control-off"):
            a["widowControl"] = 0
        kinds = [k for k in ("left", "center", "right") if f"para.tab-{k}" in self.has]
        if kinds and ch(0.25):
            kinds += ["decimal"] * ch(0.1)
            lead = lambda: R.choice(["dot", "underscore", "hyphen"]) if ch(0.4, "para.tab-leader") else "none"
            a["tabs"] = [
                [p, R.choice(kinds), lead()]
                for p in R.sample([720, 1134, 2268, 2835, 4536, 4680, 7088, 9072, 9360, R.randint(100, 9000)], R.choice([1, 1, 2, 3]))
            ]
        if ch(0.1, "para.border"):
            sides = R.choice([["bottom"], ["top"], ["top", "left", "bottom", "right"]])
            a["bdr"] = {s: [R.choice(["single"] * 4 + ["double"]), R.choice([4, 4, 6, 8, 12, 18]), R.choice([1, 1, 4, 0])] for s in sides}
        if ch(0.1, "para.shading"):
            a["pshd"] = R.choice(["F2F2F2", "D9E2F3"])
        kids = [] if n == 0 else self.runs(n)
        if a.get("tabs") and kids:
            for k in kids[: R.randint(1, 3)]:
                if k["t"] == "r":
                    k["x"] = k["x"].rstrip() + "\t"
            kids.append(self.node("r", self.look(), x=text(R, R.randint(1, 4))))
        if (not kids or ch(0.1)) and ch(0.3):
            a |= {"m_" + k: v for k, v in dict(size=self.size(), font=self.font(), b=1).items() if ch(0.5)}
        return self.node("p", a, c=kids)

    def table(self, room, where="body"):
        R, ch, a = self.R, self.ch, {}
        rows = R.choice([1, 2, 2, 3, 3, 4, 5, 8]) if where != "body" or ch(0.9) else R.randint(10, 45)
        cols = R.choice([1, 2, 2, 3, 3, 4, 5, 6])
        plain = ch(0.35)  # as Insert Table makes them
        if plain:
            a |= dict(style="TableGrid", w=[0, "auto"], grid=[room // cols] * cols)
        else:
            total = R.choice([room, room, room + 216, round(room * R.uniform(0.4, 1.1))])
            cut = sorted(R.uniform(0.6, 2) for _ in range(cols))
            R.shuffle(cut)
            a["grid"] = [max(300, round(total * c / sum(cut))) for c in cut]
            a["w"] = R.choice(
                [[0, "auto"]]
                + [[sum(a["grid"]), "dxa"]] * ("table.width-set" in self.has)
                + [[5000, "pct"], [R.randint(2500, 5000), "pct"]] * ("table.width-percent" in self.has)
            )
            if ch(0.45, "table.fixed-widths"):
                a["fixed"] = 1
            if ch(0.7, "table.borders"):
                if ch(0.5):
                    a["style"] = "TableGrid"
                else:
                    sz = R.choice([4, 4, 4, 6, 8, 12, 18])
                    a["borders"] = {s: [R.choice(["single"] * 7 + ["double", "nil"]), sz, 0] for s in GRID if ch(0.92)}
            if ch(0.4, "table.centered-or-right"):
                a["jc"] = R.choice(["center", "center", "right"])
            elif ch(0.4, "table.indent"):
                a["ind"] = R.choice([-108, 108, 0, 70, 5, 360, 720, -5, R.randint(-300, 1500)])
            if ch(0.4, "table.cell-margins-horizontal"):
                m = R.choice([0, 15, 70, 70, 100, 115, 142])
                a["mar"] = dict(left=m, right=m)
                if ch(0.5, "table.cell-margins-vertical"):
                    a["mar"] |= dict(top=R.choice([0, 28, 57, 100]), bottom=R.choice([0, 28, 57, 100]))
        out, down = [], {}
        for r in range(rows):
            b = {}
            if not plain or ch(0.1):
                if ch(0.35, "table.row-height-minimum"):
                    b["h"] = [R.choice([227, 284, 300, 340, 454, 567, 851, R.randint(100, 1500)]), "atLeast"]
                elif ch(0.4, "table.row-height-exact"):
                    b["h"] = [R.choice([284, 340, 400, 567, R.randint(250, 1000)]), "exact"]
                if ch(0.3, "table.row-not-split"):
                    b["cantSplit"] = 1
                if r == 0 and ch(0.6, "table.header-row"):
                    b["header"] = 1
            cells, c = [], 0
            while c < cols:
                d, s = {}, 1
                if down.get(c):
                    down[c] -= 1
                    d["merge"] = "on"
                elif c + 1 < cols and not down.get(c + 1) and ch(0.12, "table.merged-across"):
                    s = d["span"] = 2
                elif rows > r + 1 and ch(0.08, "table.merged-down"):
                    down[c] = R.randint(1, min(3, rows - r - 1))
                    d["merge"] = "start"
                if not plain:
                    if ch(0.1):
                        d["w"] = [0, "auto"]
                    elif a["w"][1] == "pct" and ch(0.7):
                        d["w"] = [round(5000 * sum(a["grid"][c : c + s]) / sum(a["grid"])), "pct"]
                    if ch(0.1, "table.cell-borders"):
                        d["borders"] = {
                            x: [R.choice(["single", "single", "nil", "double"]), R.choice([4, 4, 8, 12]), 0]
                            for x in ("top", "left", "bottom", "right")
                            if ch(0.5)
                        }
                        d["borders"] or d.pop("borders")
                    if ch(0.05, "table.cell-own-margins"):
                        d["mar"] = dict(left=R.choice([0, 57, 200]), right=R.choice([0, 57, 200]))
                    if ch(0.08, "table.no-wrap"):
                        d["noWrap"] = 1
                if ch(0.3, "table.cell-vertical-align"):
                    d["valign"] = R.choice(["center", "center", "bottom"])
                if ch(0.15 if r else 0.5, "table.shading"):
                    d["cshd"] = R.choice(["D9D9D9", "DBE5F1", "F2F2F2"])
                n = R.choice([0, 1, 1, 2, 3, 4, 6, 12, 25])
                body = [] if d.get("merge") == "on" else [self.paragraph(n, "cell") for _ in range(R.choice([1, 1, 1, 1, 2, 3]))]
                cells.append(self.node("tc", d, c=body))
                c += s
            out.append(self.node("tr", b, c=cells))
        return self.node("tbl", a, c=out)

    def running(self, room):
        """A header or footer."""
        R, ch = self.R, self.ch
        if ch(0.3, "page.header-table"):
            return [self.table(room, "running")]
        p = self.paragraph(R.choice([1, 2, 4, 8]), "running")
        if ch(0.6):
            p["a"]["style"] = "Header"
            self.running_style = True
        if ch(0.7, "field.page-number"):
            p["c"].append(self.node("field", x="PAGE"))
            if ch(0.6, "field.page-count"):
                p["c"] += [self.node("r", x=" / "), self.node("field", x="NUMPAGES")]
        return [p] + [self.paragraph(R.choice([0, 3]), "running")] * ch(0.2)

    def section(self, first, n):
        R, ch, a = self.R, self.ch, {}
        paper = self.pick("paper", lambda p: p != "other", "Letter")
        size = [11906, 16838] if paper.startswith("A4") else [8391, 11906] if paper.startswith("A5") else [12240, 15840]
        if size != [12240, 15840] or "landscape" in paper:
            a["paper"] = size[::-1] if "landscape" in paper else size
        m = self.pick("margins", lambda v: re.fullmatch(r"[\d.]+(/[\d.]+){3}", v) and all(14 <= float(x) <= 150 for x in v.split("/")), "72/72/72/72")
        m = [round(20 * float(x)) for x in m.split("/")]
        if m != [1440] * 4:
            a["margins"] = m
        if not first and ch(0.5, "page.continuous-section"):
            a["type"] = "continuous"
        if ch(0.6, "page.columns"):
            a["cols"] = [R.choice([2, 2, 2, 3]), R.choice([720, 708, 425])]
        if ch(0.15, "page.number-restart"):
            a["start"] = R.randint(1, 12)
        if ch(0.3, "page.header"):
            a["header"] = R.choice([283, 360, 425, 567, 708])
        if ch(0.3, "page.footer"):
            a["footer"] = R.choice([0, 283, 360, 567, 708])
        w = a.get("paper", [12240])[0] - sum(a.get("margins", [1440] * 4)[1::2])
        s = self.node("sect", a, c=[])
        if ch(0.85, "page.header"):
            s["hdr"] = self.running(w)
        if ch(0.85, "page.footer"):
            s["ftr"] = self.running(w)
        if ch(0.8, "page.different-first-header"):
            s[R.choice(["hdr1", "ftr1"])] = self.running(w)
        if a.get("cols"):
            w = (w - a["cols"][1] * (a["cols"][0] - 1)) // a["cols"][0]
        for _ in range(n):
            if ch(0.22, "table.any"):
                s["c"].append(self.table(w))
            else:
                s["c"].append(self.paragraph(0 if ch(0.12) else R.choice([1, 3, 6, 12, 20, 35, 60, 110])))
        return s

    def document(self):
        R, ch, a = self.R, self.ch, {}
        mode = self.pick("mode", default="15")
        if mode in ("14", "12", "11"):
            a["mode"] = int(mode)
        a["font"], a["size"] = self.font(), self.size()
        after = self.space("after").get("after")
        if after and "para.space-after" in self.has:
            a["after"] = after
        if (l := self.line()) != [240, "auto"]:
            a["line"] = l
        if ch(0.5, "text.kerning"):
            a["kern"] = 2
        if ch(0.5, "text.opentype-features"):
            a["lig"] = "standardContextual"
        if ch(0.4, "para.tab-default-stops"):
            a["tabstop"] = R.choice([708, 709, 567, 360])
        self.names, out = [], []
        # Word's own definitions, some of them changed.
        own = dict(
            Heading1=dict(keepNext=1, keepLines=1, before=240, after=0, font="Calibri Light", size=32, color="2F5496"),
            Heading2=dict(keepNext=1, keepLines=1, before=40, after=0, font="Calibri Light", size=26, color="2F5496"),
            Heading3=dict(keepNext=1, keepLines=1, before=40, after=0, font="Calibri Light", size=24, color="1F3763"),
            ListParagraph=dict(left=720, contextual=1), BodyText=dict(after=120), NoSpacing=dict(after=0, line=[240, "auto"]),
            Title=dict(after=0, line=[240, "auto"], contextual=1, font="Calibri Light", size=56, spacing=-10, kern=28),
            FootnoteText=dict(after=0, line=[240, "auto"], size=20), Quote=dict(before=200, after=160, jc="center", i=1, left=864, right=864),
        )  # fmt: skip
        used = {k.lower().replace(" ", "") for k in self.vals.get("style", {})}
        for k, v in own.items():
            if k.lower() in used or ch(0.04):
                v = dict(v)
                if ch(0.4):
                    v |= dict(font=self.font(), size=self.size())
                    v |= dict(b=1) if k.startswith("H") else {}
                self.names.append(k)
                out.append(self.node("pstyle", v, name=k))
        if self.names and ch(0.25):  # a style based on another
            out.append(self.node("pstyle", dict(based=self.names[-1]) | self.look() | self.space("before"), name="Custom"))
            self.names.append("Custom")
        self.lists = []
        formats = [f for f in self.vals.get("list-format", {}) if f in ("bullet", "decimal", "lowerLetter", "upperLetter", "lowerRoman", "upperRoman")]
        for i, f in enumerate(formats[:3]):
            lv = []
            for j in range(R.choice([1, 2, 3]) if "list.nested-level" in self.has else 1):
                g = f if j == 0 else R.choice(formats)
                b = dict(fmt=g, left=720 * (j + 1), hanging=360)
                if ch(0.3):
                    b |= dict(left=R.choice([360, 426, 567, 1080]) + 360 * j, hanging=R.choice([284, 360, 426, 720]))
                if g == "bullet":
                    b |= R.choice(
                        [
                            dict(text="\uf0b7", font="Symbol"),
                            dict(text="\uf0b7", font="Symbol"),
                            dict(text="o", font="Courier New"),
                            dict(text="\uf0a7", font="Wingdings"),
                            dict(text="-"),
                            dict(text="•"),
                        ]
                    )
                else:
                    b["text"] = R.choice(["%{}.", "%{}.", "%{})", "(%{})"]).format(j + 1)
                    if j and ch(0.8, "list.multilevel-number"):
                        b["text"] = "".join(f"%{k + 1}." for k in range(j + 1))
                if ch(0.7, "list.space-or-no-suffix"):
                    b["suff"] = R.choice(["space", "nothing"])
                if ch(0.7, "list.label-right-or-centered"):
                    b["ljc"] = R.choice(["right", "center"])
                if ch(0.1):
                    b["b"] = 1
                lv.append(self.node("level", b))
            self.lists.append(self.node("list", n=i + 1, lv=lv))
        d = self.node("doc", a, styles=out, lists=self.lists)
        total = R.choice([1, 2, 3, 4, 5, 6, 8, 10, 14, 30, 60])
        parts = R.choice([2, 2, 3]) if "page.several-sections" in self.has else 1
        d["c"] = [self.section(i == 0, max(1, total // parts)) for i in range(parts)]
        if ch(0.3):
            d["c"][0]["a"].pop("start", None)
        d["styles"].append(self.node("pstyle", dict(tabs=[[4680, "center", "none"], [9360, "right", "none"]], after=0, line=[240, "auto"]), name="Header"))
        d["styles"].append(self.node("tstyle", dict(borders=copy.deepcopy(GRID), after=0, line=[240, "auto"]), name="TableGrid"))
        return tidy(d)


def make(seed):
    return Maker(seed).document()


# ---- shrinking ----------------------------------------------------------------------------------


def tidy(d):
    """Removes what nothing refers to any more, and mends what would no longer be a document that Word writes."""
    if not d["c"]:
        d["c"] = [dict(id=max(n["id"] for n in walk(d)) + 1, t="sect", a={}, c=[])]
    used = {n["a"].get("style") for s in d["c"] for n in walk(s)}
    keep = lambda s: s["name"] in used or any(s["name"] == t["a"].get("based") and keep(t) for t in d["styles"])
    d["styles"] = [s for s in d["styles"] if keep(s)]
    names = {s["name"] for s in d["styles"]}
    nums = {l["n"]: len(l["lv"]) for l in d["lists"]}
    for n in walk(d):
        a = n["a"]
        if a.get("style") and a["style"] not in names:
            del a["style"]
        if a.get("based") and a["based"] not in names:
            del a["based"]
        if a.get("num"):
            if not nums.get(a["num"][0]):
                del a["num"]
            else:
                a["num"][1] = min(a["num"][1], nums[a["num"][0]] - 1)
        for k in [k for k, v in a.items() if v in ({}, []) or v is None]:
            del a[k]
        if n["t"] == "tbl":
            above = {}
            n["c"] = [r for r in n["c"] if r["c"]]
            for r in n["c"]:
                at, now = 0, {}
                for c in r["c"]:
                    b, s = c["a"], c["a"].get("span", 1)
                    if b.get("merge") == "on" and above.get(at) != s:
                        del b["merge"]
                    if b.get("merge"):
                        now[at] = s
                    at += s
                above = now
    for n in walk(d):
        for k in ("c", "hdr", "ftr", "hdr1", "ftr1"):
            if k in n:
                n[k] = [x for x in n[k] if not (x["t"] == "tbl" and not x["c"] or x["t"] == "r" and not x["x"])]
                if k != "c" and not n[k]:
                    del n[k]
    lists = {n["a"]["num"][0] for s in d["c"] for n in walk(s) if n["a"].get("num")} | {s["a"]["num"][0] for s in d["styles"] if s["a"].get("num")}
    d["lists"] = [l for l in d["lists"] if l["n"] in lists]
    return d


def tokens(x):
    """Words with the spaces after them, breaks and tabs by themselves."""
    return re.findall(r"[\t\n\f\v]|[^ \t\n\f\v]+ *| +", x)


# The plainest value of a property that has to stay.
PLAIN = dict(size=22, m_size=22, before=200, after=200, left=720, right=720, first=360, hanging=360, kern=2, spacing=20, position=6, w=90,
             ind=360, tabstop=720, color="FF0000", header=720, footer=720, cx=1440, cy=720, img=0, start=1, u="single")  # fmt: skip
FIXED = {("tbl", "grid"), ("pic", "cx"), ("pic", "cy")}  # can't be deleted


def edits(d, phase):
    """The smallest steps of one kind that make the document simpler. Each is [action, node, ...]."""
    out = []
    for n in walk(d):
        i, t, a = n["id"], n["t"], n["a"]
        if phase == "blocks":
            if t == "sect":
                out += [["del", c["id"]] for k in ("hdr", "hdr1", "ftr", "ftr1", "c") for c in n.get(k, ())]
                if len(d["c"]) > 1:
                    out.append(["join" if n is not d["c"][0] else "del", i])
        elif phase == "inside":
            if t == "tbl":
                out += [["del", r["id"]] for r in n["c"]] if len(n["c"]) > 1 else []
                out += [["col", i, j] for j in range(len(a["grid"]))] if len(a["grid"]) > 1 else []
            elif t in ("tc", "p"):
                out += [["del", c["id"]] for c in n["c"]]
            elif t == "list" and len(n["lv"]) > 1:
                out.append(["del", n["lv"][-1]["id"]])
        elif phase == "lift":  # does it need the table, header or footer it is in?
            if t == "sect":
                out += [["lift", c["id"]] for k in ("hdr", "hdr1", "ftr", "ftr1") for c in n.get(k, ())]
            if t in ("sect", "tc"):
                out += [["lift", c["id"]] for c in n["c"] if c["t"] == "tbl"]
        elif phase == "words" and t == "r":
            out += [["word", i, j] for j in range(len(tokens(n["x"])))]
        elif phase == "settings":
            for k, v in a.items():
                if (t, k) in FIXED:
                    continue
                out.append(["unset", i, k])
                if isinstance(v, dict) and len(v) > 1 or k == "tabs" and len(v) > 1:
                    out += [["part", i, k, x] for x in (v if isinstance(v, dict) else range(len(v)))]
        elif phase == "values":
            for k, v in a.items():
                if k in PLAIN and v != PLAIN[k] and isinstance(v, type(PLAIN[k])) and (v or k != "kern"):
                    out.append(["set", i, k, PLAIN[k]])
                elif k == "line" and v[1] == "auto" and v[0] != 360:
                    out.append(["set", i, k, [360, "auto"]])
                elif k == "line" and v[1] != "auto" and v[0] != 400:
                    out.append(["set", i, k, [400, v[1]]])
                elif k == "margins" and len(set(v)) > 1:
                    out.append(["set", i, k, [1000] * 4])
                elif k == "h" and v[0] != 600:
                    out.append(["set", i, k, [600, v[1]]])
                elif k in ("borders", "bdr") and any(s != ["single", 4, s[2]] for s in v.values()):
                    out.append(["set", i, k, {x: ["single", 4, s[2]] for x, s in v.items()}])
                elif k == "grid" and any(w % 500 for w in v):
                    out.append(["set", i, k, [max(500, round(w / 500) * 500) for w in v]])
                elif k == "tabs" and any(s[0] != 1440 * (j + 1) or s[2] != "none" for j, s in enumerate(sorted(v))):
                    out.append(["set", i, k, [[1440 * (j + 1), s[1], "none"] for j, s in enumerate(sorted(v))]])
            if t == "r":
                for j, w in enumerate(tokens(n["x"])):
                    if w.strip() and w.strip().strip("n"):
                        out.append(["plain", i, j])
    return out


def apply(d, todo):
    """A new document with these steps taken. Steps on nodes that are gone don't matter."""
    d = copy.deepcopy(d)
    at = {n["id"]: n for n in walk(d)}
    gone, words = set(), collections.defaultdict(dict)
    for e in sorted(todo, key=lambda e: (e[0] == "col", -e[2] if e[0] == "col" else 0)):
        n = at.get(e[1])
        if e[0] in ("del", "join"):
            gone.add(e[1])
        if e[0] == "lift":
            if n["t"] == "tbl":
                l = next(x[k] for x in at.values() for k in KIDS if any(c is n for c in x.get(k, ())))
                i = next(i for i, c in enumerate(l) if c is n)
                l[i : i + 1] = [x for r in n["c"] for c in r["c"] for x in c["c"]]
            else:
                s, k = next((x, k) for x in d["c"] for k in ("hdr", "hdr1", "ftr", "ftr1") if any(c is n for c in x.get(k, ())))
                s[k] = [c for c in s[k] if c is not n]
                s["c"].append(n)
        elif e[0] == "join":  # the section's content goes to the one before
            i = next(i for i, s in enumerate(d["c"]) if s is n)
            while i and d["c"][i - 1]["id"] in gone:
                i -= 1
            if i:
                d["c"][i - 1]["c"] += n["c"]
        elif e[0] == "unset":
            v = n["a"].pop(e[2], None)
            if e[2] == "span" and v:  # the merged cell becomes single ones
                row = next(r for r in at.values() if r["t"] == "tr" and any(c is n for c in r["c"]))
                i = next(i for i, c in enumerate(row["c"]) if c is n)
                row["c"][i + 1 : i + 1] = [dict(id=max(at) + 1 + j, t="tc", a={}, c=[]) for j in range(v - 1)]
                at |= {c["id"]: c for c in row["c"]}
        elif e[0] == "set":
            n["a"][e[2]] = copy.deepcopy(e[3])
        elif e[0] in ("word", "plain"):
            words[e[1]][e[2]] = e[0]
        elif e[0] == "col" and len(n["a"]["grid"]) > 1:
            n["a"]["grid"].pop(e[2])
            for r in n["c"]:
                p = 0
                for c in r["c"]:
                    s = c["a"].get("span", 1)
                    if p <= e[2] < p + s:
                        if s == 1:
                            r["c"].remove(c)
                        elif s == 2:
                            del c["a"]["span"]
                        else:
                            c["a"]["span"] = s - 1
                        break
                    p += s
    parts = collections.defaultdict(set)
    for e in todo:
        if e[0] == "part":
            parts[e[1], e[2]].add(e[3])
    for (i, k), x in parts.items():
        v = at[i]["a"].get(k)
        if isinstance(v, dict):
            at[i]["a"][k] = {s: y for s, y in v.items() if s not in x}
        elif v:
            at[i]["a"][k] = [y for j, y in enumerate(v) if j not in x]
    for i, w in words.items():
        out = ""
        for j, x in enumerate(tokens(at[i]["x"])):
            if w.get(j) != "word":
                out += re.sub(r"[^ ]", "n", x) if w.get(j) == "plain" else x
        at[i]["x"] = out
    for n in walk(d):
        for k in KIDS:
            if k in n:
                n[k] = [c for c in n[k] if c["id"] not in gone]
    return tidy(d)


def size(d):
    """How much is left: {paragraphs, runs, words, settings}."""
    ns = list(walk(d))
    return dict(
        paragraphs=sum(n["t"] == "p" for n in ns),
        runs=sum(n["t"] in ("r", "field", "pic") for n in ns),
        words=sum(len(tokens(n["x"])) for n in ns if n["t"] == "r"),
        settings=sum(len(n["a"]) for n in ns) + sum(len(n["c"]) for n in ns if n["t"] == "tbl"),
    )


def weight(d):
    s = size(d)
    odd = sum(1 for n in walk(d) for k, v in n["a"].items() if k in PLAIN and v != PLAIN[k])
    letters = sum(len(re.sub("[n ]", "", n["x"])) for n in walk(d) if n["t"] == "r")
    around = sum(n["t"] == "tbl" for n in walk(d)) + sum(len(n.get(k, ())) for n in d["c"] for k in ("hdr", "hdr1", "ftr", "ftr1"))
    return 4 * around + 6 * s["paragraphs"] + 3 * s["runs"] + s["words"] + 3 * s["settings"] + odd + letters / 50


PHASES = "blocks", "inside", "lift", "words", "settings", "values"


class Shrink:
    """One difference on its way to the smallest document. The state is plain data, so a run can stop at any time.

    Each round proposes many documents at once, because Word is the slow part: every part removed, and every part kept
    alone. When several removals work separately, the next round tries them together."""

    def __init__(self, s):
        self.s = s

    @staticmethod
    def new(doc, sig, **k):
        return Shrink(dict(doc=doc, sig=sig, first=size(doc), phase=0, parts=WIDE, merge=None, changed=False, rounds=0, tried=0, state="open", **k))

    def split(self, l, n):
        n = min(n, len(l))
        return [l[len(l) * i // n : len(l) * (i + 1) // n] for i in range(n)]

    def plan(self):
        """[(steps, kind)] to try next, or None when nothing is left to try."""
        s = self.s
        if s.get("rest"):
            return [(s["rest"], "rest")]
        while s["phase"] < len(PHASES):
            if s["merge"]:
                m = s["merge"]
                out = [sum(m, [])]
                if len(m) > 2:
                    out += [sum(x, []) for x in self.split(m, 3)] if len(m) > 3 else []
                    out += [sum((y for j, y in enumerate(m) if j != i), []) for i in range(len(m))][:WIDE]
                return [(x, "merge") for x in out]
            l = edits(s["doc"], PHASES[s["phase"]])
            if l:
                cut = self.split(l, s["parts"])
                out = [(l, "all")] + ([(x, "drop") for x in cut] if len(cut) > 1 else [])
                if 2 < len(cut) <= WIDE and PHASES[s["phase"]] != "values":
                    out += [(sum((y for j, y in enumerate(cut) if j != i), []), "keep") for i in range(len(cut))]
                return out
            self.next()
        if s["changed"]:
            s.update(phase=0, parts=WIDE, changed=False)
            return self.plan()
        return None

    def next(self):
        self.s.update(phase=self.s["phase"] + 1, parts=WIDE)

    def advance(self, tried):
        """tried: [(steps, kind, document, does it still show the difference?)]"""
        s = self.s
        s["rounds"] += 1
        s["tried"] += len(tried)
        if s.get("rest"):
            s["rest"] = None
            if tried[0][3]:
                s["doc"] = tried[0][2]
            else:
                s["state"] = "explained"
            return
        good = sorted((weight(d), i) for i, (_, _, d, ok) in enumerate(tried) if ok and weight(d) < weight(s["doc"]))
        if s["merge"]:
            back = s.pop("single")
            s["merge"] = None
            s["doc"] = tried[good[0][1]][2] if good and good[0][0] < weight(back) else back
            s["changed"] = True
            return
        if not good:
            n = len(edits(s["doc"], PHASES[s["phase"]]))
            n = n if PHASES[s["phase"]] == "settings" else min(n, 4 * WIDE)  # long text isn't worth a try per word
            if s["parts"] < n:
                s["parts"] = n if n <= 2 * WIDE else min(n, s["parts"] * 4)
            else:
                self.next()
            return
        best = tried[good[0][1]]
        drops = [tried[i][0] for _, i in good if tried[i][1] == "drop"]
        s["changed"] = True
        if len(drops) > 1 and best[1] == "drop":
            s["merge"], s["single"] = drops, best[2]
        else:
            s["doc"] = best[2]


# ---- comparing ----------------------------------------------------------------------------------


def small(v):
    """Below half a printer dot, something is written differently; up to two dots, rounded differently; else laid out differently."""
    return "tiny" if abs(v) < 0.055 else "small" if abs(v) <= 0.25 else "large"


def wrong_font(a, b):
    a, b = (re.sub("([-,]|PS|MT|Bold|Italic|Oblique|Regular|Roman)+$", "", x) for x in (a, b))
    return "font style" if a == b else "font family"


def signs(r):
    """The kinds of difference in exact.py's result: {kind: example}. Two documents show the same difference if they share one."""
    if "error" in r:
        return {"comparison fails": r["error"]}
    out = {}
    for c in r["causes"]:
        k, w, q = c["kind"], c["word"], c["quire"]
        if "moved with the text" in k or not c["count"]:
            continue
        if k in ("page", "page count"):
            k = "page break"
        elif k.endswith(" position"):
            d = [y - x for x, y in zip(w, q)]
            across, down = max(abs(d[0]), abs(d[2])), max(abs(d[1]), abs(d[3]))
            k += " across" if across >= down else " down"
            k += " " + small(max(across, down))
        elif k == "font":
            k = wrong_font(w, q)
        elif k in ("line height or spacing", "baseline", "line start", "advance", "size"):
            k += " " + small(c["by"])
        out.setdefault(k, f"page {c['page']}{', ' + repr(c['where']) if c['where'] else ''}: Word {w}, Quire {q}, x{c['count']}")
    if not out and r["layout"]:
        for t in r["pixels"].values():
            for k, n in t["why"].items():
                k = "colour rounding" if k == "unexplained" and t["step"] <= 1 else k
                out[f"pixels {k}"] = f"{n} pixels, by up to {t['step']}/255"
    return out


def compare(a):
    """In a process of its own: (document, {kind: example}, pages in Word)."""
    import exact

    k, word, quire = a
    if not os.path.exists(quire):
        return k, {"Quire fails": "no PDF"}, 0
    exact.pymupdf.TOOLS.set_aa_level(8)
    exact.pymupdf.TOOLS.mupdf_display_errors(False)
    try:
        r = exact.compare(word, quire, ())
        if r["layout"]:
            r = exact.compare(word, quire, (150,))
    except Exception as e:
        r = dict(error=f"{type(e).__name__}: {e}")
    return k, signs(r), r.get("pages", [0])[0]


def digest(b):
    return hashlib.sha256(b).hexdigest()


def load(path, default=None):
    try:
        with open(path) as f:
            return json.load(f)
    except FileNotFoundError:
        return default


WRITTEN = [0]  # bytes put on disk


def put(path, b, mode="wb"):
    """Writes a file at once, or adds to one."""
    b = b.encode() if isinstance(b, str) else b
    with open(path + ".new" * (mode == "wb"), mode) as f:
        f.write(b)
    if mode == "wb":
        os.replace(path + ".new", path)
    if path.startswith(HOME):
        WRITTEN[0] += len(b)


def save(path, v):
    put(path, json.dumps(v, ensure_ascii=False))


def add(path, v):
    put(path, json.dumps(v, ensure_ascii=False) + "\n", "ab")


def rows(path):
    try:
        with open(path) as f:
            return [json.loads(l) for l in f if l.endswith("\n")]
    except FileNotFoundError:
        return []


class Lab:
    """Word's and Quire's PDFs for documents, by the hash of the DOCX."""

    def __init__(self, cli, log=lambda r: None):
        self.cli, self.log = cli, log
        self.word = TEMP + "/word"
        os.makedirs(self.word, exist_ok=True)

    def has(self, k):
        return os.path.exists(f"{self.word}/{k}.pdf") or os.path.exists(f"{self.word}/{k}.failed")

    def ask(self, docs):
        """Word's PDFs for {hash: DOCX}, at most BATCH of them. Holds the lock everyone shares, for this batch only."""
        assert len(docs) <= BATCH
        with tempfile.TemporaryDirectory(prefix="find-", dir=TEMP) as t:
            for k, b in docs.items():
                with open(f"{t}/{k}.docx", "wb") as f:
                    f.write(b)
            t0 = time.time()
            with open(CORPUS + "/swarm/locks/word.0", "w") as l:
                fcntl.flock(l, fcntl.LOCK_EX)
                t1 = time.time()
                r = subprocess.run([HERE + "/word-render-remote.sh", "windows", t, "", "60"], capture_output=True, text=True, env=dict(os.environ, POLL="1"), start_new_session=True)
                b = os.path.basename(t)
                subprocess.run(
                    ["ssh", "-o", "LogLevel=ERROR", "windows", f"Remove-Item -Recurse -Force 'C:\\quire\\{b}'; schtasks /Delete /F /TN QuireRender-{b}"],
                    capture_output=True,
                )
            t2 = time.time()
            built = load(t + "/word-build.json")
            want = load(HERE + "/environment.json")["outside"]
            if r.returncode or not built:
                raise SystemExit("Word didn't answer: " + (r.stderr or r.stdout)[-600:])
            if any(built[x] != want[x] for x in ("word", "windows")):
                raise SystemExit(f"this is another Word: {built['word']} on {built['windows']}")
            bad = (
                {l.split("\t")[0] for l in open(t + "/word-render.failed", encoding="utf-8", errors="replace")}
                if os.path.exists(t + "/word-render.failed")
                else set()
            )
            got = 0
            for k in docs:
                if os.path.exists(f"{t}/{k}.word.pdf"):
                    shutil.copyfile(f"{t}/{k}.word.pdf", f"{self.word}/{k}.new")
                    os.replace(f"{self.word}/{k}.new", f"{self.word}/{k}.pdf")
                    got += 1
                elif k + ".docx" in bad:  # else it was interrupted: ask again next time
                    open(f"{self.word}/{k}.failed", "w").close()
        self.log(dict(at=round(t0), waited=round(t1 - t0, 1), word=round(t2 - t1, 1), docs=len(docs), pdfs=got))
        time.sleep(3)  # someone else's turn

    def compare(self, docs, keep=None):
        """{hash: ({kind: example}, pages)} for documents that Word has printed. None if Word couldn't open one."""
        import exact

        out = {k: None for k in docs if not os.path.exists(f"{self.word}/{k}.pdf")}
        with tempfile.TemporaryDirectory(prefix="find-", dir=TEMP) as t:
            todo = [k for k in docs if k not in out]
            for k in todo:
                with open(f"{t}/{k}.docx", "wb") as f:
                    f.write(docs[k])
            exact.quire_pdfs(self.cli, [(f"{t}/{k}.docx", f"{t}/{k}.pdf") for k in todo])
            with ProcessPoolExecutor(6) as ex:
                for k, s, pages in ex.map(compare, [(k, f"{self.word}/{k}.pdf", f"{t}/{k}.pdf") for k in todo], chunksize=4):
                    out[k] = s, pages
            if keep:
                for k in todo:
                    if os.path.exists(f"{t}/{k}.pdf"):
                        shutil.copyfile(f"{t}/{k}.pdf", keep)
        return out


# ---- groups -------------------------------------------------------------------------------------

# What a property means in docs/features.md. Weak ones say little about the cause when others are left.
NAMED = {
    "p": dict(keepNext="para.keep-with-next", keepLines="para.keep-lines", pageBreakBefore="para.page-break-before", bdr="para.border", pshd="para.shading",
              before="para.space-before", after="para.space-after", beforeAuto="para.space-auto", afterAuto="para.space-auto", right="para.indent-right",
              first="para.indent-first-line", hanging="para.indent-hanging", contextual="para.contextual-spacing", widowControl="para.widow-control-off"),
    "r": dict(b="text.bold", i="text.italic", caps="text.all-caps", smallCaps="text.small-caps", color="text.colour", kern="text.kerning", w="text.scaled-width",
              position="text.raised-or-lowered", highlight="text.highlight", shd="text.shading", lig="text.opentype-features"),
    "tbl": dict(ind="table.indent", jc="table.centered-or-right", borders="table.borders", fixed="table.fixed-widths", mar="table.cell-margins-horizontal"),
    "tr": dict(cantSplit="table.row-not-split", header="table.header-row"),
    "tc": dict(span="table.merged-across", borders="table.cell-borders", noWrap="table.no-wrap", valign="table.cell-vertical-align", cshd="table.shading",
               mar="table.cell-own-margins"),
    "sect": dict(cols="page.columns", start="page.number-restart"),
}  # fmt: skip
WEAK = re.compile(r"font |size$|text: |mixed|style$|margins$|page.A4|page.landscape|header distance|script\.|text\.(bold|italic|colour)$|several ")


def traits(d, pages=1):
    """The features left in a document, in the words of docs/features.md where it has one."""
    out = set()
    styles = {s["name"]: s for s in d["styles"]}
    levels = {l["n"]: l["lv"] for l in d["lists"]}
    fonts, sizes = set(), set()

    def common(a, pre=""):
        for k, v in a.items():
            if pre and not k.startswith(pre):
                continue
            k = k[len(pre) :]
            if k in NAMED["r"] and v:
                out.add(NAMED["r"][k])
            elif k == "u":
                out.add("text.underline" if v == "single" else "text.underline-other")
            elif k == "strike":
                out.add("strikethrough")
            elif k == "vert":
                out.add("text." + v)
            elif k == "spacing" and v:
                out.add("text.spacing-" + ("condensed" if v < 0 else "expanded"))
            elif k == "font":
                fonts.add(v)
                if v != "Arial":
                    out.add("font " + v)
            elif k == "size":
                sizes.add(v)
                if v != 22:
                    out.add("size")

    def para(a):
        for k, v in a.items():
            if k in NAMED["p"] and (v or k == "widowControl") and not (k == "widowControl" and v):
                out.add(NAMED["p"][k])
            elif k == "jc":
                out.add("para.align-" + {"both": "justify"}.get(v, v))
            elif k == "left" and v:
                out.add("para.indent-" + ("negative" if v < 0 else "left"))
            elif k == "line" and v != [240, "auto"]:
                out.add({"auto": "para.line-multiple", "exact": "para.line-exact", "atLeast": "para.line-at-least"}[v[1]])
            elif k == "tabs":
                out.update("para.tab-leader" if t[2] != "none" else "para.tab-" + t[1] for t in v)

    common({k: v for k, v in d["a"].items() if k in ("font", "size", "kern", "lig")})
    para({k: v for k, v in d["a"].items() if k in ("after", "line")})
    if d["a"].get("mode"):
        out.add(f"mode.{d['a']['mode']}")
    if d["a"].get("tabstop"):
        out.add("para.tab-default-stops")
    if len(d["c"]) > 1:
        out.add("page.several-sections")

    def visit(n, where):
        t, a = n["t"], n["a"]
        if a.get("style"):
            chain, s = [], styles.get(a["style"])
            while s:
                chain.append(s)
                s = styles.get(s["a"].get("based"))
            for s in chain:
                if s["t"] == "tstyle":
                    out.update(["table.borders"] if s["a"].get("borders") else [])
                    para({k: v for k, v in s["a"].items() if k in ("after", "line")})
                else:
                    out.add("style")
                    common(s["a"])
                    para(s["a"])
        if t == "p":
            para(a), common(a, "m_")
            if a.get("num"):
                v = levels[a["num"][0]][a["num"][1]]["a"]
                f = v.get("fmt", "decimal")
                out.add({"bullet": "list.bullet", "decimal": "list.number"}.get(f, "list.letters-or-roman"))
                if a["num"][1]:
                    out.add("list.nested-level")
                if v.get("suff"):
                    out.add("list.space-or-no-suffix")
                if v.get("ljc"):
                    out.add("list.label-right-or-centered")
                common({k: x for k, x in v.items() if not (k == "font" and x in ("Symbol", "Wingdings", "Courier New"))})
            if not n["c"]:
                out.add("para.empty")
            looks = {json.dumps({k: v for k, v in r["a"].items() if k in ("font", "size", "b", "i")}, sort_keys=True) for r in n["c"] if r["t"] == "r"}
            if len(looks) > 1:
                out.add("mixed runs")
        elif t in ("r", "field"):
            common(a)
            if t == "field":
                out.add("field.page-count" if n["x"] == "NUMPAGES" else "field.page-number")
        elif t == "pic":
            out.add("object.inline-picture")
        elif t in ("tr", "tc", "tbl"):
            out.add("table.any")
            out.update(f for k, f in NAMED[t].items() if a.get(k))
            if t == "tbl" and (w := a.get("w")) and w[1] != "auto":
                out.add("table.width-percent" if w[1] == "pct" else "table.width-set")
            if t == "tr" and a.get("h"):
                out.add("table.row-height-" + ("exact" if a["h"][1] == "exact" else "minimum"))
            if t == "tc" and a.get("merge"):
                out.add("table.merged-down")
            if t == "tc" and a.get("w"):
                out.add("cell width " + a["w"][1])
            if t == "tbl" and len(n["c"]) > 1:
                out.add("several rows")
            if t == "tbl" and len(a["grid"]) > 1:
                out.add("several columns")
        elif t == "sect":
            out.update(f for k, f in NAMED[t].items() if a.get(k))
            if p := a.get("paper"):
                out.add("page.A4" if 11906 in p else "page.other-size")
                out.update(["page.landscape"] if p[0] > p[1] else [])
            if a.get("margins"):
                out.add("margins")
            if a.get("header") is not None or a.get("footer") is not None:
                out.add("header distance")
            if a.get("type"):
                out.add("page.continuous-section")
            for k, f in (("hdr", "page.header"), ("ftr", "page.footer"), ("hdr1", "page.different-first-header"), ("ftr1", "page.different-first-header")):
                out.update([f] if n.get(k) else [])
        for k in KIDS:
            for c in n.get(k, ()):
                visit(c, where)

    x = ""
    for s in d["c"]:
        visit(s, "")
        x += "".join(n["x"] for n in walk(s) if n["t"] == "r")
    for pattern, name in (("\t", "tab"), ("\n", "text.line-break"), ("\f", "text.page-break"), ("\u00a0", "text.no-break-space"), ("[\u2010\u2011-]", "text: hyphen"), ("[\u2012-\u2015]", "text: dash"),
                          ("\u00ad", "text.soft-hyphen"), (r"\d", "text: digits"), ("[\u00c0-\u024f]", "script.latin-accented"), ("[“”‘’\"']", "text: quotes"),
                          (r"[/@&#%_+=$£€]", "text: signs"), ("[©™°±×•…§½≥→]", "script.symbol"), (r"[().,;:?!\[\]]", "text: punctuation"),
                          (r"\S{16}", "text: long word"), ("[A-Z]", "text: capitals")):  # fmt: skip
        if re.search(pattern, x):
            out.add(name)
    if len(fonts) > 1:
        out.add("mixed fonts")
    if pages > 1:
        out.add("several pages")
    return out


def family(sig):
    """Kinds that one cause can produce, depending on the text around it."""
    if re.match("line break|line start|advance|missing glyph|extra glyph", sig):
        return "text across"
    if re.match("line height|baseline|page break", sig):
        return "text down"
    if re.match("(missing |extra )?(line|fill)( |$)", sig):
        return "lines and fills"
    if re.match("(missing |extra )?(image|shape)|pen", sig):
        return "pictures and shapes"
    return sig.split()[0]


@functools.cache
def sample():
    """The features of 400 random documents, for what the census doesn't count."""
    return [traits(make(f"sample/{i}")) for i in range(400)]


def common_in(t):
    """The share of real documents that use all of these together. What the census lacks is taken from random documents."""
    rs = census()
    known = {x for x in t if any(x in f for f, _ in rs) or x.startswith("font ")}
    share = sum(all(x[5:] in v.get("font-latin", {}) if x.startswith("font ") else x in f for x in known) for f, v in rs) / len(rs)
    with_ = [x for x in sample() if known <= x]
    return share * sum(set(t) <= x for x in with_) / len(with_) if with_ and known != set(t) else share


def strong(t):
    s = {x for x in t if not WEAK.match(x)}
    return s or set(t)


def covers(k, d):
    """Does an entry of find-known.json explain this? Only if nothing is left that it doesn't mention."""
    t = strong(d["traits"])
    rest = t - set(k["with"]) - set(k["also"])
    if k.get("font"):
        rest = {x for x in rest if not WEAK.match(x)}
    return bool(re.search(k["kind"], d["sig"])) and set(k["with"]) <= set(d["traits"]) and (k.get("any") or not rest)


def groups(done):
    """Shrunk differences with the same likely cause: the same family of kinds, or kinds that show up together in one of the
    smallest documents, and the same features left. One with one or two more features left joins the group whose features it includes."""
    out = []
    for d in sorted(done, key=lambda d: (len(strong(d["traits"])), len(d["traits"]), weight(d["doc"]))):
        f, t = family(d["sig"]), strong(d["traits"])
        near = [g for g in out if f in g["families"] or any(d["sig"] in x["also"] or x["sig"] in d["also"] for x in g["items"])]
        g = next((g for g in near if g["traits"] == t), None)
        g = g or next((g for g in near if g["traits"] and g["traits"] < t and len(t - g["traits"]) < 3 and not all(WEAK.match(x) for x in g["traits"])), None)
        if not g:
            g = dict(families=[], traits=t, items=[])
            out.append(g)
        g["items"].append(d)
        if f not in g["families"]:
            g["families"].append(f)
    known = load(HERE + "/find-known.json", [])
    for g in out:
        g["common"] = common_in(g["traits"])
        g["best"] = min(g["items"], key=lambda d: weight(d["doc"]))
        g["name"] = f"{' + '.join(g['families'])}: {', '.join(sorted(g['traits'])) or 'plain text'}"
        g["known"] = next((k for k in known if covers(k, g["best"])), None)
    return sorted(out, key=lambda g: (-g["common"] * (1 + math.log(len(g["items"]))), g["name"]))


# ---- a run --------------------------------------------------------------------------------------


class Run:
    def __init__(self, name):
        self.name, self.dir, self.temp = name, f"{HOME}/runs/{name}", f"{TEMP}/runs/{name}"

    def open(self, cli, seed):
        os.makedirs(self.dir + "/differences", exist_ok=True)
        os.makedirs(self.temp, exist_ok=True)
        cli_ = digest(open(cli, "rb").read())
        self.info = load(self.dir + "/run.json")
        if not self.info:
            self.info = dict(seed=seed, cli=cli_, started=time.time())
            save(self.dir + "/run.json", self.info)
        if self.info["cli"] != cli_ or self.info["seed"] != seed:
            sys.exit(f"{self.name} was started with another Quire or seed")
        mine = self.temp + "/quire-cli"  # the build may be replaced while this runs
        if not os.path.exists(mine):
            shutil.copy(cli, mine)
        self.lab = Lab(mine, self.log)
        return self

    def log(self, r):
        add(self.dir + "/batches.jsonl", r)

    def docs(self):
        return list({r["i"]: r for r in rows(self.dir + "/docs.jsonl")}.values())

    def differences(self):
        """The finished ones, and those still being shrunk. The latter are only in memory: after a restart of the machine they start again."""
        out = [load(p) for d in (self.dir + "/differences", self.temp) for p in sorted(glob.glob(d + "/*.json"))]
        for d in out:
            if d["state"] == "done":  # by today's names
                d["traits"] = sorted(traits(d["doc"], 1 + ("several pages" in d["traits"])))
        return out

    def path(self, d):
        return f"{self.dir}/differences/{d['name']}"

    @functools.lru_cache(4096)
    def parts(self, i):
        """A random document's blocks, each with the features it would have alone."""
        d = make(f"{self.info['seed']}/{i}")
        l = edits(d, "blocks")
        return [(e, frozenset(traits(apply(d, [x for x in l if x is not e])))) for e in l]

    def pick(self, docs, have):
        """What to shrink next. Blocks that causes found before would explain are left out from the start, so that the same
        cause isn't found over and over; if the difference goes away with them, it is explained. First come kinds seen least."""
        taken = {(d["i"], d["sig"]) for d in have}
        count = collections.Counter(d["sig"] for d in have if d["state"] != "explained")
        busy = {d["i"] for d in have if d["state"] == "open"}
        open_ = collections.Counter(d["sig"] for d in have if d["state"] == "open")
        causes = collections.defaultdict(dict)
        for d in have:
            if d["state"] == "done":
                causes[d["sig"]].setdefault(frozenset(d["traits"]), d["name"])
        best = None
        for r in docs:
            for s in r["signs"] or ():
                if (r["i"], s) in taken or r["i"] in busy:
                    continue
                k = 0, open_[s] > 1, count[s], r["words"], r["i"]
                if best and k >= best[0]:
                    continue
                parts = self.parts(r["i"])
                drop = [(e, n) for e, t in parts for c, n in causes[s].items() if c <= t]
                rest = [e for e, _ in {json.dumps(e): (e, n) for e, n in drop}.values()]
                if len(rest) == len(parts):  # nothing left to look at: only when there is nothing better
                    k = 1, *k[1:]
                    rest = []
                if best is None or k < best[0]:
                    best = k, r, s, rest, sorted({n for _, n in drop})
        if not best:
            return None
        _, r, s, rest, by = best
        name = f"{r['i']:05}-{re.sub('[^a-z]+', '-', s.lower())[:40].strip('-')}"
        d = Shrink.new(make(f"{self.info['seed']}/{r['i']}"), s, i=r["i"], name=name, since=time.time(), calls=0, rest=rest, by=by).s
        save(f"{self.temp}/{d['name']}.json", d)
        return d

    def go(self, total, shrink, hours):
        end = time.time() + hours * 3600
        stop = []  # Ctrl+C and kill wait for the batch in Word: another user must not get the lock while Word is still at it
        for x in (signal.SIGINT, signal.SIGTERM):
            signal.signal(x, lambda *_: (stop.append(1), print("stopping after this batch", flush=True)))
        while time.time() < end and not stop:
            t0 = time.time()
            docs = self.docs()
            all_ = self.differences()
            work = sorted((d for d in all_ if d["state"] == "open"), key=lambda d: d["since"])
            while len(work) < ACTIVE and sum(d["state"] != "explained" for d in all_) < shrink and (d := self.pick(docs, all_)):
                work.append(d), all_.append(d)
            # What each open difference wants to try next.
            want, plans = {}, []
            for d in work:
                p = Shrink(d).plan()
                if p is None:  # as small as it gets: does it happen again when Word prints it afresh?
                    b = docx(d["doc"])
                    b = b + b"PK\5\6" + bytes(16) + b"\6\0repeat" if False else again(d["doc"])
                    tries = [([], "again", d["doc"], digest(b), b)]
                else:
                    tries = []
                    for e, kind in p:
                        x = apply(d["doc"], e)
                        b = docx(x)
                        tries.append((e, kind, x, digest(b), b))
                new = [t for t in tries if t[3] not in want and not self.lab.has(t[3])]
                if len(want) + len(new) > (BATCH if len(docs) >= total else BATCH // 2):
                    continue
                want.update({t[3]: t[4] for t in new})
                plans.append((d, tries, len(new)))
            fresh, i = [], len(docs)
            while i < total and (len(want) < BATCH or not work) and len(fresh) < BATCH:
                x = make(f"{self.info['seed']}/{i}")
                b = docx(x)
                k = digest(b)
                if not self.lab.has(k):
                    if len(want) >= BATCH:
                        break
                    want[k] = b
                fresh.append((i, x, k, b))
                i += 1
            if not plans and not fresh:
                break
            if want:
                self.lab.ask(want)
            seen = self.lab.compare({t[3]: t[4] for _, l, _ in plans for t in l} | {k: b for _, _, k, b in fresh})
            for i, x, k, _ in fresh:
                if seen[k] is None and not self.lab.has(k):
                    break  # interrupted
                r = seen[k]
                add(self.dir + "/docs.jsonl", dict(i=i, doc=k, signs=r and r[0], pages=r and r[1], **size(x)))
            for d, tries, n in plans:
                if any(not self.lab.has(t[3]) for t in tries):
                    continue
                d["calls"] += n
                if tries[0][1] == "again":
                    self.finish(d, seen[tries[0][3]])
                else:
                    Shrink(d).advance([(e, kind, x, bool(seen[k]) and d["sig"] in seen[k][0]) for e, kind, x, k, _ in tries])
                    if d["calls"] > 500:
                        self.finish(d, None, "gave up after 500 Word calls")
                if d["state"] == "open":
                    save(f"{self.temp}/{d['name']}.json", d)
                else:
                    if d["state"] == "explained":
                        d["doc"] = None
                    save(self.path(d) + ".json", d)
                    os.unlink(f"{self.temp}/{d['name']}.json")
            self.log(dict(at=round(t0), loop=round(time.time() - t0, 1), disk=WRITTEN[0]))
            WRITTEN[0] = 0
            now = collections.Counter(d["state"] for d in self.differences())
            print(f"{time.strftime('%T')} documents {len(self.docs())}/{total}, shrunk {now['done'] + now['lost']}/{shrink}, shrinking {now['open']}, explained by others {now['explained']}", flush=True)
        self.summary()

    def finish(self, d, seen, why=None):
        d["state"] = "done" if seen and d["sig"] in seen[0] else "lost"
        if d["state"] == "lost":
            d["why"] = why or ("Word can't open it" if seen is None else "didn't happen again")
        d["until"], d["last"] = time.time(), size(d["doc"])
        d["example"], d["also"] = (seen[0].get(d["sig"]), sorted(set(seen[0]) - {d["sig"]})) if seen else (None, [])
        d["traits"] = sorted(traits(d["doc"], seen[1] if seen else 1))
        b = docx(d["doc"])
        k = digest(b)
        put(self.path(d) + ".docx", b)
        if os.path.exists(f"{self.lab.word}/{k}.pdf"):
            quire = f"{self.temp}/{d['name']}.pdf"
            self.lab.compare({k: b}, quire)
            for a, e in ((f"{self.lab.word}/{k}.pdf", ".word.pdf"), (quire, ".q.pdf")):
                if os.path.exists(a):
                    put(self.path(d) + e, open(a, "rb").read())
            if os.path.exists(quire):
                os.unlink(quire)

    def summary(self):
        ds = self.docs()
        print(f"{len(ds)} documents, {sum(r['signs'] == {} for r in ds)} exact. `find.py report {self.name}` lists the groups.")


def again(d):
    """The same document with other bytes, so that Word prints it afresh."""
    b = io.BytesIO(docx(d))
    with zipfile.ZipFile(b, "a") as z:
        z.comment = b"again"
    return b.getvalue()


# ---- what people read ---------------------------------------------------------------------------


def latest():
    l = sorted(glob.glob(HOME + "/runs/*/run.json"), key=os.path.getmtime)
    if not l:
        sys.exit("no runs yet")
    return os.path.basename(os.path.dirname(l[-1]))


def show(run, limit=40):
    r = Run(run)
    gs = groups([d for d in r.differences() if d["state"] == "done"])
    fixed = load(r.dir + "/fixed.json", {})
    print(f"{run}: {len(gs)} groups, {sum(not g['known'] for g in gs)} of them new. Share = real documents that use these features together.\n")
    for n, g in enumerate(gs[:limit], 1):
        b = g["best"]
        state = [f"known: {g['known']['source']}" if g["known"] else "NEW"]
        for cli, names in fixed.items():
            k = sum(d["name"] in names for d in g["items"])
            state += [f"fixed in {cli}" if k == len(g["items"]) else f"{k} of {len(g['items'])} fixed in {cli}"] if k else []
        print(f"{n:3}. {100 * g['common']:.0f}%  {g['name']}  ({len(g['items'])}x, {'; '.join(state)})")
        print(f"     {b['sig']}: {b['example']}\n     {r.path(b)}.docx")


def gone(r, done, cli):
    """The differences that another build doesn't have, and how many of the documents are exact with it."""
    docs = {d["name"]: docx(d["doc"]) for d in done}
    lab = Lab(cli)
    for n, b in docs.items():
        if not lab.has(digest(b)):
            shutil.copyfile(f"{r.dir}/differences/{n}.word.pdf", f"{lab.word}/{digest(b)}.pdf")
    seen = lab.compare({digest(b): b for b in docs.values()})
    signs = {n: seen[digest(b)][0] for n, b in docs.items()}
    return [d["name"] for d in done if d["sig"] not in signs[d["name"]]], sum(not x for x in signs.values())


def recheck(run, cli):
    r = Run(run)
    done = [d for d in r.differences() if d["state"] == "done"]
    names, clean = gone(r, done, cli)
    name = digest(open(cli, "rb").read())[:8]
    save(r.dir + "/fixed.json", load(r.dir + "/fixed.json", {}) | {name: names})
    print(f"{run} with {name}: {len(names)} of {len(done)} differences are gone, {clean} documents now exact")
    for g in groups(done):
        k = sum(d["name"] in names for d in g["items"])
        print(f"  {'FIXED ' if k == len(g['items']) else 'partly' if k else 'still '} {k}/{len(g['items'])}  {g['name']}")
        if k:
            print("         " + " ".join(d["name"] for d in g["items"] if d["name"] in names))


def replay(run, builds):
    """Which known errors did a run on an old build find again? `builds` has an executable per commit of find-errors.json.
    A difference belongs to the first of these commits after the run's own from which on it is gone for good."""
    r = Run(run)
    done = [d for d in r.differences() if d["state"] == "done"]
    known = load(HERE + "/find-errors.json")
    order = known["builds"]
    mine = next(i for i, c in enumerate(order) if digest(open(f"{builds}/{c}", "rb").read()) == load(r.dir + "/run.json")["cli"])
    left = {d["name"]: order[mine + 1] for d in done}
    for c, after in zip(order[mine + 1 :], [*order[mine + 2 :], None]):
        without = set(gone(r, done, f"{builds}/{c}")[0])
        left |= {n: after for n in left if n not in without}
    out = dict(build=order[mine], fixed={n: c for n, c in left.items() if c}, errors={})
    for e in known["errors"]:
        if order.index(e["fixed"]) > mine:
            l = [d for d in done if left[d["name"]] == e["fixed"]]
            out["errors"][e["id"]] = [d["name"] for d in l if re.search(e.get("kind", ""), d["sig"]) and all(any(t.startswith(w) for t in d["traits"]) for w in e.get("with", ()))]
    save(r.dir + "/errors.json", out)
    score(run)


def score(run):
    r = Run(run)
    r.info = load(r.dir + "/run.json")
    docs, ds, log = r.docs(), r.differences(), rows(r.dir + "/batches.jsonl")
    calls = [b for b in log if "docs" in b]
    loop, wait, word = (sum(b.get(k, 0) for b in log) for k in ("loop", "waited", "word"))
    asked = sum(b["docs"] for b in calls)
    n = len(docs) or 1
    done, lost = ([d for d in ds if d["state"] == s] for s in ("done", "lost"))
    pc = lambda a, b: f"{a} of {b} ({100 * a / b:.0f}%)" if b else "0"
    print(f"# {run}\n")
    print(f"Documents tried: {len(docs)}. Word printed {asked} documents in {len(calls)} batches, with those for shrinking.")
    print(
        f"Time: {loop / 3600:.2f} h, {wait / max(loop, 1):.0%} waiting for the lock, {word / max(loop, 1):.0%} Word at work, {word / max(asked, 1):.2f} s per document."
    )
    print(
        f"Documents per hour: {asked / max(loop / 3600, 1e-9):.0f} printed, shrinking included; {asked / max((loop - wait) / 3600, 1e-9):.0f} without waiting."
    )
    disk = [b for b in log if "disk" in b]
    if disk:
        print(f"Written to disk: {sum(b['disk'] for b in disk) / 1e6:.1f} MB, {sum(b['disk'] for b in disk) / 1e3 / max(asked, 1):.1f} MB per 1,000 documents printed.")
    bad = [d for d in docs if d["signs"] is None]
    print(
        f"Exact: {pc(sum(d['signs'] == {} for d in docs), n)}. Word can't open: {len(bad)}. Several pages: {pc(sum((d['pages'] or 0) > 1 for d in docs), n)}."
    )
    kinds = collections.Counter(s for d in docs for s in d["signs"] or ())
    print("Share of documents with each kind:")
    for k, v in kinds.most_common(30):
        print(f"  {100 * v / n:5.1f}%  {k}")
    if done or lost:
        print(
            f"\nShrunk: {len(done)}, lost {len(lost)}, unfinished {sum(d['state'] == 'open' for d in ds)}. {pc(sum(clear(d) for d in done), len(done))} are clear (at most 3 paragraphs, 4 runs, 8 settings)."
        )
        print(f"Explained by a cause found before, with one try: {sum(d['state'] == 'explained' for d in ds)}")
        for d in lost:
            print(f"  lost: {d['name']}: {d['why']}")
    if done:
        print(
            f"Word calls per shrunk difference: median {statistics.median(d['calls'] for d in done):.0f}, worst {max(d['calls'] for d in done)}; rounds: median {statistics.median(d['rounds'] for d in done):.0f}"
        )
        for k in ("paragraphs", "runs", "words", "settings"):
            a, b = ([d[x][k] for d in done] for x in ("first", "last"))
            print(f"  {k:10} median {statistics.median(a):.0f} > {statistics.median(b):.0f}, worst {max(a)} > {max(b)}")
        gs = groups(done)
        print(
            f"\nGroups: {len(gs)}, known {sum(bool(g['known']) for g in gs)}, new {sum(not g['known'] for g in gs)}. Differences in known groups: {pc(sum(len(g['items']) for g in gs if g['known']), len(done))}"
        )
    found = load(r.dir + "/errors.json")
    if found:
        fixed, found = found["fixed"], found["errors"]
        print(f"\nKnown errors of this old build found again: {sum(map(bool, found.values()))} of {len(found)}. {len(fixed)} of {len(done)} differences are fixed since.")
        began, at = r.info["started"], {d["name"]: d for d in done}
        for e in load(HERE + "/find-errors.json")["errors"]:
            if e["id"] not in found:
                continue
            l = sorted((at[x] for x in found.get(e["id"], ())), key=lambda d: d["until"])
            if not l:
                print(f"  {e['id']:4} MISSED  {e['what']}")
                continue
            b = min(l, key=lambda d: weight(d["doc"]))
            calls = sum(b["docs"] for b in calls_before(log, l[0]["until"]))
            print(f"  {e['id']:4} found {len(l)}x  {e['what']}: first after {(l[0]['until'] - began) / 3600:.1f} h and {calls} Word documents; smallest {size(b['doc'])}, {b['name']}")
    seen = {c["name"]: c for c in rows(r.dir + "/checked.jsonl")}
    if seen:
        c = collections.Counter(x["verdict"] for x in seen.values())
        print(f"Checked by hand: {len(seen)}: real {c['real'] + c['group']}, false alarms {c['false']}, in the wrong group {c['group']}")


def calls_before(log, t):
    return [b for b in log if "docs" in b and b["at"] <= t]


def clear(d):
    s = d["last"]
    return s["paragraphs"] <= 3 and s["runs"] <= 4 and s["settings"] <= 8


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("what", choices="run report score recheck replay check make".split())
    p.add_argument("rest", nargs="*")
    p.add_argument("--cli", default=os.environ.get("QUIRE_CLI") or os.path.dirname(HERE) + "/target/release/quire-cli")
    p.add_argument("--seed", default="1")
    p.add_argument("--docs", type=int, default=800)
    p.add_argument("--shrink", type=int, default=100, help="differences to shrink")
    p.add_argument("--hours", type=float, default=12)
    p.add_argument("--name")
    a = p.parse_args()
    os.makedirs(TEMP, exist_ok=True)
    os.environ.setdefault("FONTCONFIG_FILE", CORPUS + "/fonts/reference.conf")
    if a.what == "make":
        seed, n, out = a.rest
        os.makedirs(out, exist_ok=True)
        for i in range(int(n)):
            with open(f"{out}/{i:03}.docx", "wb") as f:
                f.write(docx(make(f"{seed}/{i}")))
    elif a.what == "run":
        if not os.path.exists(a.cli):
            sys.exit(f"no {a.cli}: cargo build --release -p quire-cli, or --cli")
        name = a.name or f"{a.seed}-{digest(open(a.cli, 'rb').read())[:8]}"
        os.makedirs(HOME + "/runs", exist_ok=True)
        with open(f"{TEMP}/{name}.lock", "w") as f:
            try:
                fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                sys.exit(f"{name} is already running")
            Run(name).open(a.cli, a.seed).go(a.docs, a.shrink, a.hours)
    elif a.what == "check":
        run = a.rest.pop(0) if os.path.exists(f"{HOME}/runs/{a.rest[0]}/run.json") else latest()
        name, verdict, *note = a.rest
        if verdict not in ("real", "false", "group") or not os.path.exists(f"{HOME}/runs/{run}/differences/{name}.json"):
            sys.exit(__doc__)
        add(f"{HOME}/runs/{run}/checked.jsonl", dict(name=name, verdict=verdict, note=" ".join(note)))
    elif a.what == "replay":
        replay(*a.rest)
    else:
        run = a.rest[0] if a.rest else latest()
        {"report": show, "score": score, "recheck": lambda r: recheck(r, a.cli)}[a.what](run)


if __name__ == "__main__":
    main()

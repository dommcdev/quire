#!/usr/bin/env python3
"""Writes a rule's Word documents: cases.py rules/NAME.py SEED COUNT OUT

OUT gets 000.docx, 001.docx, ... and cases.json (what each case() returned). The same seed always gives the same files.
See rules/README.md for how to write a generator. Only the standard library is used, so the gate can run this isolated.
"""

import sys, os

if not sys.flags.isolated and __name__ == "__main__":
    os.execv(sys.executable, [sys.executable, "-I", *sys.argv])

import json, random, zipfile
from xml.sax.saxutils import escape

NS = dict(
    w="http://schemas.openxmlformats.org/wordprocessingml/2006/main",
    r="http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    w14="http://schemas.microsoft.com/office/word/2010/wordml",
    v="urn:schemas-microsoft-com:vml",
    o="urn:schemas-microsoft-com:office:office",
    m="http://schemas.openxmlformats.org/officeDocument/2006/math",
    mc="http://schemas.openxmlformats.org/markup-compatibility/2006",
    wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
    a="http://schemas.openxmlformats.org/drawingml/2006/main",
    pic="http://schemas.openxmlformats.org/drawingml/2006/picture",
    wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape",
)
DECL = " ".join(f'xmlns:{k}="{v}"' for k, v in NS.items()) + ' mc:Ignorable="w14"'
KEYS = {"body", "sect", "mode", "styles", "settings", "numbering", "tags", "alone"}
HEAD = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
# Everything Word would otherwise take from its own defaults is spelled out.
STYLES = (
    '<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:eastAsia="Calibri" w:hAnsi="Calibri" w:cs="Times New Roman"/>'
    '<w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-US" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults>'
    '<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>'
    '<w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/></w:style>'
    '<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:uiPriority w:val="99"/><w:semiHidden/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/>'
    '<w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>'
)


# ---- helpers for generators ---------------------------------------------------------------------


def rpr(font="Arial", size=11, bold=False, italic=False, before="", after=""):
    """Run properties. `before` goes in front of the size and `after` behind it, where the schema wants them."""
    s = round(size * 2)
    return (
        f'<w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:cs="{font}" w:eastAsia="{font}"/>'
        f"{'<w:b/>' * bold}{'<w:i/>' * italic}{before}"
        f'<w:sz w:val="{s}"/><w:szCs w:val="{s}"/>{after}</w:rPr>'
    )


def run(text, **k):
    return f'<w:r>{rpr(**k)}<w:t xml:space="preserve">{escape(text)}</w:t></w:r>'


def para(runs, ppr="", **k):
    """A paragraph of run XML; `k` formats its mark."""
    return f"<w:p><w:pPr>{ppr}{rpr(**k)}</w:pPr>{runs}</w:p>"


def sect(w=12240, h=15840, left=1440, right=1440, top=1440, bottom=1440):
    return (
        f'<w:pgSz w:w="{w}" w:h="{h}"/><w:pgMar w:top="{top}" w:right="{right}" w:bottom="{bottom}" w:left="{left}"'
        ' w:header="720" w:footer="720" w:gutter="0"/>'
    )


# ---- documents ----------------------------------------------------------------------------------


def checked(case):
    c = dict(body=case) if isinstance(case, str) else dict(case)
    if c.keys() - KEYS or "body" not in c:
        raise ValueError(f"a case needs `body` and may have {', '.join(sorted(KEYS - {'body'}))}; got {', '.join(c)}")
    c["tags"] = sorted(set(c.get("tags", ())))
    c.setdefault("mode", 15)
    return c


def docx(path, case):
    c = checked(case)
    main = "application/vnd.openxmlformats-officedocument.wordprocessingml."
    pack = "http://schemas.openxmlformats.org/package/2006/"
    rel = NS["r"] + "/"
    u = 'w:uri="http://schemas.microsoft.com/office/word"'
    names = ["overrideTableStyleFontSizeAndJustification", "enableOpenTypeFeatures", "doNotFlipMirrorIndents"]
    names += ["differentiateMultirowTableHeaders"] * (int(c["mode"]) == 15)
    compat = "".join(f'<w:compatSetting w:name="{n}" {u} w:val="1"/>' for n in names)
    linked = ["styles", "settings", "numbering"]
    parts = {
        "[Content_Types].xml": f'<Types xmlns="{pack}content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        f'<Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{main}document.main+xml"/>'
        + "".join(f'<Override PartName="/word/{n}.xml" ContentType="{main}{n}+xml"/>' for n in linked)
        + "</Types>",
        "_rels/.rels": f'<Relationships xmlns="{pack}relationships"><Relationship Id="rId1" Type="{rel}officeDocument" Target="word/document.xml"/></Relationships>',
        "word/_rels/document.xml.rels": f'<Relationships xmlns="{pack}relationships">'
        + "".join(f'<Relationship Id="s{n}" Type="{rel}{n}" Target="{n}.xml"/>' for n in linked)
        + "</Relationships>",
        "word/document.xml": f"<w:document {DECL}><w:body>{c['body']}<w:sectPr>{c.get('sect') or sect()}</w:sectPr></w:body></w:document>",
        "word/styles.xml": f"<w:styles {DECL}>{STYLES}{c.get('styles', '')}</w:styles>",
        "word/settings.xml": f'<w:settings {DECL}>{c.get("settings", "")}<w:characterSpacingControl w:val="doNotCompress"/>'
        f'<w:compat><w:compatSetting w:name="compatibilityMode" {u} w:val="{c["mode"]}"/>{compat}</w:compat></w:settings>',
        "word/numbering.xml": f"<w:numbering {DECL}>{c.get('numbering', '')}</w:numbering>",
    }
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for n, t in parts.items():
            z.writestr(zipfile.ZipInfo(n, (2020, 1, 1, 0, 0, 0)), HEAD + t, zipfile.ZIP_DEFLATED)


def write(cases, out):
    os.makedirs(out, exist_ok=True)
    cases = [checked(c) for c in cases]
    for i, c in enumerate(cases):
        docx(f"{out}/{i:03}.docx", c)
    with open(out + "/cases.json", "w") as f:
        json.dump(cases, f)


def main(rule, seed, count, out):
    # Generators can use this file's helpers without importing it.
    g = dict(__name__="rule", rpr=rpr, run=run, para=para, sect=sect, escape=escape)
    with open(rule) as f:
        exec(compile(f.read(), rule, "exec"), g)
    write([g["case"](random.Random(f"{seed}/{i}")) for i in range(int(count))], out)


if __name__ == "__main__":
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    main(*sys.argv[1:])

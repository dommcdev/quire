#!/usr/bin/env python3
"""Generate crates/quire-layout/src/presets.rs from ECMA-376 presetShapeDefinitions.xml.

Usage:
    python3 tools/gen-presets.py path/to/presetShapeDefinitions.xml crates/quire-layout/src/presets.rs
"""

import sys
import xml.etree.ElementTree as ET

NS = "{http://schemas.openxmlformats.org/drawingml/2006/main}"
VAR_BASE = 0x40000000

BUILTINS = [
    "l",
    "t",
    "r",
    "b",
    "w",
    "h",
    "hc",
    "vc",
    "ss",
    "ls",
    "wd2",
    "wd3",
    "wd4",
    "wd6",
    "wd8",
    "wd32",
    "hd2",
    "hd3",
    "hd4",
    "hd6",
    "ssd6",
    "ssd8",
    "ssd16",
    "ssd32",
    "cd2",
    "cd4",
    "3cd4",
]
BUILTIN_IDX = {name: i for i, name in enumerate(BUILTINS)}
TEXT_RECT_BUILTINS = {"wd5": 276, "wd12": 277, "hd5": 278, "hd8": 279}

OP_MAP = {
    "val": 0,
    "*/": 1,
    "+-": 2,
    "+/": 3,
    "?:": 4,
    "abs": 5,
    "at2": 6,
    "cat2": 7,
    "cos": 8,
    "max": 9,
    "min": 10,
    "mod": 11,
    "pin": 12,
    "sat2": 13,
    "sin": 14,
    "sqrt": 15,
    "tan": 16,
}

FILL_MAP = {
    None: 0,  # Norm
    "norm": 0,  # Norm
    "none": 1,  # None
    "lighten": 2,  # Lighten
    "lightenLess": 3,  # LightenLess
    "darken": 4,  # Darken
    "darkenLess": 5,  # DarkenLess
}

# Cmd opcodes:
# 0: MoveTo(x, y)
# 1: LnTo(x, y)
# 2: ArcTo(wR, hR, stAng, swAng)
# 3: QuadBezTo(x1, y1, x2, y2)
# 4: CubicBez1(x1, y1, x2, y2)  (followed immediately by CubicBez2(x3, y3))
# 5: CubicBez2(x3, y3)
# 6: Close


def encode_arg(tok, vars_map):
    if tok.lstrip("-").isdigit():
        v = int(tok)
        assert abs(v) < VAR_BASE, f"literal out of range: {v}"
        return v
    idx = vars_map[tok]
    return VAR_BASE + idx


def encode_rect_arg(tok, vars_map):
    if tok in TEXT_RECT_BUILTINS and tok not in vars_map:
        return VAR_BASE + TEXT_RECT_BUILTINS[tok]
    return encode_arg(tok, vars_map)


def main():
    xml_path = sys.argv[1]
    out_path = sys.argv[2]

    tree = ET.parse(xml_path)
    root = tree.getroot()
    shapes = sorted(list(root), key=lambda s: s.tag)

    all_avs = []  # (name, default_val)
    all_gds = []  # (op, a, b, c)
    all_paths = []  # (w, h, fill_code, stroke_bool, cmd_start, cmd_len)
    all_cmds = []  # (op, a, b, c, d)
    shape_defs = []

    for s in shapes:
        name = s.tag
        vars_map = dict(BUILTIN_IDX)
        next_var = len(BUILTINS)

        av_start = len(all_avs)
        av_el = s.find(NS + "avLst")
        if av_el is not None:
            for g in av_el.findall(NS + "gd"):
                gname = g.attrib["name"]
                fmla = g.attrib["fmla"].split()
                assert fmla[0] == "val", f"unexpected av fmla in {name}: {fmla}"
                val = int(fmla[1])
                vars_map[gname] = next_var
                next_var += 1
                all_avs.append((gname, val))
        av_len = len(all_avs) - av_start

        gd_start = len(all_gds)
        gd_el = s.find(NS + "gdLst")
        if gd_el is not None:
            for g in gd_el.findall(NS + "gd"):
                gname = g.attrib["name"]
                toks = g.attrib["fmla"].split()
                op = OP_MAP[toks[0]]
                args = [encode_arg(t, vars_map) for t in toks[1:]]
                while len(args) < 3:
                    args.append(0)
                vars_map[gname] = next_var
                next_var += 1
                all_gds.append((op, args[0], args[1], args[2]))
        gd_len = len(all_gds) - gd_start

        path_start = len(all_paths)
        pl_el = s.find(NS + "pathLst")
        if pl_el is not None:
            for p in pl_el.findall(NS + "path"):
                pw = int(p.attrib.get("w", "0"))
                ph = int(p.attrib.get("h", "0"))
                fill_code = FILL_MAP[p.attrib.get("fill")]
                stroke = p.attrib.get("stroke", "true") != "false"
                cmd_start = len(all_cmds)
                for cmd in p:
                    tag = cmd.tag[len(NS) :] if cmd.tag.startswith(NS) else cmd.tag
                    if tag == "moveTo":
                        pt = cmd.find(NS + "pt")
                        x = encode_arg(pt.attrib["x"], vars_map)
                        y = encode_arg(pt.attrib["y"], vars_map)
                        all_cmds.append((0, x, y, 0, 0))
                    elif tag == "lnTo":
                        pt = cmd.find(NS + "pt")
                        x = encode_arg(pt.attrib["x"], vars_map)
                        y = encode_arg(pt.attrib["y"], vars_map)
                        all_cmds.append((1, x, y, 0, 0))
                    elif tag == "arcTo":
                        wr = encode_arg(cmd.attrib["wR"], vars_map)
                        hr = encode_arg(cmd.attrib["hR"], vars_map)
                        st = encode_arg(cmd.attrib["stAng"], vars_map)
                        sw = encode_arg(cmd.attrib["swAng"], vars_map)
                        all_cmds.append((2, wr, hr, st, sw))
                    elif tag == "quadBezTo":
                        pts = cmd.findall(NS + "pt")
                        x1 = encode_arg(pts[0].attrib["x"], vars_map)
                        y1 = encode_arg(pts[0].attrib["y"], vars_map)
                        x2 = encode_arg(pts[1].attrib["x"], vars_map)
                        y2 = encode_arg(pts[1].attrib["y"], vars_map)
                        all_cmds.append((3, x1, y1, x2, y2))
                    elif tag == "cubicBezTo":
                        pts = cmd.findall(NS + "pt")
                        x1 = encode_arg(pts[0].attrib["x"], vars_map)
                        y1 = encode_arg(pts[0].attrib["y"], vars_map)
                        x2 = encode_arg(pts[1].attrib["x"], vars_map)
                        y2 = encode_arg(pts[1].attrib["y"], vars_map)
                        x3 = encode_arg(pts[2].attrib["x"], vars_map)
                        y3 = encode_arg(pts[2].attrib["y"], vars_map)
                        all_cmds.append((4, x1, y1, x2, y2))
                        all_cmds.append((5, x3, y3, 0, 0))
                    elif tag == "close":
                        all_cmds.append((6, 0, 0, 0, 0))
                    else:
                        raise ValueError(f"Unknown path cmd {tag} in {name}")
                cmd_len = len(all_cmds) - cmd_start
                all_paths.append((pw, ph, fill_code, stroke, cmd_start, cmd_len))
        path_len = len(all_paths) - path_start

        rect_el = s.find(NS + "rect")
        text_rect = None
        if rect_el is not None:
            text_rect = tuple(
                encode_rect_arg(rect_el.attrib[k], vars_map)
                for k in ("l", "t", "r", "b")
            )

        shape_defs.append(
            (name, av_start, av_len, gd_start, gd_len, path_start, path_len, text_rect)
        )

    lines = [
        "// @generated by tools/gen-presets.py from ECMA-376 presetShapeDefinitions.xml.",
        "// Do not edit manually. All 187 OOXML DrawingML preset shapes.",
        "",
        "pub const VAR_BASE: i32 = 0x4000_0000;",
        "pub const NUM_BUILTINS: usize = 27;",
        "",
        "#[derive(Clone, Copy)]",
        "pub struct PresetDef {",
        "    pub name: &'static str,",
        "    pub av_start: u16,",
        "    pub av_len: u8,",
        "    pub gd_start: u16,",
        "    pub gd_len: u16,",
        "    pub path_start: u16,",
        "    pub path_len: u8,",
        "    pub text_rect: [i32; 4],",
        "    pub has_text_rect: bool,",
        "}",
        "",
        "#[derive(Clone, Copy)]",
        "pub struct PathDef {",
        "    pub w: u32,",
        "    pub h: u32,",
        "    pub fill: u8,",
        "    pub stroke: bool,",
        "    pub cmd_start: u16,",
        "    pub cmd_len: u16,",
        "}",
        "",
        f"pub static PRESETS: [PresetDef; {len(shape_defs)}] = [",
    ]
    for name, avs, avl, gds, gdl, ps, pl, rect in shape_defs:
        rect_values = rect if rect is not None else (0, 0, 0, 0)
        has_rect = "true" if rect is not None else "false"
        lines.append(
            f'    PresetDef {{ name: "{name}", av_start: {avs}, av_len: {avl}, gd_start: {gds}, gd_len: {gdl}, path_start: {ps}, path_len: {pl}, text_rect: [{", ".join(map(str, rect_values))}], has_text_rect: {has_rect} }},'
        )
    lines.append("];")
    lines.append("")

    lines.append(f"pub static AVS: [(&'static str, i32); {len(all_avs)}] = [")
    for i in range(0, len(all_avs), 6):
        chunk = ", ".join(f'("{n}", {v})' for n, v in all_avs[i : i + 6])
        lines.append(f"    {chunk},")
    lines.append("];")
    lines.append("")

    lines.append(f"pub static GDS: [(u8, i32, i32, i32); {len(all_gds)}] = [")
    for i in range(0, len(all_gds), 4):
        chunk = ", ".join(
            f"({op}, {a}, {b}, {c})" for op, a, b, c in all_gds[i : i + 4]
        )
        lines.append(f"    {chunk},")
    lines.append("];")
    lines.append("")

    lines.append(f"pub static PATHS: [PathDef; {len(all_paths)}] = [")
    for pw, ph, fc, st, cs, cl in all_paths:
        st_s = "true" if st else "false"
        lines.append(
            f"    PathDef {{ w: {pw}, h: {ph}, fill: {fc}, stroke: {st_s}, cmd_start: {cs}, cmd_len: {cl} }},"
        )
    lines.append("];")
    lines.append("")

    lines.append(f"pub static CMDS: [(u8, i32, i32, i32, i32); {len(all_cmds)}] = [")
    for i in range(0, len(all_cmds), 3):
        chunk = ", ".join(
            f"({op}, {a}, {b}, {c}, {d})" for op, a, b, c, d in all_cmds[i : i + 3]
        )
        lines.append(f"    {chunk},")
    lines.append("];")
    lines.append("")

    with open(out_path, "w") as f:
        f.write("\n".join(lines))
    print(
        f"Generated {out_path}: {len(shape_defs)} presets, {len(all_avs)} avs, {len(all_gds)} guides, {len(all_paths)} paths, {len(all_cmds)} cmds"
    )


if __name__ == "__main__":
    main()

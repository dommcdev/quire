#!/usr/bin/env python3
"""Which Word made the references in a folder. Mixing builds is an error.

  references.py current HOST            Word's and Windows' builds on the reference machine
  references.py check DIR [BUILD.json]  every NAME.word.pdf in DIR is recorded and unchanged, all from one build (this one)
  references.py record DIR BUILD.json   adds the PDFs that aren't recorded yet
                                        (by hand only for PDFs whose build is known)

The record is DIR/word-build.json: {"word", "windows", "references": {file: SHA-256}}. tools/word-render-remote.sh keeps it.
"""

import base64, glob, hashlib, json, os, subprocess, sys

NAME = "word-build.json"
ASK = """$ProgressPreference = 'SilentlyContinue'
$os = Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion'
$word = (Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\Winword.exe').'(default)'
@{ word = (Get-Item $word).VersionInfo.FileVersion; windows = "$($os.CurrentBuildNumber).$($os.UBR)" } | ConvertTo-Json -Compress"""


class Mixed(Exception):
    pass


def current(host="windows"):
    code = base64.b64encode(ASK.encode("utf-16le")).decode()
    r = subprocess.run(["ssh", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR", host, "powershell -NoProfile -EncodedCommand " + code], capture_output=True, text=True, timeout=60)  # fmt: skip
    b = json.loads(r.stdout or "{}")
    if not b.get("word") or not b.get("windows"):
        raise Mixed("can't read Word's build: " + r.stderr[-200:])
    return b


def digest(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def load(folder):
    try:
        with open(f"{folder}/{NAME}") as f:
            return json.load(f)
    except FileNotFoundError:
        return None


def pdfs(folder):
    return sorted(os.path.basename(p) for p in glob.glob(glob.escape(folder) + "/*.word.pdf"))


def check(folder, build=None):
    """Raises Mixed unless all references in the folder come from one build, and from `build` if given."""
    r, have = load(folder), pdfs(folder)
    if not r:
        if have:
            raise Mixed(f"{len(have)} references without a recorded Word build")
        return None
    if build and any(r[k] != build[k] for k in ("word", "windows")):
        raise Mixed(f"references are from Word {r['word']} on Windows {r['windows']}, not {build['word']} on {build['windows']}")
    if new := [p for p in have if p not in r["references"]]:
        raise Mixed(f"{len(new)} references without a recorded Word build")
    if bad := [p for p in have if digest(f"{folder}/{p}") != r["references"][p]]:
        raise Mixed(f"{len(bad)} references changed since they were recorded")
    return r


def record(folder, build):
    r = load(folder) or dict(word=build["word"], windows=build["windows"], references={})
    if any(r[k] != build[k] for k in ("word", "windows")):
        raise Mixed(f"references are from Word {r['word']}, this is {build['word']}")
    have = pdfs(folder)
    r["references"] = {p: r["references"].get(p) or digest(f"{folder}/{p}") for p in have}
    with open(f"{folder}/{NAME}.new", "w") as f:
        json.dump(r, f, indent=1, sort_keys=True)
        f.write("\n")
    os.replace(f"{folder}/{NAME}.new", f"{folder}/{NAME}")


if __name__ == "__main__":
    try:
        cmd, where, build = (*sys.argv[1:], None)[:3]
        if build:
            with open(build, encoding="utf-8-sig") as f:
                build = json.load(f)
        if cmd == "current":
            print(json.dumps(current(where)))
        elif cmd == "check":
            r = check(where, build)
            print(f"{len(r['references'])} references from Word {r['word']}" if r else "no references yet")
        elif cmd == "record":
            record(where, build)
        else:
            sys.exit(__doc__)
    except Mixed as e:
        sys.exit(f"MIXED REFERENCES in {where}: {e}")
    except (IndexError, ValueError):
        sys.exit(__doc__)

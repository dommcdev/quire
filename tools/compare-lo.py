"""Compare local LibreOffice PDF exports with the same Word PDFs used by swarm.py."""

import argparse
import hashlib
import json
import os
import signal
import subprocess
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import swarm


def batch(names):
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp)
        docs = [Path(swarm.CORPUS) / n for n in names]
        p = subprocess.Popen(
            ["libreoffice", "-env:UserInstallation=" + (out / "profile").as_uri(),
             "--headless", "--convert-to", "pdf:writer_pdf_Export", "--outdir", tmp, *docs],
            stdout=subprocess.DEVNULL, start_new_session=True,
        )
        try:
            p.wait(timeout=150)
        except subprocess.TimeoutExpired:
            # `libreoffice` is a launcher: killing only it leaves soffice.bin running.
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()
        scores = {}
        for name, doc in zip(names, docs):
            pdf = out / (doc.stem + ".pdf")
            scores[name] = swarm.score(str(doc), str(pdf)) if pdf.is_file() else None
        return scores


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--limit", type=int)
    args = parser.parse_args()
    names = sorted(
        (n for n in swarm.corpus() if n.startswith("lo/")),
        key=lambda n: hashlib.sha256(n.encode()).hexdigest(),
    )[: args.limit]
    # A .doc and a .docx can share a basename. Export those in separate batches.
    batches = []
    for name in names:
        if (
            not batches
            or len(batches[-1]) == 32
            or any(Path(n).stem == Path(name).stem for n in batches[-1])
        ):
            batches.append([])
        batches[-1].append(name)
    results = {}
    with ProcessPoolExecutor(args.jobs) as pool:
        for scores in pool.map(batch, batches):
            results.update(scores)
            args.output.write_text(json.dumps(results, indent=2))
        # A single hung conversion can strand the rest of a batch.
        missing = [[name] for name, result in results.items() if result is None]
        for scores in pool.map(batch, missing):
            results.update(scores)
        args.output.write_text(json.dumps(results, indent=2))
    baseline = swarm.base()
    print("Quire", baseline["commit"])
    for label, data in [("LibreOffice", results), ("Quire", baseline["scores"])]:
        values = [data[n] for n in names if data[n] is not None]
        print(
            label,
            "exported",
            len(values),
            "of",
            len(names),
            "OK",
            sum(v[0] <= swarm.OK for v in values),
            "pages match",
            sum(v[1] == v[2] for v in values),
            "mean error",
            round(sum(v[0] for v in values) / len(values), 3) if values else None,
        )

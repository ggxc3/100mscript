"""Keep a verified copy of a locally built release to compare with a later one.

Build the command line, timing executable and web in the reference checkout
first. This script copies only executable code and the web shell. Application
data, the map atlas and local configuration are never copied.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]


def snapshot(source, out, *, revision=None, native=None, web=None):
    if out.exists():
        raise ValueError(f"Choose a new directory. {out} already exists.")
    if not revision:
        revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=source, text=True).strip()
    if not re.fullmatch(r"[a-f0-9]{40}", revision):
        raise ValueError("Expected the full Git commit of the reference build")
    exe = ".exe" if os.name == "nt" else ""
    native = native or source / "target/release"
    web = web or source / "web/dist"
    timing = native / ("compare_web" + exe)
    if not timing.is_file():
        timing = native / "examples" / timing.name
    files = [native / ("measure" + exe), timing, source / "web/src/runtime.mjs"]
    compat = source / "web/src/wasi.mjs"
    if compat.is_file():
        files.append(compat)
    files.extend(web / name for name in ("app.js", "app.css", "compute.js", "measure.wasm", "index.html"))
    out.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=out.parent) as temp:
        dest = Path(temp) / "baseline"
        dest.mkdir()
        hashes = {}
        for file in files:
            shutil.copy(file, dest / file.name)
            hashes[file.name] = hashlib.sha256((dest / file.name).read_bytes()).hexdigest()
        manifest = {"ref": revision, "sha256": hashes}
        (dest / "reference.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="ascii")
        dest.rename(out)
    print(out)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, default=ROOT)
    parser.add_argument("--output", type=Path, default=ROOT / "target/baseline")
    parser.add_argument("--revision", help="Full Git commit for an extracted source archive")
    parser.add_argument("--native", type=Path, help="Directory holding the built native programs")
    parser.add_argument("--web", type=Path, help="Directory holding a matching static web build")
    args = parser.parse_args()
    snapshot(args.source, args.output, revision=args.revision, native=args.native, web=args.web)

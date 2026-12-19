#!/usr/bin/env python3
"""Bump the Rust package version or package already-built Windows binaries."""
import argparse
import os
from pathlib import Path
import re
import shutil
import zipfile

ROOT = Path(__file__).resolve().parents[1]
PACKAGE = "measure-desktop"
MANIFEST_VERSION = re.compile(r'^version = "([^"]+)"$', re.M)
LOCK_VERSION = re.compile(r'^\[\[package\]\]\nname = "' + PACKAGE + r'"\nversion = "([^"]+)"$', re.M)


def version(text):
    if not re.fullmatch(r'(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}', text):
        raise ValueError(f"Očakávam verziu X.Y.Z, zadané {text!r}")
    parts = tuple(map(int, text.split(".")))
    if max(parts) > 65535:
        raise ValueError("Verzia sa nezmestí do metadát systému Windows")
    return parts


def current(root=ROOT):
    files = []
    for path, pattern in [(root / "Cargo.toml", MANIFEST_VERSION), (root / "Cargo.lock", LOCK_VERSION)]:
        raw = path.read_text(encoding="utf-8")
        start, end = 0, len(raw)
        if path.name == "Cargo.toml":
            # Cargo expands dependencies to separate tables with their own
            # version fields when it creates a source archive.
            package = re.search(r'^\[package\]\s*$', raw, re.M)
            if not package:
                raise ValueError(f"Chýba sekcia [package] v {path}")
            start = package.end()
            next_table = raw.find("\n[", start)
            if next_table >= 0:
                end = next_table
        matches = list(pattern.finditer(raw, start, end))
        if len(matches) != 1:
            raise ValueError(f"Chýbajúca alebo nejednoznačná verzia v {path}")
        match = matches[0]
        if files and match[1] != files[0][-1][1]:
            raise ValueError("Cargo.toml a Cargo.lock obsahujú rôzne verzie")
        files.append((path, raw, match))
    return version(files[0][-1][1]), files


def bump(kind, override="", root=ROOT):
    previous, files = current(root)
    if override.strip():
        new = version(override.strip())
    else:
        pos = ("major", "minor", "patch").index(kind)
        new = (*previous[:pos], previous[pos] + 1, *((0,) * (2 - pos)))
    if new <= previous:
        raise ValueError("Nová verzia musí byť vyššia ako aktuálna")
    label = ".".join(map(str, new))
    version(label)
    for path, raw, match in files:
        start, end = match.span(1)
        path.write_bytes((raw[:start] + label + raw[end:]).encode())
    return label


def package_windows(binaries, root=ROOT):
    ver, _ = current(root)
    label = ".".join(map(str, ver))
    dist = root / "target/dist"
    desktop = binaries / "100mscript.exe"
    cli = binaries / "measure.exe"
    for path in [desktop, cli]:
        with path.open("rb") as f:
            if f.read(2) != b"MZ":
                raise ValueError(f"Neplatný súbor pre Windows {path}")
    dist.mkdir(parents=True, exist_ok=True)
    name = f"100mscript_{label}"
    shutil.copy2(desktop, dist / (name + ".exe"))
    archive = dist / (name + "_windows_x64.zip")
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
        z.write(desktop, desktop.name)
        z.write(cli, cli.name)
        # Ship just the synthetic inputs and configs, never local exports.
        for name in ("AKO_ZACAT.txt", "meranie_lte.csv", "meranie_5g.csv",
                     "pokrytie.json", "zony.json", "frekvencie.json"):
            path = root / "examples" / name
            z.write(path, path.relative_to(root))
        for folder in ("filters", "filtre_5G"):
            filters = sorted((root / folder).glob("*.txt"))
            if not filters:
                raise ValueError(f"Chýbajú filtre v {folder}")
            for path in filters:
                z.write(path, path.relative_to(root))
    with zipfile.ZipFile(archive) as z:
        bad_file = z.testzip()
        if bad_file:
            raise OSError(f"Poškodený súbor {bad_file}")
    print(archive)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    cmd = parser.add_subparsers(dest="action", required=True)
    release = cmd.add_parser("bump")
    release.add_argument("kind", choices=("major", "minor", "patch"))
    release.add_argument("--version", default=os.environ.get("VERSION_OVERRIDE", ""))
    package = cmd.add_parser("windows")
    package.add_argument("--bin-dir", type=Path, default=ROOT / "target/release")
    args = parser.parse_args()
    if args.action == "bump":
        label = bump(args.kind, args.version)
        print(f"v{label}")
        if "GITHUB_OUTPUT" in os.environ:
            with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
                print(f"version={label}\ntag=v{label}", file=out)
    else:
        package_windows(args.bin_dir)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Version and package 100mscript using the same release number as the Blood core."""
import argparse
import os
from pathlib import Path
import re
import shutil
import zipfile

ROOT = Path(__file__).resolve().parents[1]
VERSION_FILE = Path("blood/src/version.blood")
VERSION_LINE = re.compile(r'^pub const VERSION:\s*str\s*=\s*"([^"]+)"\s*$', re.M)
EXAMPLES = ("AKO_ZACAT.txt", "meranie_lte.csv", "meranie_5g.csv", "pokrytie.json", "zony.json", "frekvencie.json")
NOTICES = ("assets/Blood-LICENSE.txt", "assets/fonts/Inter-LICENSE", "licenses/geographiclib.txt",
           "licenses/zony-app.txt")


def version(text):
    if not re.fullmatch(r'(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}', text):
        raise ValueError(f"Očakávam verziu X.Y.Z, zadané {text!r}")
    parts = tuple(map(int, text.split(".")))
    if max(parts) > 65535:
        raise ValueError("Verzia sa nezmestí do metadát systému Windows")
    return parts


def current(root=ROOT):
    path = root / VERSION_FILE
    raw = path.read_bytes().decode("utf-8")
    matches = list(VERSION_LINE.finditer(raw))
    if len(matches) != 1:
        raise ValueError(f"Chýbajúca alebo nejednoznačná verzia v {path}")
    match = matches[0]
    return version(match[1]), [(path, raw, match)]


def label(root=ROOT):
    return ".".join(map(str, current(root)[0]))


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


# Works in a source copy without Git as well. Never walk the data, output,
# browser builds or arbitrary examples and documentation from the workspace.
PACKAGES = ("blood", "blood/workflow", "blood/cartography", "disk", "desktop", "native",
            "web/panel", "web/engine", "scripts/wasm_link", "scripts/freemap", "web/bench/native")
GUIDES = ("blood", "mapa", "pokrytie", "protokol-pdf", "spracovanie", "sqc",
          "web", "vykon-webu", "vykon-blood", "desktop", "zony-app-licencia")
# Only the published synthetic fixtures. A user may store other timing reports locally.
BENCHMARKS = ("none", "rules", "million", "firefox", "webkit", "map", "pure-none",
              "pure-rules", "reparse", "cache-previous", "cache")


def source_files(root=ROOT):
    patterns = [
        ".gitignore", ".gitattributes", "README.md", "workspace.blood", "package.lock",
        ".github/actions/blood/action.yml", ".github/actions/windows/action.yml", ".github/workflows/*.yml",
        "web/index.html", "web/package.json", "web/package-lock.json", "web/tsconfig.json",
        "web/build/*.mjs", "web/build/*.py", "web/tests/*.mjs", "web/bench/*.mjs", "web/bench/*.py",
        "desktop/host/*.m", "desktop/host/*.c", "desktop/host/*.h", "desktop/host/100mscript.manifest",
        "assets/icon.icns", "assets/icon.ico", "assets/icon.png", "assets/fonts/InterVariable.ttf",
        "assets/fonts/InterReport-440.ttf", "assets/fonts/InterReport-675.ttf",
        "assets/freemap/freemap-[0-8].zip", "assets/tunely.json", *NOTICES,
        "assets/area.svg", "assets/route.svg", "assets/points.svg", "assets/hills.svg",
        "scripts/*.py", "scripts/package-macos.sh", "scripts/sign.sh", "tests/*.py",
        "tests/cases/inputs.json", "tests/cases/requests.json", "tests/cases/expected.json",
        "tests/samples/lte.csv", "tests/samples/gsm.csv", "tests/samples/nr.csv", "tests/samples/grid.csv",
        *(f"web/src/**/*.{ext}" for ext in ("ts", "tsx", "css", "js", "mjs")),
        *(f"{folder}/{part}" for folder in PACKAGES for part in ("package.blood", "src/*.blood")),
        *(f"docs/{name}.md" for name in GUIDES),
        *(f"docs/benchmarks/{name}.json" for name in BENCHMARKS),
        *(f"examples/{name}" for name in EXAMPLES),
    ]
    paths = {p for pattern in patterns for p in root.glob(pattern) if p.is_file()}
    for path in sorted(paths):
        if path.is_symlink() or path.resolve() != root.resolve() / path.relative_to(root):
            raise ValueError(f"Refusing a symlink in the source package: {path}")
        yield path.relative_to(root).as_posix()


def package_source(root=ROOT):
    out = root / "target/dist" / f"100mscript_{label(root)}_source.zip"
    out.parent.mkdir(parents=True, exist_ok=True)
    files = list(source_files(root))
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for name in files:
            z.write(root / name, name)
    print(out)


def package_windows(binaries, root=ROOT):
    dist = root / "target/dist"
    desktop = binaries / "100mscript.exe"
    cli = binaries / "measure.exe"
    for path in [desktop, cli]:
        with path.open("rb") as f:
            if f.read(2) != b"MZ":
                raise ValueError(f"Neplatný súbor pre Windows {path}")
    dist.mkdir(parents=True, exist_ok=True)
    name = f"100mscript_{label(root)}"
    shutil.copy2(desktop, dist / (name + ".exe"))
    archive = dist / (name + "_windows_x64.zip")
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
        z.write(desktop, desktop.name)
        z.write(cli, cli.name)
        for notice in NOTICES:
            z.write(root / notice, Path(notice).name)
        # Ship just the synthetic inputs and configs, never local exports.
        for name in EXAMPLES:
            path = root / "examples" / name
            z.write(path, path.relative_to(root))
    with zipfile.ZipFile(archive) as z:
        bad_file = z.testzip()
        if bad_file:
            raise OSError(f"Poškodený súbor {bad_file}")
    print(archive)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    cmd = parser.add_subparsers(dest="action", required=True)
    cmd.add_parser("version")
    cmd.add_parser("source")
    release = cmd.add_parser("bump")
    release.add_argument("kind", choices=("major", "minor", "patch"))
    release.add_argument("--version", default=os.environ.get("VERSION_OVERRIDE", ""))
    package = cmd.add_parser("windows")
    package.add_argument("--bin-dir", type=Path, default=ROOT / "target/release")
    args = parser.parse_args()
    if args.action == "version":
        print(label())
    elif args.action == "source":
        package_source()
    elif args.action == "bump":
        new = bump(args.kind, args.version)
        print(f"v{new}")
        if "GITHUB_OUTPUT" in os.environ:
            with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
                print(f"version={new}\ntag=v{new}", file=out)
    else:
        package_windows(args.bin_dir)


if __name__ == "__main__":
    main()

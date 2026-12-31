"""Replay both production web builds against identical local browser actions."""
from collections import Counter
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory, mkdtemp
from zipfile import ZipFile

from blood_reference import ROOT, TARGET, extract


def run(root, env, *args):
    subprocess.run(["npm", "--prefix", "web", "run", *args], cwd=root, env=env, check=True)


def contents(path):
    if path.suffix == ".xlsx":
        with ZipFile(path) as book:
            return {k: book.read(k) for k in book.namelist()}
    return path.read_bytes()


def main():
    env = dict(os.environ, MEASURE_BROWSER="chromium", MEASURE_CHANNEL="chrome",
               MEASURE_COMPARE_PIXELS="1", MEASURE_TEST_OFFLINE="full")
    env.pop("MEASURE_TEST_URL", None)
    if os.name == "nt":
        raise SystemExit("Run the local pixel comparison on a Mac or Linux with Chrome.")
    with TemporaryDirectory(prefix="screen-check-", dir=TARGET) as tmp:
        folder = Path(tmp).resolve()
        source = folder / "reference"
        source.mkdir()
        extract(source, web=True)
        for directory in ("web/node_modules", "web/dist/atlas"):
            target = source / directory
            target.parent.mkdir(parents=True, exist_ok=True)
            target.symlink_to((ROOT / directory).resolve(strict=True), target_is_directory=True)
        local = source / "target"
        wasm = local / "wasm32-wasip1/browser/measure-web.wasm"
        wasm.parent.mkdir(parents=True)
        shutil.copyfile(TARGET / "baseline/measure.wasm", wasm)
        run(source, dict(env, CARGO_TARGET_DIR=str(local)), "build", "--", "--ui-only")

        # Only the test driver is shared. The reference app has already
        # been built from the pinned commit, including its original worker.
        program = "web/tests/browser.mjs"
        shutil.copyfile(ROOT / program, source / program)
        before, after = folder / "before", folder / "after"
        run(source, dict(env, MEASURE_COMPARE_OUTPUT=str(before),
                         CARGO_TARGET_DIR=str(TARGET / "rust-reference-build")), "test:browser")
        run(ROOT, dict(env, MEASURE_COMPARE_OUTPUT=str(after)), "test:browser")

        names = {p.name for p in before.iterdir()}
        if names != {p.name for p in after.iterdir()}:
            raise SystemExit("Different screenshots or downloads")
        counts = Counter(Path(name).suffix for name in names)
        if not all(counts[ext] for ext in (".pdf", ".csv", ".xlsx", ".png")):
            raise SystemExit("Incomplete browser comparison")
        changed = [name for name in sorted(names) if contents(before / name) != contents(after / name)]
        if changed:
            audit = Path(mkdtemp(prefix="changed-screens-", dir=TARGET))
            for name in changed:
                shutil.copyfile(before / name, audit / ("rust-" + name))
                shutil.copyfile(after / name, audit / ("blood-" + name))
            raise SystemExit(f"Different content in {audit.name}: " + ", ".join(changed))
        print("Identical captures and downloads", dict(sorted(counts.items())))


if __name__ == "__main__":
    main()

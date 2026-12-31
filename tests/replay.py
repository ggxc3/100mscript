"""Replay synthetic input combinations through the release CLI and optional web module.

Run python3 tests/replay.py --web after building both targets. No compiler,
test database or network connection is needed to run the cases.
"""
import argparse
from collections import Counter
import hashlib
from io import BytesIO
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from variants import content

ROOT = Path(__file__).resolve().parents[1]
CASES = ROOT / "tests" / "cases"
sys.path.insert(0, str(ROOT / "web" / "bench"))
from workbook import model, parts  # noqa: E402


def load(name):
    return json.loads((CASES / (name + ".json")).read_bytes())


def stable(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":"),
                      default=lambda number: str(number.normalize())).encode()


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def sheet(raw):
    return digest(stable(model(parts(BytesIO(raw)))))


def normalize(value):
    if isinstance(value, str):
        return value.replace("\\", "/")
    if isinstance(value, list):
        return [normalize(v) for v in value]
    if isinstance(value, dict):
        return {key: normalize(v) for key, v in value.items()}
    return value


def outcome(stdout, stderr, changes):
    if stderr:
        assert not stdout and not changes, "Failure left a result or changed a file"
        reason = stderr.decode().strip().splitlines()[-1].strip()
        return {"error": normalize(reason)}
    summary = normalize(json.loads(stdout))
    exports = {path: sheet(data) if path.endswith(".xlsx") else digest(data)
               for path, data in changes.items()}
    assert exports, "No result was written"
    return {key: summary[key] for key in ("exported_rows", "unique_zones", "unique_operators")
            if key in summary} | {
        "summary": digest(stable(summary)), "exports": digest(stable(exports))
    }


def native(binary, task, files):
    with TemporaryDirectory(prefix="100m-cli-") as tmp:
        folder = Path(tmp)
        for f, raw in files.items():
            dest = folder / f
            dest.parent.mkdir(exist_ok=True, parents=True)
            dest.write_bytes(raw)
        config = {**task["config"], "progress_enabled": False}
        proc = subprocess.run([binary, "-"], input=stable(config), cwd=folder,
                              capture_output=True, timeout=60)
        if proc.returncode not in (0, 1) or bool(proc.returncode) != bool(proc.stderr):
            raise AssertionError((proc.returncode, proc.stderr[:200]))
        actual = {f.relative_to(folder).as_posix(): f.read_bytes() for f in folder.rglob("*") if f.is_file()}
        assert not (files.keys() - actual.keys()), "An input was deleted"
        changes = {name: data for name, data in actual.items() if files.get(name) != data}
        return outcome(proc.stdout, proc.stderr, changes)


def web(tasks, samples, script=ROOT / "web/tests/replay.mjs"):
    with TemporaryDirectory(prefix="100m-web-") as tmp:
        folder = Path(tmp)
        for name, raw in samples.items():
            (folder / name).write_bytes(raw)
        result = subprocess.run(["node", script, folder], cwd=ROOT, timeout=120,
                                input=stable(tasks), stdout=subprocess.PIPE, check=True)
        checks = json.loads(result.stdout)
        assert checks.keys() == tasks.keys()
        for item in checks.values():
            if "books" in item:
                item["books"] = [sheet((folder / f).read_bytes()) for f in item["books"]]
        return checks


def inputs(tasks):
    aliases = load("inputs")
    files = {}
    for task in tasks.values():
        for path, name in task["files"].items():
            assert Path(path).parent.as_posix() == "in" and Path(name).name == name
            if name not in files:
                files[name] = content(aliases[name])
    return files


def alias_protection(binary):
    # Unlike a replay with ordinary files, these cases depend on real inode
    # identities. The entire directory belongs to this test.
    with TemporaryDirectory(prefix="100m-links-") as tmp:
        folder = Path(tmp)
        source = folder / "drive.csv"
        source.write_bytes((ROOT / "tests/samples/lte.csv").read_bytes())
        config = folder / "task.json"
        previous = folder / "before.csv"
        previous.write_bytes(b"previous")
        os.link(source, folder / "copy.csv")
        os.link(previous, folder / "second.csv")
        cases = [
            ("copy.csv", previous.name, "vstupný"),
            ("second.csv", previous.name, "rôzne výstupné"),
            ("new.csv", "./new.csv", "rôzne výstupné"),
            ("task.json", previous.name, "konfiguráciu"),
        ]
        if os.name == "posix":
            (folder / "shortcut.csv").symlink_to(source)
            (folder / "alias").symlink_to(folder, target_is_directory=True)
            cases.extend([("shortcut.csv", previous.name, "bežný súbor"),
                          ("new.csv", "alias/new.csv", "rôzne výstupné")])

        def snapshot():
            return {f.name: os.readlink(f) if f.is_symlink() else f.read_bytes()
                    for f in folder.iterdir()}

        for zones, stats, reason in cases:
            config.write_bytes(stable({"file_path": source.name, "progress_enabled": False,
                                       "output_zones_file_path": zones, "output_stats_file_path": stats}))
            before = snapshot()
            proc = subprocess.run([binary, config.name], cwd=folder, capture_output=True, timeout=10)
            assert proc.returncode == 1 and reason in proc.stderr.decode(), (zones, proc.stderr)
            assert not proc.stdout and snapshot() == before, zones
    return len(cases)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--web", action="store_true", help="Also test the WebAssembly worker interface")
    parser.add_argument("--only", default="", help="Part of a case name, e.g. merged_section_titles")
    args = parser.parse_args()
    binary = ROOT / "target/release" / ("measure.exe" if sys.platform == "win32" else "measure")
    tasks = load("requests")
    expected = load("expected")
    assert tasks.keys() == expected.keys()
    tasks = {k: v for k, v in tasks.items() if args.only in k}
    assert tasks, "No matching cases"
    samples = inputs(tasks)
    if not args.only:
        assert samples.keys() == load("inputs").keys()
    count = Counter()
    failures = []
    if not args.only:
        count["destination guards"] = alias_protection(binary)
    actual = web(tasks, samples) if args.web else {}
    for name, task in tasks.items():
        try:
            files = {f: samples[sample] for f, sample in task["files"].items()}
            answer = native(binary, task, files)
            count["CLI rejected" if "error" in answer else "CLI accepted"] += 1
            if args.web:
                answer["web"] = actual[name]
                count.update(actual[name]["checks"])
            else:
                expected[name].pop("web")
            for key in sorted(answer.keys() | expected[name].keys()):
                if answer.get(key) != expected[name].get(key):
                    raise AssertionError(f"{key} expected {expected[name].get(key)}, got {answer.get(key)}")
        except Exception as exc:
            failures.append(name)
            print(name, str(exc)[:700], file=sys.stderr)
    print("Release regression cases", len(tasks), dict(count))
    if failures:
        raise SystemExit(f"{len(failures)} cases failed")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O")
    main()

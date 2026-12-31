"""Compare single calls and batches with the same input and verification.

Run from the root with python3 web/bench/kernels/compare.py. The regular app
never exports the batch helpers or loads the reference implementation.
"""
from pathlib import Path
from statistics import median
from tempfile import TemporaryDirectory
import json
import os
import re
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from blood_reference import REF, TARGET


def original(path):
    return subprocess.check_output(["git", "show", f"{REF}:{path}"], cwd=ROOT).decode()


def number(text, name):
    function, = re.findall(r"^fn number\(s: &str\) -> Option<f64> \{.*?^\}", text, re.M | re.S)
    return function.replace("fn number(", f"pub fn {name}(")


def compile_driver(work):
    host = re.search(r"^host: (\S+)", subprocess.check_output(
        ["rustc", "-vV"], text=True), re.M)[1]
    if host not in ("aarch64-apple-darwin", "aarch64-unknown-linux-gnu", "x86_64-unknown-linux-gnu"):
        raise SystemExit("The standalone benchmark needs Blood's static-library target.")
    (work / "original.rs").write_text(original("src/projection.rs"))
    (work / "numbers.rs").write_text(
        "use crate::blood;\n" + number(original("src/lib.rs"), "legacy") + "\n"
        + number((ROOT / "src/lib.rs").read_text(), "candidate") + "\n"
    )
    shutil.copyfile(ROOT / "src/projection.rs", work / "port.rs")
    shutil.copyfile(HERE / "main.rs", work / "main.rs")
    shutil.copytree(ROOT / "blood", work / "blood", ignore=shutil.ignore_patterns(
        "build", "target", "__pycache__", ".cache", "*.pyc"))
    shutil.copyfile(HERE / "batch.blood", work / "blood/src/bench.blood")
    (work / "workspace.blood").write_text(
        'Workspace { members: ["blood", "blood/cartography", "blood/workflow"] }\n')
    env = os.environ.copy()
    local = ROOT / "target/toolchain/local/bin/blood"
    if local.is_file():
        env.setdefault("BLOOD", str(local))
    subprocess.run([sys.executable, "blood/build.py", work, host],
                   env=env, cwd=work, check=True)
    subprocess.run(["rustc", "--edition=2024", "-O", "-L", f"native={work}",
                    "-l", "static=measurement", "main.rs", "-o", "kernels"],
                   cwd=work, check=True)
    return work / "kernels"


def main():
    TARGET.mkdir(exist_ok=True, parents=True)
    with TemporaryDirectory(prefix="measure-kernels-", dir=TARGET) as tmp:
        binary = compile_driver(Path(tmp))
        output = subprocess.check_output([binary], text=True)
    cases = {}
    for line in output.splitlines():
        task, method, count, ns, error = line.split()
        case = cases.setdefault(task, {"rows": int(count), "max_delta": 0.0, "time_ns": {}})
        assert case["rows"] == int(count)
        case["max_delta"] = max(case["max_delta"], float(error))
        case["time_ns"].setdefault(method, []).append(int(ns))
    assert len(cases) == 4
    for task, case in cases.items():
        assert len(case["time_ns"]) == 3 and all(len(v) == 18 for v in case["time_ns"].values())
        per_entry = {k: round(median(v) / case["rows"], 3) for k, v in case["time_ns"].items()}
        case["ns_per_entry"] = per_entry
        print(task, per_entry, "max delta", case["max_delta"])
    data = {"reference": REF, "rounds": 18, "warmups": 1, "cases": cases}
    output = TARGET / "benchmarks/kernels.json"
    output.parent.mkdir(exist_ok=True)
    output.write_text(json.dumps(data, indent=2) + "\n")


if __name__ == "__main__":
    main()

"""Run desktop test bodies through the Windows product's native linker.

Blood 0.0.28's direct test link rejects a preprocessed MSVC SDK header used
by ui.desktop. Use the same --emit ir toolchain as the application for a
separate test executable. The locked packages, compiler and release sources
remain untouched. Each case runs as its own process with native assertions.
"""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

from build import environment
from distribution import ROOT, source_files

# Only plain, top-level, zero-argument tests. Compare the complete inventory
# with the compiler to catch missing tests or unsupported test forms.
TEST = re.compile(r'^test "([^"\\]+)" (\{.*?^\})$', re.MULTILINE | re.DOTALL)
BOTH = '@target(os: "macos", os: "windows")\n'


def inventory(blood, env, *filters):
    data = subprocess.check_output(
        [blood, "test", "--offline", "--frozen", "--list", "--json", *filters], cwd=ROOT, env=env)
    report = json.loads(data)
    names = {choice["name"] for choice in report["choices"]}
    if not report["ok"] or len(names) != report["listed"] or not names:
        raise ValueError("Incomplete Blood test inventory")
    return names


def stage(root, expected):
    names = []
    calls = []

    def collect(match):
        i = len(names)
        names.append("desktop." + match[1])
        calls.append(f'if id == "{i}" {match[2]}')
        return ""

    for name in source_files():
        if not (name.endswith(".blood") or name == "package.lock" or name.startswith("desktop/host/")):
            continue
        dest = root / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        if name.startswith("desktop/src/"):
            source = (ROOT / name).read_text(encoding="utf-8").replace(BOTH, "")
            if re.search(r"^@(target|skip|timeout|tag)\(", source, re.MULTILINE):
                raise ValueError(f"Unsupported test attribute in {name}")
            if name == "desktop/src/main.blood":
                source, n = re.subn(r"^pub fn main\(\) -> u8 \{.*?^\}$", "", source,
                                    flags=re.MULTILINE | re.DOTALL)
                if n != 1:
                    raise ValueError("Expected one native entry point")
            if name.endswith("_tests.blood"):
                dest = dest.with_name(dest.stem + "_checks.blood")
            dest.write_bytes(TEST.sub(collect, source).encode("utf-8"))
        else:
            shutil.copyfile(ROOT / name, dest)
    if not names or len(set(names)) != len(names) or set(names) != expected:
        raise ValueError(f"Desktop test inventory mismatch: {set(names) ^ expected}")
    runner = """namespace desktop

pub fn main() {
    provide { std.sys.Host } {
        let args = std.os.args()
        if args.len() != 1 { return }
        let id = args[0]
        try {
""" + "        " + "\n        else ".join(calls) + """
        else { return }
        std.sys.Stdio.write_out("verified $id")?
        } catch {
            measure.Problem { message } => std.sys.Stdio.eprintln(message),
            std.sys.IoError { .. } => std.sys.Stdio.eprintln("I/O error in desktop verification"),
            _ => std.sys.Stdio.eprintln("Failed desktop verification")
        }
    }
}
"""
    (root / "desktop/src/verify.blood").write_bytes(runner.encode("utf-8"))
    return names


def run_cases(exe, names, env):
    for i, name in enumerate(names):
        print(f"Checking {name}", flush=True)
        result = subprocess.run([exe, str(i)], cwd=ROOT, env=env, stdout=subprocess.PIPE, timeout=120)
        if result.returncode or result.stdout != f"verified {i}".encode():
            raise SystemExit(f"Desktop test failed ({result.returncode}): {name}")
    print(f"Desktop tests passed: {len(names)}", flush=True)


def main():
    if sys.platform not in ("win32", "darwin"):
        raise SystemExit("Use blood test directly on this platform")
    blood, env = environment()
    tests = inventory(blood, env)
    desktop = {name for name in tests if name.startswith("desktop.")}
    rest = tests - desktop
    prefixes = sorted({name.split(".")[0] + "." for name in rest})
    filters = [item for prefix in prefixes for item in ("-k", prefix)]
    if not rest or inventory(blood, env, *filters) != rest:
        raise ValueError("Incomplete non-desktop test selection")
    subprocess.run([blood, "test", "--offline", "--frozen", "--release", *filters],
                   cwd=ROOT, env=env, check=True)
    for var in ("MEASURE_FIXTURES", "MEASURE_RESOURCES"):
        if not env.get(var) or not Path(env[var]).exists():
            raise SystemExit(f"Missing desktop verification input {var}")
    with tempfile.TemporaryDirectory(prefix="measure-tests-") as folder:
        root = Path(folder)
        names = stage(root, desktop)
        exe = root / "checks.exe"
        if os.name == "nt":
            from cross_windows import build_one
            build_one(blood, env, root / "desktop", exe, test_driver=True)
        else:
            subprocess.run([blood, "build", "--release", "--offline", "--frozen", "-o", exe],
                           cwd=root / "desktop", env=env, check=True)
        run_cases(exe, names, env)


if __name__ == "__main__":
    main()

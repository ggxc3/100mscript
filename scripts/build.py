"""Offline release builds. Run setup_blood.py --web once before building."""

import argparse
from pathlib import Path
import os
import shutil
import subprocess
import sys

from setup_blood import ROOT, VERSION, WASM_LIB, check_libm

SUFFIX = ".exe" if os.name == "nt" else ""
LOCAL = ROOT / "target/toolchain/local/bin" / ("blood" + SUFFIX)
RELEASE = ROOT / "target/release"


def compiler():
    binary = os.environ.get("BLOOD", str(LOCAL if LOCAL.exists() else "blood"))
    resolved = shutil.which(binary)
    if not resolved:
        raise SystemExit("Install the compiler with python scripts/setup_blood.py --web")
    return str(Path(resolved).resolve())


def tool(name):
    exe = name + SUFFIX
    choices = [shutil.which(exe), shutil.which(name + "-21" + SUFFIX)]
    if os.getenv("LLVM_BIN"):
        choices.insert(0, Path(os.environ["LLVM_BIN"]) / exe)
    if name == "wasm-ld" and os.getenv("BLOOD_WASM_LD"):
        choices.insert(0, os.environ["BLOOD_WASM_LD"])
    if sys.platform == "darwin":
        choices.extend(Path(f"/opt/homebrew/opt/{pkg}/bin/{exe}") for pkg in ("lld", "lld@21", "llvm", "llvm@21"))
    for candidate in choices:
        if candidate and Path(candidate).is_file():
            # A symlink named wasm-ld selects the WebAssembly driver in LLD.
            return str(Path(candidate).absolute())
    raise SystemExit(f"Missing {exe}. Install LLVM 21 with LLD.")


def environment():
    env = dict(os.environ, BLOOD_TOOLCHAIN="local", BLOOD_OFFLINE="1")
    blood = compiler()
    version = subprocess.check_output([blood, "--version"], env=env, text=True)
    if not version.startswith(f"blood {VERSION} "):
        raise SystemExit(f"Expected Blood {VERSION}, found {version}")
    subprocess.run([blood, "pkg", "fetch", "--offline", "--frozen"], cwd=ROOT, env=env, check=True)

    return blood, env


def build(target):
    blood, env = environment()

    def compile_package(package, dest, flags=()):
        dest.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            [blood, "build", "--release", "--offline", "--frozen", *flags, "-o", dest],
            cwd=ROOT / package, env=env, check=True,
        )

    if target in ("desktop", "all", "native"):
        gui = target == "desktop" or (target == "all" and sys.platform in ("darwin", "win32"))
        if os.name == "nt":
            from cross_windows import binaries
            binaries(blood, env, RELEASE, gui=gui)
        else:
            compile_package("native", RELEASE / "measure")
            if gui:
                from resources import pack
                compile_package("desktop", RELEASE / "100mscript")
                pack(RELEASE / "100mscript.pack")
    if target == "bench":
        compile_package("web/bench/native", RELEASE / ("compare_web" + SUFFIX))
    if target == "freemap":
        compile_package("scripts/freemap", RELEASE / ("build_freemap" + SUFFIX))
    if target in ("panel", "wasm", "all"):
        env["BLOOD_WASM_LD"] = tool("wasm-ld")
        cache = ROOT / "web/.cache"
        flags = ["--emit", "cdylib", "--target", "wasm32-unknown-unknown"]
        compile_package("web/panel", cache / "panel.wasm", flags)
        if target != "panel":
            check_libm(WASM_LIB)
            forwarder = ROOT / "target/toolchain" / ("measure-wasm-ld" + SUFFIX)
            compile_package("scripts/wasm_link", forwarder)
            env["MEASURE_WASM_LD"] = env["BLOOD_WASM_LD"]
            env["MEASURE_WASM_LIBM"] = str(WASM_LIB)
            env["BLOOD_WASM_LD"] = str(forwarder)
            compile_package("web/engine", cache / "measure.wasm", flags + ["--wasm-stack-size", "4194304"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", nargs="?", choices=("native", "desktop", "freemap", "bench", "panel", "wasm", "all"), default="all")
    build(parser.parse_args().target)

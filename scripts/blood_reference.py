"""Build the unchanged reference without checking out or mutating main.

Requires the git object below, pinned Rust dependencies and the wasm32-wasip1
target. Does not read the user's settings, measurements or installed app.
"""
from pathlib import Path
from tempfile import TemporaryDirectory
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import tarfile

REF = Path(__file__).with_suffix(".txt").read_text(encoding="ascii").strip()
ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / os.environ.get("CARGO_TARGET_DIR", "target")
SUFFIX = ".exe" if os.name == "nt" else ""


def extract(folder, web=False):
    archive = folder / "reference.tar"
    parts = ["Cargo.toml", "Cargo.lock", "rust-toolchain", "build.rs", "src/", "tests/", "assets/fonts/"]
    if web:
        parts += ["web/", "examples/",
                  "assets/*.svg", "assets/tunely.json", "assets/icon.png"]
    else:
        parts.append("web/bench/native.rs")
    subprocess.run(
        ["git", "archive", "--format=tar", "-o", archive, REF, "--", *parts],
        cwd=ROOT, check=True,
    )
    with tarfile.open(archive) as tar:
        for member in tar:
            name = Path(member.name)
            if name.is_absolute() or ".." in name.parts or not (member.isfile() or member.isdir()):
                raise ValueError(f"Unexpected git member {member.name}")
            if member.isfile():
                target = folder / name
                target.parent.mkdir(exist_ok=True, parents=True)
                with tar.extractfile(member) as src, target.open("xb") as dst:
                    shutil.copyfileobj(src, dst)


def build_windows(dest):
    """Match the optional local Mac to MinGW cross-build, without GPUI."""
    from cross_windows import TARGET as triple, compiler_tools

    with TemporaryDirectory(prefix="rust-win-", dir=TARGET) as folder:
        root = Path(folder)
        extract(root)
        llvm = Path(os.environ.get("LLVM_BIN", "/opt/homebrew/opt/llvm@21/bin"))
        env = compiler_tools(llvm, root)
        cache = (TARGET / "rust-reference-build").resolve()
        env["CARGO_TARGET_DIR"] = str(cache)
        subprocess.run(["cargo", "build", "--locked", "--release", "--no-default-features",
                        "--target", triple, "--bin", "measure"], cwd=root, env=env, check=True)
        binary = cache / triple / "release" / "measure.exe"
        shutil.copyfile(binary, dest / "measure.exe")
        print("Windows reference", REF, hashlib.sha256(binary.read_bytes()).hexdigest())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--native", action="store_true", help="Skip the browser build.")
    parser.add_argument("--windows", action="store_true", help="Cross-build only the Windows x64 CLI on Mac.")
    parser.add_argument("--out", type=Path, default=TARGET / "baseline")
    args = parser.parse_args()
    TARGET.mkdir(exist_ok=True, parents=True)
    args.out.mkdir(exist_ok=True, parents=True)
    if args.windows:
        return build_windows(args.out)
    env = os.environ.copy()
    # Share dependencies between repeated reference builds, never artifacts
    # bearing the same crate and executable names with the candidate build.
    cache = TARGET / "rust-reference-build"
    env["CARGO_TARGET_DIR"] = str(cache.resolve())
    with TemporaryDirectory(prefix="rust-src-", dir=TARGET) as path:
        root = Path(path)
        extract(root)
        base = ["cargo", "build", "--locked", "--no-default-features"]
        subprocess.run(
            [*base, "--release", "--example", "compare_web", "--bin", "measure"],
            cwd=root, env=env, check=True,
        )
        binaries = {
            "measure" + SUFFIX: cache / "release" / ("measure" + SUFFIX),
            "compare_web" + SUFFIX: cache / "release/examples" / ("compare_web" + SUFFIX),
        }
        if not args.native:
            # Same flags and profile as web/build/app.mjs in the pinned tree.
            flags = (env["CARGO_ENCODED_RUSTFLAGS"].split("\x1f")
                     if "CARGO_ENCODED_RUSTFLAGS" in env else env.get("RUSTFLAGS", "").split())
            for directory, name in ((Path.home(), "/home/build"), (env.get("CARGO_HOME"), "/cargo"),
                                    (root, "/100mscript")):
                if directory:
                    flags.append(f"--remap-path-prefix={directory}={name}")
            flags.extend(("-C", "target-feature=+simd128"))
            env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
            subprocess.run(
                [*base, "--target", "wasm32-wasip1", "--features", "web",
                 "--profile", "browser", "--bin", "measure-web"],
                cwd=root, env=env, check=True,
            )
            binaries["measure.wasm"] = cache / "wasm32-wasip1/browser/measure-web.wasm"

        checks = {}
        for filename, src in binaries.items():
            dest = args.out / filename
            shutil.copyfile(src, dest)
            shutil.copymode(src, dest)
            checks[filename] = hashlib.sha256(dest.read_bytes()).hexdigest()
        manifest = {"ref": REF, "sha256": checks}
        (args.out / "reference.json").write_text(json.dumps(manifest, indent=2) + "\n")
        print(json.dumps(manifest, indent=2))


if __name__ == "__main__":
    main()

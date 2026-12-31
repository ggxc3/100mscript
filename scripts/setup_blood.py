"""Install the exact compiler used by the native and WebAssembly builds.

Only build machines need it. Never install on first use of the application
or fetch a toolchain from a Cargo build script. Works offline with --archive.
"""
import argparse
import hashlib
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tarfile
import tempfile
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]
VERSION = "0.0.28"
SHA256 = {
    "linux-x86_64": "6722f48ec0407017595c0539682077132385607710f1657e3766884a6483365b",
    "linux-arm64": "657610f36a2c0b04148a651f2f1308f58ef304e11f2991a4b7e0ad2207db1bce",
    "macos-arm64": "67037f4b13d6e8eacfd9f320dac2a02f9f6fe393263bed06d02ba281db2d9ee1",
    "windows-x86_64": "096ab95093b94792736121437f43f5eed7a240d14030196c126db79dd1f6aa0b",
}


def host():
    os_name = platform.system().lower().replace("darwin", "macos")
    cpu = platform.machine().lower().replace("amd64", "x86_64").replace("aarch64", "arm64")
    name = f"{os_name}-{cpu}"
    if name not in SHA256:
        raise SystemExit(f"No pinned Blood {VERSION} compiler for {name}")
    return name


def install(archive, dest, system):
    """Verify before unpacking. Only copy ordinary files inside the new tree."""
    digest = hashlib.sha256()
    with archive.open("rb") as src:
        for chunk in iter(lambda: src.read(1024 * 1024), b""):
            digest.update(chunk)
    if digest.hexdigest() != SHA256[system]:
        raise ValueError(f"Unexpected SHA-256 for Blood {VERSION} {system}")
    windows = system.startswith("windows-")
    # Windows ships bin/ and share/ while Unix keeps std-store beside blood.
    base = dest if windows else dest / "bin"

    def copy(name, source):
        path = base / name
        if "\\" in name or ":" in name or name.startswith("/") or ".." in path.parts:
            raise ValueError(f"Invalid compiler path {name}")
        path.parent.mkdir(parents=True, exist_ok=True)
        with source, path.open("xb") as out:
            shutil.copyfileobj(source, out)

    if windows:
        with zipfile.ZipFile(archive) as files:
            for item in files.infolist():
                if not item.is_dir():
                    copy(item.filename, files.open(item))
        std = dest / "share/blood/std-store"
    else:
        with tarfile.open(archive, "r:gz") as files:
            for item in files:
                if item.isdir():
                    continue
                if not item.isfile():
                    raise ValueError(f"Invalid compiler member {item.name}")
                copy(item.name, files.extractfile(item))
                if item.mode & 0o111:
                    (base / item.name).chmod(0o755)
        std = base / "std-store"
    if not (std / "sysroot.k2").is_file():
        raise ValueError("Missing Blood standard library")


def verify(binary):
    env = dict(os.environ, BLOOD_TOOLCHAIN="local", BLOOD_OFFLINE="1")
    version = subprocess.check_output([binary, "--version"], env=env, text=True).strip()
    if not version.startswith(f"blood {VERSION} "):
        raise SystemExit(f"Expected Blood {VERSION}, found {version}")
    print(version)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, help="Local copy of the official archive")
    parser.add_argument("--github", action="store_true", help="Install into RUNNER_TEMP and set step variables")
    args = parser.parse_args()
    system = host()
    dest = (Path(os.environ["RUNNER_TEMP"]) / f"blood-{VERSION}" if args.github
            else ROOT / "target/toolchain/local")
    executable = Path("bin") / ("blood.exe" if system.startswith("windows-") else "blood")
    if not dest.exists():
        dest.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
            archive = args.archive
            if not archive:
                suffix = "zip" if system.startswith("windows-") else "tar.gz"
                name = f"blood-{VERSION}-{system}.{suffix}"
                url = f"https://github.com/anomalyco/blood/releases/download/v{VERSION}/{name}"
                archive = Path(tmp) / name
                print(f"Downloading {name}", flush=True)
                with urllib.request.urlopen(url, timeout=120) as src, archive.open("xb") as dst:
                    shutil.copyfileobj(src, dst)
            staged = Path(tmp) / "install"
            install(archive, staged, system)
            verify(staged / executable)
            staged.rename(dest)
    else:
        verify(dest / executable)
    print(f"Compiler: {dest / executable}")
    if args.github:
        with open(os.environ["GITHUB_PATH"], "a", encoding="utf-8") as out:
            print(dest / "bin", file=out)
        with open(os.environ["GITHUB_ENV"], "a", encoding="utf-8") as out:
            print(f"BLOOD={dest / executable}", file=out)
            print("BLOOD_OFFLINE=1\nBLOOD_TOOLCHAIN=local", file=out)


if __name__ == "__main__":
    main()

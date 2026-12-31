"""Install the exact compiler used by the native and WebAssembly builds.

Only build machines need it. Never install on first use of the application
or fetch any dependencies while processing measurements.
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


WASM_LIB = ROOT / "target/toolchain/wasm/libc.a"
WASI_URL = "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-27/wasi-sysroot-27.0.tar.gz"
SYSROOT_SHA = "7110ac48f5d0b1f6ab67d57aecf52450540dddd790cafdc45f0fdfb429bdab84"
LIBM_SHA = "8e79a8b06402c7a8e93bbed56a17b4827c81e29451f73c3f47669a7ea7494006"


def file_digest(path):
    digest = hashlib.sha256()
    with Path(path).open("rb") as src:
        for chunk in iter(lambda: src.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def check_libm(path):
    if not path.is_file() or file_digest(path) != LIBM_SHA:
        raise SystemExit("Missing or incorrect WebAssembly math archive. Run scripts/setup_blood.py --web")


def install_libm(dest, local=None):
    """Match the original WebAssembly maths for projection and zone boundaries."""
    if dest.exists() and file_digest(dest) == LIBM_SHA and not local:
        return
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        archive = local or Path(tmp) / "wasi.tgz"
        if not local:
            with urllib.request.urlopen(WASI_URL, timeout=180) as src, archive.open("xb") as dst:
                shutil.copyfileobj(src, dst)
        if file_digest(archive) != SYSROOT_SHA:
            raise ValueError("Unexpected SHA-256 for the WebAssembly sysroot")
        staged = Path(tmp) / "libc.a"
        with tarfile.open(archive, "r:gz") as files:
            member = files.getmember("wasi-sysroot-27.0/lib/wasm32-wasi/libc.a")
            if not member.isfile():
                raise ValueError("Invalid sysroot member")
            with files.extractfile(member) as src, staged.open("xb") as dst:
                shutil.copyfileobj(src, dst)
        check_libm(staged)
        staged.replace(dest)


def host():
    os_name = platform.system().lower().replace("darwin", "macos")
    cpu = platform.machine().lower().replace("amd64", "x86_64").replace("aarch64", "arm64")
    name = f"{os_name}-{cpu}"
    if name not in SHA256:
        raise SystemExit(f"No pinned Blood {VERSION} compiler for {name}")
    return name


def install(archive, dest, system):
    """Verify before unpacking. Only copy ordinary files inside the new tree."""
    if file_digest(archive) != SHA256[system]:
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


def fetch_packages(binary, offline, root=ROOT):
    # Blood 0.0.28 treats --frozen as cache-only even on "pkg fetch".
    # Normal "fetch" installs the locked packages without updating the lock.
    # Prove the result can then be used by a fully disconnected build.
    lock = root / "package.lock"
    expected = lock.read_bytes()
    env = dict(os.environ, BLOOD_TOOLCHAIN="local", BLOOD_OFFLINE="1")
    if not offline:
        subprocess.run([binary, "pkg", "fetch"], cwd=root, check=True,
                       env=dict(env, BLOOD_OFFLINE="0"))
        if lock.read_bytes() != expected:
            raise SystemExit("Package lock changed while installing the pinned dependencies")
    subprocess.run([binary, "pkg", "fetch", "--offline", "--frozen"], cwd=root, check=True, env=env)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, help="Local copy of the official archive")
    parser.add_argument("--github", action="store_true", help="Install into RUNNER_TEMP and set step variables")
    parser.add_argument("--web", action="store_true", help="Prepare the WebAssembly math library")
    parser.add_argument("--sysroot", type=Path, help="Local copy of wasi-sysroot-27.0.tar.gz")
    parser.add_argument("--offline", action="store_true", help="Require locally cached packages and archives")
    args = parser.parse_args()
    system = host()
    dest = (Path(os.environ["RUNNER_TEMP"]) / f"blood-{VERSION}" if args.github
            else ROOT / "target/toolchain/local")
    executable = Path("bin") / ("blood.exe" if system.startswith("windows-") else "blood")
    if not dest.exists():
        dest.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
            archive = args.archive
            if not archive and args.offline:
                raise SystemExit("Specify --archive for an offline compiler installation")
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
    fetch_packages(dest / executable, args.offline)
    if args.web or args.sysroot:
        if args.offline and not args.sysroot:
            check_libm(WASM_LIB)
        else:
            install_libm(WASM_LIB, args.sysroot)
    if args.github:
        with open(os.environ["GITHUB_PATH"], "a", encoding="utf-8") as out:
            print(dest / "bin", file=out)
        with open(os.environ["GITHUB_ENV"], "a", encoding="utf-8") as out:
            print(f"BLOOD={dest / executable}", file=out)
            print("BLOOD_OFFLINE=1\nBLOOD_TOOLCHAIN=local", file=out)


if __name__ == "__main__":
    main()

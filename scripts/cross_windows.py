#!/usr/bin/env python3
"""Build a native Windows x64 release or the same targets on macOS with Zig.

Emit Blood's normal Windows entry point and runtime, including all native
sources. Own the final link so both programs have the product resources and
only the command line has a console. No installed compiler files are changed.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from distribution import ROOT, label, package_windows
from resources import assemble

TRIPLE = "x86_64-pc-windows-msvc"
GUI_LIBS = ("d3d12", "dxgi", "dwrite", "dcomp", "dwmapi", "imm32", "ole32", "oleaut32",
            "dxguid", "user32", "gdi32", "shell32", "uuid", "comctl32")


def metadata(folder, product):
    number = label()
    words = number.replace(".", ",") + ",0"
    shutil.copyfile(ROOT / "desktop/host/100mscript.manifest", folder / "app.manifest")
    shutil.copyfile(ROOT / "assets/icon.ico", folder / "app.ico")
    (folder / "app.rc").write_text(f"""
1 ICON "app.ico"
1 24 "app.manifest"
1 VERSIONINFO
FILEVERSION {words}
PRODUCTVERSION {words}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0
FILEOS 0x40004L
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "100mscript"
      VALUE "CompanyName", "Jakub Vysocan"
      VALUE "ProductName", "100mscript"
      VALUE "FileVersion", "{number}"
      VALUE "ProductVersion", "{number}"
      VALUE "InternalName", "{product}"
      VALUE "OriginalFilename", "{product}.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
""", encoding="ascii")


def sources(folder):
    """Use the per-package flags paired with each source by the compiler."""
    flags = native = None
    for line in (folder / "MANIFEST.txt").read_text(encoding="utf-8").splitlines():
        if line.startswith("cflags: "):
            flags = line.split()[1:]
        elif line.startswith("native-cflags: "):
            native = line.split()[1:]
        elif line.startswith("native-src: "):
            if native is None:
                raise ValueError("Missing native build flags")
            yield line.split()[1], native
    if not flags or f"--target={TRIPLE}" not in flags:
        raise ValueError("Expected Windows x64 IR")
    for path in sorted(folder.glob("*.ll")):
        yield path.name, flags


def link(folder, env, gui, *, test_driver=False):
    product = "100mscript" if gui else "measure"
    native = os.name == "nt"
    exe = product + ".exe"

    def run(*cmd):
        subprocess.run(cmd, check=True, cwd=folder, env=env)

    metadata(folder, product)
    run("llvm-rc", "/no-preprocess", "/FO", "app.res", "app.rc")

    def compile_unit(item):
        i, (src, flags) = item
        dst = f"{i}.obj"
        if native:
            run("clang", *flags, "-c", src, "-o", dst)
        elif src.endswith(".ll"):
            run("clang", "--target=x86_64-w64-windows-gnu", "-O3", "-march=x86-64", "-ffp-contract=off",
                "-Wno-override-module", "-ffunction-sections", "-fdata-sections", "-c", src, "-o", dst)
        else:
            cflags = [f for f in flags if f.startswith(("-D", "-std=", "-W"))]
            run("zig", "cc", "-target", "x86_64-windows-gnu", "-O2", *cflags, "-c", src, "-o", dst)
        return dst

    with ThreadPoolExecutor(max_workers=min(6, os.cpu_count() or 2)) as pool:
        objects = list(pool.map(compile_unit, enumerate(sources(folder))))
    libs = ["kernel32", "bcrypt", "ws2_32"]
    if gui:
        libs.extend(GUI_LIBS)
    # The desktop checks use the GUI libraries and read assets from the
    # actual product. Keep stdout so the parent can verify each completion.
    sub = "windows" if gui and not test_driver else "console"
    if native:
        libs.extend(["synchronization", "legacy_stdio_definitions", "msvcrt", "ucrt", "vcruntime"])
        driver = ["clang", f"--target={TRIPLE}", "-fms-runtime-lib=dll", "-fuse-ld=lld",
                  "-Wl,/Brepro", "-Wl,/NODEFAULTLIB:libcmt", "-Wl,/STACK:8388608", "-Wl,/OPT:REF",
                  "-Wl,/OPT:SAFEICF", "-Wl,/DEBUG:NONE", "-Wl,/MANIFEST:NO", f"-Wl,/SUBSYSTEM:{sub}",
                  "-Wl,/ENTRY:mainCRTStartup"]
    else:
        libs.append("api-ms-win-core-synch-l1-2-0")
        driver = ["zig", "cc", "-target", "x86_64-windows-gnu", "-s", "-Wl,--stack,8388608",
                  "-Wl,--gc-sections", f"-Wl,--subsystem,{sub}"]
    run(*driver, *objects, "app.res", *("-l" + name for name in libs), "-o", exe)
    path = folder / exe
    if gui and not test_driver:
        # Attach once, to a freshly linked image. Distribution copies this
        # exact file into both the standalone download and the portable ZIP.
        with path.open("ab") as dest:
            assemble(dest)
    return path


def build_one(blood, env, project, dest, *, test_driver=False):
    env = dict(env, BLOOD_CPU=env.get("BLOOD_CPU", "x86-64"))
    if env.get("LLVM_BIN"):
        env["PATH"] = env["LLVM_BIN"] + os.pathsep + env["PATH"]
    if os.name != "nt":
        env.update(ZIG_GLOBAL_CACHE_DIR=str(ROOT / "target/cross/cache"),
                   ZIG_LOCAL_CACHE_DIR=str(ROOT / "target/cross/local"))
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        folder = Path(tmp) / "ir"
        subprocess.run([blood, "build", "--release", "--frozen", "--offline", "--target", TRIPLE,
                        "--emit", "ir", "-o", folder], cwd=project, env=env, check=True)
        result = link(folder, env, project.name == "desktop", test_driver=test_driver)
        result.replace(dest)


def binaries(blood, env, out, *, gui=True):
    build_one(blood, env, ROOT / "native", out / "measure.exe")
    if gui:
        build_one(blood, env, ROOT / "desktop", out / "100mscript.exe")


if __name__ == "__main__":
    from build import environment

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--llvm-bin", type=Path)
    args = parser.parse_args()
    compiler, env = environment()
    if args.llvm_bin:
        env["LLVM_BIN"] = str(args.llvm_bin.resolve(strict=True))
    output = ROOT / "target/x86_64-pc-windows-gnu/release"
    binaries(compiler, env, output)
    package_windows(output)

#!/usr/bin/env python3
"""Optional local Windows x64 build from macOS using LLVM and Zig.

The primary Windows build runs natively with MSVC and the Windows SDK.
GPUI 0.3.15 needs Microsoft's fxc.exe for release shaders. For a cross-build
only, use GPUI's existing runtime compiler with its HLSL embedded instead of
a path on the build machine. All changes are in a disposable copy. Neither
the Cargo cache nor the project's manifest and lockfile are modified.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from distribution import ROOT, package_windows

TARGET = "x86_64-pc-windows-gnu"
TOOLCHAIN = "x86_64-w64-mingw32"
RENDERER_SHA = "1052bacfcd49c98c655d253a9f021956d73ee732fad74a72880c4ff5100936ed"

# Rust passes the MSVC name for GPUI's COFF manifest and MinGW names for
# pthreads, synchronization and the C runtime. Give Zig the corresponding
# objects/import libraries. Strip only ELF/linker options Zig does not use.
LINKER = r'''#!/bin/bash
set -eu
args=()
for arg in "$@"; do
    dir=${arg#-L}
    if [[ -f "$dir/gpui.lib" ]]; then gpui="$dir/gpui.lib"; fi
done
for arg in "$@"; do
    case "$arg" in
      -lgpui) args+=("${gpui:?missing GPUI manifest}");;
      -lsynchronization) args+=(-lapi-ms-win-core-synch-l1-2-0);;
      -l:libpthread.a) args+=(-lpthread);;
      -lmsvcrt) args+=(-lc);;
      -Wl,--disable-auto-image-base|-Wl,-O1) ;;
      *) args+=("$arg");;
    esac
done
exec zig cc -target x86_64-windows-gnu "${args[@]}"
'''


def compiler_tools(llvm, work):
    if not shutil.which("zig"):
        raise SystemExit("Zig is required on PATH")
    tools = work / "bin"
    tools.mkdir()
    for name in ("ar", "dlltool", "windres"):
        source = llvm / f"llvm-{name}"
        if not source.exists():
            raise SystemExit(f"Missing {source}. Set --llvm-bin to your LLVM bin directory.")
        (tools / f"{TOOLCHAIN}-{name}").symlink_to(source)
    for name, body in [("gcc", LINKER), ("g++", '#!/bin/bash\nexec zig c++ -target x86_64-windows-gnu "$@"\n')]:
        path = tools / f"{TOOLCHAIN}-{name}"
        path.write_text(body)
        path.chmod(0o755)
    cache = ROOT / "target/cross"
    return dict(os.environ,
                PATH=f"{tools}:{llvm}:{os.environ['PATH']}",
                ZIG_GLOBAL_CACHE_DIR=str(cache / "cache"),
                ZIG_LOCAL_CACHE_DIR=str(cache / "local"),
                CARGO_TARGET_DIR=str(ROOT / "target"),
                CC_x86_64_pc_windows_gnu=TOOLCHAIN + "-gcc",
                CXX_x86_64_pc_windows_gnu=TOOLCHAIN + "-g++",
                AR_x86_64_pc_windows_gnu=TOOLCHAIN + "-ar",
                CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=TOOLCHAIN + "-gcc")


def copy_renderer(work):
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--offline", "--locked", "--format-version", "1",
         "--filter-platform", TARGET], cwd=ROOT))
    pkg = next(p for p in metadata["packages"] if p["name"] == "gpui-pre-windows")
    crate = work / pkg["name"]
    shutil.copytree(Path(pkg["manifest_path"]).parent, crate)
    renderer = crate / "src/directx_renderer.rs"
    if pkg["version"] != "0.3.15" or sha256(renderer.read_bytes()).hexdigest() != RENDERER_SHA:
        raise SystemExit("Review the cross-build shader adapter for this GPUI version.")
    hlsl = crate / "src/shaders.hlsl"
    alpha = (crate / "src/alpha_correction.hlsl").read_text()
    hlsl.write_text(hlsl.read_text().replace('#include "alpha_correction.hlsl"', alpha))
    prefix, module, src = renderer.read_text().partition("pub(crate) mod shader_resources {")
    src = src.replace("#[cfg(debug_assertions)]", "").replace("#[cfg(not(debug_assertions))]", "#[cfg(any())]")
    src = src.replace("Fxc::{D3DCOMPILE_DEBUG, D3DCOMPILE_SKIP_OPTIMIZATION, D3DCompileFromFile}",
                      "Fxc::D3DCompile").replace("core::{HSTRING, PCSTR}", "core::PCSTR")
    src = src[:src.index("use windows::Win32::Graphics::{")] + src[src.index("let entry = format!"):]
    src = src[:src.index("let shader_path =")] + '''let shader = include_bytes!("shaders.hlsl");
            let ret = D3DCompile(
                shader.as_ptr().cast(), shader.len(), PCSTR::null(), None, None,
                PCSTR::from_raw(entry.as_ptr()), PCSTR::from_raw(target.as_ptr()), 0, 0,
                ''' + src[src.index("&mut compile_blob,"):]
    renderer.write_text(prefix + module + src)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--llvm-bin", type=Path, default=Path("/opt/homebrew/opt/llvm@21/bin"))
    args = parser.parse_args()
    llvm = args.llvm_bin.absolute()
    out = ROOT / "target" / TARGET / "release"
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="windows-build-") as tmp:
        work = Path(tmp)
        env = compiler_tools(llvm, work)
        copy_renderer(work)
        for folder in ("src", "assets"):
            (work / folder).symlink_to(ROOT / folder, target_is_directory=True)
        for file in ("Cargo.lock", "build.rs"):
            shutil.copyfile(ROOT / file, work / file)
        (work / "Cargo.toml").write_text((ROOT / "Cargo.toml").read_text() + '''
[patch.crates-io]
gpui-pre-windows = { path = "gpui-pre-windows" }
''')
        subprocess.run(["cargo", "build", "--release", "--offline", "--bins", "--target", TARGET],
                       cwd=work, env=env, check=True)
    resources = subprocess.check_output([llvm / "llvm-readobj", "--coff-resources", out / "100mscript.exe"])
    for kind in (b"ICON", b"VERSIONINFO", b"MANIFEST"):
        if b"Type: " + kind not in resources:
            raise SystemExit(f"Missing Windows resource {kind}")
    package_windows(out)


if __name__ == "__main__":
    main()

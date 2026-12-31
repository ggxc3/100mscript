#!/usr/bin/env python3
"""Optional local Windows x64 build from macOS using LLVM and Zig.

The primary Windows build runs natively with MSVC and the Windows SDK.
GPUI's D3D11 renderer needs Microsoft's fxc.exe for release shaders. For a
cross-build only, embed its HLSL and compile once per pipeline on Windows
unless GPUI_SHADERS_DIR is supplied. All changes use a disposable copy. Neither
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
RENDERER = "gpui_renderer_d3d11"
RENDERER_SHA = "3c4bc2f83bde9d953d20f3f9543a3133ee67281f42c0e98d90864bae07269423"
SHADERS_SHA = "2ad091dc17a94084f160656f1bedd7fb76dbe0691e6a2908bd952cd94695b8e2"

# Keep GPUI's match on module and stage. Each expansion owns its bytecode
# for the life of the process, just as include_bytes! does in a native build.
SHADERS = r'''
    fn compile_shader(name: &str) -> Result<Vec<u8>> {
        use anyhow::Context;
        use windows::{core::PCSTR, Win32::Graphics::Direct3D::{
            Fxc::{D3DCompile, D3DCOMPILE_OPTIMIZATION_LEVEL3}, ID3DBlob,
        }};
        let (module, stage) = name.rsplit_once('_').context("Invalid GPUI shader name")?;
        let (suffix, profile) = match stage {
            "vs" => ("vertex", c"vs_4_1"),
            "ps" => ("fragment", c"ps_4_1"),
            _ => anyhow::bail!("Unknown shader stage {stage}"),
        };
        let entry = std::ffi::CString::new(format!("{module}_{suffix}"))?;
        let source = include_bytes!("shaders.hlsl");
        let (mut code, mut errors): (Option<ID3DBlob>, Option<ID3DBlob>) = (None, None);
        // All pointers refer to live inputs for the duration of D3DCompile.
        // Copy the resulting bytecode before releasing the COM blob.
        let status = unsafe {
            D3DCompile(
                source.as_ptr().cast(), source.len(), PCSTR::null(), None, None,
                PCSTR::from_raw(entry.as_ptr().cast()), PCSTR::from_raw(profile.as_ptr().cast()),
                D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut errors),
            )
        };
        fn bytes(blob: &ID3DBlob) -> &[u8] {
            // A nonempty ID3DBlob owns one contiguous buffer until release.
            unsafe {
                let (ptr, len) = (blob.GetBufferPointer(), blob.GetBufferSize());
                if ptr.is_null() || len == 0 { return &[]; }
                std::slice::from_raw_parts(ptr.cast(), len)
            }
        }
        status.with_context(|| {
            let log = errors.as_ref().map(bytes).unwrap_or_default();
            format!("Compiling {name}: {}", String::from_utf8_lossy(log))
        })?;
        let blob = code.context("Empty shader from D3DCompile")?;
        Ok(bytes(&blob).to_vec())
    }

    macro_rules! compiled_shader {
        ($name:literal) => {{
            static BYTECODE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
            if BYTECODE.get().is_none() {
                let _ = BYTECODE.set(compile_shader($name)?);
            }
            BYTECODE.get().unwrap().as_slice()
        }};
    }

'''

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
    pkg = next((p for p in metadata["packages"] if p["name"] == RENDERER), None)
    if not pkg or pkg["version"] != "0.3.0":
        raise SystemExit("Review the cross-build shader adapter for this GPUI version.")
    crate = work / pkg["name"]
    shutil.copytree(Path(pkg["manifest_path"]).parent, crate)
    renderer = crate / "src/directx_renderer.rs"
    hlsl = crate / "src/shaders.hlsl"
    if (sha256(renderer.read_bytes()).hexdigest() != RENDERER_SHA or
            sha256(hlsl.read_bytes()).hexdigest() != SHADERS_SHA):
        raise SystemExit("Review the cross-build shader adapter for this GPUI version.")
    manifest = crate / "Cargo.toml"
    # No fxc build step in this copy. The Windows SDK is still used by
    # native builds, where the registry crate is left intact.
    manifest.write_text(manifest.read_text().replace('build = "build.rs"', 'build = false')
                        .replace('"Win32_Graphics_Direct3D",',
                                 '"Win32_Graphics_Direct3D", "Win32_Graphics_Direct3D_Fxc",'))
    src = renderer.read_text()
    renderer.write_text(src[:src.index("    macro_rules! compiled_shader")] + SHADERS
                        + src[src.index("    pub(crate) fn shader_bytes("):])
    return hlsl.read_bytes()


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
        patch = ""
        hlsl = None
        if not env.get("GPUI_SHADERS_DIR"):
            hlsl = copy_renderer(work)
            patch = f'\n[patch.crates-io]\n{RENDERER} = {{ path = "{RENDERER}" }}\n'
        else:
            env["GPUI_SHADERS_DIR"] = str(Path(env["GPUI_SHADERS_DIR"]).resolve(strict=True))
        for folder in ("src", "assets", "blood", "web"):
            (work / folder).symlink_to(ROOT / folder, target_is_directory=True)
        for file in ("Cargo.lock", "build.rs", "workspace.blood"):
            shutil.copyfile(ROOT / file, work / file)
        (work / "Cargo.toml").write_text((ROOT / "Cargo.toml").read_text() + patch)
        subprocess.run(["cargo", "build", "--release", "--offline", "--bins", "--target", TARGET],
                       cwd=work, env=env, check=True)
    resources = subprocess.check_output([llvm / "llvm-readobj", "--coff-resources", out / "100mscript.exe"])
    for kind in (b"ICON", b"VERSIONINFO", b"MANIFEST"):
        if b"Type: " + kind not in resources:
            raise SystemExit(f"Missing Windows resource {kind}")
    if hlsl is not None:
        exe = out / "100mscript.exe"
        imports = subprocess.check_output([llvm / "llvm-readobj", "--coff-imports", exe])
        if hlsl not in exe.read_bytes() or b"D3DCompile " not in imports:
            raise SystemExit("Missing GPUI shader source or D3DCompile import")
    package_windows(out)


if __name__ == "__main__":
    main()

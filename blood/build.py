"""Build the Blood library and generate borrow-checked host bindings.

Only a small ABI is used: fixed-width scalars and slices of those or flat
C structs. The host lends the buffers for one synchronous call. Blood never
retains a pointer. No user files or network access are needed to compile.
"""
from pathlib import Path
import os
import re
import shutil
import subprocess
import sys

if not __debug__:
    sys.exit("ABI verification requires Python assertions")

project = Path(__file__).resolve().parent
out = Path(sys.argv[1]).resolve()
target = sys.argv[2]
wasm = target == "wasm32-wasip1"
windows = "-windows-" in target
lib = out / ("measurement.lib" if target.endswith("windows-msvc") else "libmeasurement.a")
llvm = Path(os.environ.get("LLVM_BIN", "/opt/homebrew/opt/llvm@21/bin"))


def tool(name):
    binary = llvm / (name + ".exe" if os.name == "nt" else name)
    return str(binary) if binary.is_file() else name


local = project.parent / "target/toolchain/local/bin" / ("blood.exe" if os.name == "nt" else "blood")
blood = os.environ.get("BLOOD") or (str(local) if local.exists() else "blood")
os.environ["BLOOD_TOOLCHAIN"] = "local"
os.environ["BLOOD_OFFLINE"] = "1"
if not subprocess.check_output([blood, "--version"], text=True).startswith("blood 0.0.28 "):
    sys.exit("100mscript requires Blood 0.0.28")

c_types = {"f32": "float", "f64": "double", "": "void"}
for bits in (8, 16, 32, 64):
    c_types[f"i{bits}"] = f"int{bits}_t"
    c_types[f"u{bits}"] = f"uint{bits}_t"
scalars = set(c_types) - {""}
c_prototypes = {}
layout = {}
structs = {}
rust = ["// Generated from blood/src, never edit this file."]
symbols = []
roots = []
source = "\n".join(p.read_text() for p in sorted((project / "src").glob("*.blood")))
source = re.sub(r"//.*", "", source)


def pairs(text):
    for part in text.split(","):
        if part.strip():
            key, value = part.split(":")
            yield key.strip(), value.strip()


for name, fields in re.findall(r"@repr\(C\)\s+@derive\(Copy\)\s+pub struct (\w+)\s*\{([^}]+)\}", source):
    items = list(pairs(fields))
    assert name not in structs and all(t in scalars for _, t in items), name
    structs[name] = items
    c_types[name] = "measure_" + name
    rust += ["#[repr(C)]", "#[derive(Default, Debug, Clone, Copy, PartialEq)]",
             f"pub struct {name} {{"]
    rust.extend(f"pub {k}: {t}," for k, t in items)
    rust.append("}")
    # C and Rust both lay out the supported integer/float fields by natural
    # alignment on arm64, x86_64 and wasm32. Verify each member separately
    # (including implicit tail padding), not just the overall struct size.
    offset, alignment = 0, 1
    rust.append("const _: () = {")
    for field, ty in items:
        width = int(ty[1:]) // 8
        alignment = max(alignment, width)
        offset += (-offset) % width
        rust.append(f"assert!(std::mem::offset_of!({name}, {field}) == {offset});")
        offset += width
    size = offset + (-offset) % alignment
    layout[name] = (size, alignment)
    rust.append(f"assert!(size_of::<{name}>() == {size} && align_of::<{name}>() == {alignment});")
    rust.append("};")

if not wasm:
    rust.append("""
unsafe extern "C" { fn blood_last_trap_code() -> i32; }
#[inline]
fn check_trap(name: &str) {
    // Must run on the calling thread, before any other Blood export. A
    // failed native call returns a zero sentinel that could look plausible.
    let code = unsafe { blood_last_trap_code() };
    assert_eq!(code, 0, "Blood {name} trap {code}");
}
""")

pattern = r'@export\("measure_(\w+)"\)\s+pub fn (\w+)\s*\(([^)]*)\)\s*(?:->\s*(\w+))?\s*(?:needs\s*\{[^}]*\}\s*)?\{'
for sym, function, args, result in re.findall(pattern, source):
    assert sym not in symbols and (not result or result in scalars), sym
    symbols.append(sym)
    decl, proto, call, locals_, refs = [], [], [], [], []
    c_args = []
    for i, (arg, ty) in enumerate(pairs(args)):
        var = f"a{i}"
        mutable = arg.startswith("mut ")
        vector = ty.startswith("[")
        t = ty.strip("[]")
        assert t in scalars or t in structs, (function, ty)
        borrowed = mutable or vector or t in structs
        style = "mut " if mutable else ""
        if borrowed:
            c_args.append(("" if mutable else "const ") + c_types[t] + " *")
        else:
            c_args.append(c_types[t])
        if vector:
            c_args.append("size_t")
        decl.append(f"{var}: " + (f"&{style}" if borrowed else "") + ty)
        if vector:
            proto.extend([f"{var}: *{'mut' if mutable else 'const'} {t}", f"n{i}: usize"])
            call.extend([f"{var}.as_{'mut_' if mutable else ''}ptr()", f"{var}.len()"])
            init = f"Vec.new<{t}>()"
        else:
            proto.append(f"{var}: " + (("*mut " if mutable else "*const ") if borrowed else "") + t)
            call.append(var)
            init = "0.0" if t.startswith("f") else "0"
            if t in structs:
                init = t + " { " + ", ".join(k + (": 0.0" if v.startswith("f") else ": 0") for k,v in structs[t]) + " }"
        locals_.append(f"let {var}" + ("" if vector else f": {t}") + " = " + init)
        refs.append(style + var)
    c_prototypes[sym] = (c_types[result],c_args)
    ret = f" -> {result}" if result else ""
    # Unsafe handles must be created and consumed only by their RAII owner.
    visibility = "pub(crate)" if "handle:" in args or sym.endswith("_open") else "pub"
    # Generated signature length follows the external ABI.
    if len(decl) > 7:
        rust.append("#[allow(clippy::too_many_arguments)]")
    rust += ["#[inline]", f"{visibility} fn {sym}({', '.join(decl)}){ret} {{",
             f'unsafe extern "C" {{ fn measure_{sym}({", ".join(proto)}){ret}; }}']
    invoke = f"unsafe {{ measure_{sym}({', '.join(call)}) }}"
    if wasm:
        rust.append(invoke)
    else:
        rust.append(("let result = " if result else "") + invoke + ";")
        rust.append(f'check_trap("{sym}");')
        if result:
            rust.append("result")
    rust.append("}")
    # The IR emitter only traverses functions reachable from its entry.
    # This synthetic entry is *never linked* into the application.
    roots.append("if true {\n" + "\n".join(locals_) +
                 "\n" + ("let _ignored = " if result else "") + function + "(" + ", ".join(refs) + ")\n}")

assert len(symbols) == source.count("@export(") > 0, "Unrecognized Blood ABI signature"
(out / "blood.rs").write_text("\n".join(rust) + "\n")
if not wasm:
    triple = {
        "aarch64-apple-darwin": "macos-arm64",
        "x86_64-unknown-linux-gnu": "linux-x64",
        "aarch64-unknown-linux-gnu": "linux-arm64",
        "x86_64-pc-windows-gnu": "windows-x64",
        "x86_64-pc-windows-msvc": "windows-x64",
        "aarch64-pc-windows-msvc": "windows-arm64",
    }.get(target)
    if not triple:
        sys.exit(f"Unsupported Blood desktop target {target}")
    env = os.environ.copy()
    if target.startswith("x86_64"):
        env.setdefault("BLOOD_CPU", "generic")
    if windows:
        # Native Windows otherwise calls lld-link directly, bypassing our
        # compiler driver and linking a DLL instead of the COFF archive.
        env.update(MEASURE_COFF_CC=env.get("BLOOD_CC") or tool("clang"),
                   MEASURE_COFF_AR=tool("llvm-ar"),
                   BLOOD_WIN_DIRECT_LLD="0",
                   BLOOD_CC=env["MEASURE_BUILD_SCRIPT"])
    # Give the PE output and the import library different paths on MSVC.
    # The driver writes the same archive to both staging paths.
    artifact = out / "measure-coff.dll" if windows else lib
    subprocess.run([blood, "build", "--release", "--offline", "--target", triple,
                    "--emit", "cdylib" if windows else "staticlib",
                    "--emit-header", str(out / "measure.h"), "-o", str(artifact)],
                   cwd=project, check=True, env=env)
    if windows:
        with artifact.open("rb") as f:
            if f.read(8) != b"!<arch>\n":
                sys.exit("Expected a COFF static archive")
        artifact.replace(lib)
        artifact.with_suffix(".lib").unlink(missing_ok=True)
        if target == "x86_64-pc-windows-gnu":
            # Use the same nonlocal jump as MinGW's x64 UCRT setjmp.h.
            # A normal wrapper would invalidate the saved stack frame.
            rename = "_setjmp=__intrinsic_setjmp"
        else:
            # MSVC's math.h inlines hypotf. The single-precision UCRT entry
            # point has a leading underscore. MinGW supplies its own alias.
            rename = "hypotf=_hypotf"
        subprocess.run([tool("llvm-objcopy"), f"--redefine-sym={rename}", lib], check=True)
        names = subprocess.check_output([tool("llvm-nm"), lib], text=True)
        old, new = rename.split("=")
        assert f" U {old}\n" not in names and f" U {new}\n" in names, rename
        for sym in ["measure_" + x for x in symbols] + ["blood_last_trap_code"]:
            assert " T " + sym + "\n" in names, sym
    # Do not silently link a stale or misinterpreted signature. Use the
    # compiler's own emitted header as an independent source of truth.
    header = (out / "measure.h").read_text()
    actual = {}
    for result, sym, args in re.findall(r"^extern (\w+) measure_(\w+)\(([^)]*)\);", header, re.M):
        types = [] if args == "void" else [
            re.sub(r"\w+$", "", part.strip()).strip() for part in args.split(",")
        ]
        actual[sym] = result, types
    for sym, expected in c_prototypes.items():
        assert actual.get(sym) == expected, (sym, expected, actual.get(sym))
    assert set(actual) == set(c_prototypes)
    assert "extern int32_t blood_last_trap_code(void);" in header
    for name, items in structs.items():
        cname = c_types[name]
        fields = re.search(r"typedef struct " + cname + r" \{([^}]+)\}", header)
        assert fields
        declarations = [x.strip() for x in fields[1].strip().splitlines()]
        assert len(declarations) == len(items), name
        for line, (field, ty) in zip(declarations, items):
            # The compiler appends '_' to C/C++ keywords such as 'template'.
            assert line in (f"{c_types[ty]} {field};", f"{c_types[ty]} {field}_;"), (name, line)
        size, align = layout[name]
        assert f"sizeof({cname}) == {size}," in header, name
        assert f"alignof({cname}) == {align}," in header, name
    sys.exit(0)

# Blood does not ship a Wasm staticlib target. Lower the supported LLVM IR
# output into one object, using WASI libc for all C symbols. In particular
# malloc/free and memory growth MUST have a single owner in a Wasm instance.
staging = out / "workspace"
pkg = staging / "blood"
staging.mkdir(exist_ok=True)
(staging / "workspace.blood").write_text('Workspace { members: ["blood", "blood/cartography", "blood/workflow"] }\n')
pkg.mkdir(exist_ok=True)
shutil.copyfile(project / "package.blood", pkg / "package.blood")
for component in ("src", "cartography", "workflow"):
    if (pkg / component).is_dir():
        shutil.rmtree(pkg / component)
    shutil.copytree(project / component, pkg / component)
(pkg / "src/roots.blood").write_text("namespace measure\npub fn main() {\n" + "\n".join(roots) + "\n}\n")
ir = out / "ir"
if ir.is_dir():
    shutil.rmtree(ir)
subprocess.run([blood, "build", "measure.main", "--release", "--offline", "--emit", "ir",
                "--target", "wasm32-unknown-unknown", "-o", str(ir)], cwd=pkg, check=True)
runtime, = ir.glob("*-rt.ll")
raw = runtime.read_text()
assert "Freestanding wasm32-unknown-unknown runtime" in raw
def c_runtime(m):
    if m[2].startswith("__blood_"):
        return m[0]
    return "declare " + m[1]
runtime.write_text(re.sub(r"^define hidden ([^\n@]*@(\w+)\([^\n]*?\))[^\n]*\{\n[\s\S]*?^\}", c_runtime, raw, flags=re.M))
parts = sorted(str(p) for p in ir.glob("*.ll") if not p.name.endswith("-entry.ll"))
joined = out / "all.bc"
optimized = out / "opt.bc"
obj = out / "blood.o"
subprocess.run([tool("llvm-link"), *parts, "-o", joined], check=True)
subprocess.run([tool("opt"), "-passes=internalize,globaldce,default<O3>", joined, "-o", optimized], check=True)
subprocess.run([tool("llc"), "-filetype=obj", "-O3", optimized, "-o", obj], check=True)
names = subprocess.check_output([tool("llvm-nm"), obj], text=True)
for sym in symbols:
    assert " T measure_" + sym + "\n" in names, sym
assert "__heap_base" not in names and " T malloc" not in names
subprocess.run([tool("llvm-ar"), "rcs", lib, obj], check=True)

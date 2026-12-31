#!/usr/bin/env python3
"""Check the contents of a locally built release and run the examples on the native OS."""
import argparse
import csv
import json
import mmap
import os
from pathlib import Path
import platform
import shutil
import struct
import subprocess
import sys
import tempfile
import zipfile
import zlib

from distribution import NOTICES, ROOT, current
from resources import SYS_FILES, TAG


def require(ok, message):
    if not ok:
        raise ValueError(message)


def pe64(path, subsystem):
    with path.open("rb") as f:
        header = f.read(64)
        require(header[:2] == b"MZ", path)
        f.seek(struct.unpack_from("<I", header, 60)[0])
        pe = f.read(96)
        require(pe[:4] == b"PE\x00\x00", path)
        require(struct.unpack_from("<H", pe, 4)[0] == 0x8664, "Expected AMD64")
        require(struct.unpack_from("<H", pe, 24)[0] == 0x20B, "Expected PE32+")
        require(struct.unpack_from("<H", pe, 24 + 68)[0] == subsystem, f"Wrong subsystem in {path}")


def embedded_freemap(path, windows):
    # Read the final indexed asset stream independently of the writer, then
    # compare all tiles to their uncompressed source archives.
    with path.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as app:
        tag, size, packed, plain, crc = struct.unpack_from("<16sIIII", app, len(app) - 32)
        start = len(app) - 32 - packed - size
        require(tag == TAG and (start > 0 if windows else start == 0), "Invalid asset trailer")
        index = zlib.decompress(app[start + size:-32], -15)
        require(len(index) == plain and zlib.crc32(index) == crc, "Damaged asset directory")
        files = {}
        pos = at = 0
        while at < plain:
            offset, length, count, checksum, n = struct.unpack_from("<IIIII", index, at)
            at += 20
            key = index[at:at + n].decode("utf-8")
            at += n
            require(offset == pos and pos + length <= size and key not in files, key)
            files[key] = (start + pos, length, count, checksum)
            pos += length
        require(at == plain and pos == size, "Incomplete asset directory")

        def compare(key, expected):
            offset, length, count, checksum = files.pop(key)
            data = zlib.decompress(app[offset:offset + length], -15)
            require(data == expected and len(data) == count and zlib.crc32(data) == checksum, key)

        licenses = set()
        for n in range(9):
            with zipfile.ZipFile(ROOT / f"assets/freemap/freemap-{n}.zip") as archive:
                licenses.add(archive.read("ODbL.txt"))
                for key in archive.namelist():
                    if key != "ODbL.txt":
                        compare(key, archive.read(key))
        compare("ODbL.txt", b"\n".join(sorted(licenses)))
        for key in SYS_FILES:
            compare(key, (ROOT / "assets" / key).read_bytes())
        for name in NOTICES:
            if not name.startswith("assets/"):
                compare(Path(name).name, (ROOT / name).read_bytes())
        require(not files, f"Unexpected packaged assets: {list(files)[:3]}")


def screenshot_test(exe, root):
    cwd = root / "Snímky obrazovky"
    cwd.mkdir()
    results = set()
    for name, args in [("home", []), ("meranie", ["--dark", "--compact", root / "examples/meranie_lte.csv"])]:
        output = cwd / (name + ".png")
        env = dict(os.environ, BLOOD_UI_FORCE_WARP="1")
        subprocess.run([exe, "--screenshot", output, *args], cwd=cwd, check=True, env=env, timeout=60)
        data = output.read_bytes()
        require(data.startswith(b"\x89PNG\r\n\x1a\n") and len(data) > 4000, "Empty desktop frame")
        width, height = struct.unpack_from(">II", data, 16)
        require(width >= 500 and height >= 350, "Incorrect window size")
        results.add(zlib.crc32(data))
    require(len(results) == 2, "The file selection did not change the screen")
    for args in ([], [""], [cwd / "home.png"], [cwd / "meranie.csv"]):
        invalid = subprocess.run([exe, "--screenshot", *args], cwd=cwd, env=env, timeout=15, capture_output=True)
        require(invalid.returncode == 2, "Refuse a missing, invalid or existing screenshot path")
    require(not (cwd / "meranie.csv").exists() and zlib.crc32((cwd / "home.png").read_bytes()) in results,
            "An invalid screenshot call modified the filesystem")


def examples(exe, root, version, wine=None):
    # Legacy installation folders must not change a new job.
    work = root / "clean"
    work.mkdir()
    for folder in ("filters", "filtre_5G"):
        (work / folder).mkdir()
        (work / folder / "old.txt").write_text("invalid rule", encoding="utf-8")
    shutil.copytree(root / "examples", work / "examples")

    def execute(*args):
        cmd = [wine, exe, *args] if wine else [exe, *args]
        p = subprocess.run(cmd, cwd=work, capture_output=True, timeout=30)
        require(p.returncode == 0, p.stderr.decode("utf-8", errors="replace"))
        return p.stdout

    require(execute("--version").decode().strip() == f"100mscript {version}", "CLI version mismatch")
    coverage = json.loads(execute("examples/pokrytie.json"))
    require((coverage["exported_zones"], coverage["exported_rows"], coverage["generated_rows"]) ==
            (5, 20, 17), coverage)
    stats = coverage["coverage_stats"]
    require([(r["mcc"], r["mnc"]) for r in stats] == [(231, i) for i in (1, 2, 3, 6)], stats)
    require((stats[0]["technology"], stats[0]["outside_percent"], stats[0]["inside_percent"]) ==
            ("5G NSA", 40, 20), stats[0])

    def output(name):
        return work / (name.replace("\\", "/") if wine else name)

    with output(coverage["zones_file"]).open(newline="", encoding="utf-8") as f:
        rows = [r for r in csv.DictReader(f, delimiter=";") if r["MNC"] == "1"]
        require([r["5G NR"] for r in rows] == ["yes", "no", "no", "no", "yes"], rows)
        require([(r["SSS-RSRP"], r["SSS-SINR"], r["RSRP"], r["SINR"])
                 for r in rows if r["Generated"] == "yes"] ==
                [("-175.00", "-20.00", "", "")] * 2, rows)
    best_config = json.loads((work / "examples/pokrytie.json").read_text(encoding="utf-8"))
    best_config.update(coverage_export="best_operator", output_zones_file_path="best.csv")
    (work / "best.json").write_text(json.dumps(best_config), encoding="utf-8")
    best = json.loads(execute("best.json"))
    require((best["exported_rows"], best["generated_rows"]) == (5, 2), best)
    with (work / "best.csv").open(newline="", encoding="utf-8") as f:
        selected = list(csv.DictReader(f, delimiter=";"))
        require([r["MNC"] for r in selected] == ["1", "1", "", "", "1"], selected)
        for r, source in zip(selected, rows):
            if source["Generated"] != "yes":
                require(all(r[k] == value for k, value in source.items()), r)
            else:
                require(r["SSS-RSRP"] == "-175.00" and r["SSS-SINR"] == "-20.00", r)
    zones = json.loads(execute("examples/zony.json"))
    require(zones["exported_zones"] == 5 and zones["generated_rows"] == 2, zones)
    require(zones["operator_stats"] == [{"mcc": "231", "mnc": "1", "good": 2, "bad": 3}], zones)
    freq = json.loads(execute("examples/frekvencie.json"))
    require(freq["corrected_mnc"] == 1 and freq["exported_rows"] == 6, freq)
    for name in ("frequency_lte_file", "frequency_5g_file"):
        with output(freq[name]).open(newline="", encoding="utf-8") as f:
            require(next(f) == "\n", name)
            rows = list(csv.DictReader(f, delimiter=";"))
            require(len(rows) == 3 and all(r["Operator_sedi_BW"] == "yes" for r in rows), rows)
    # An explicitly selected non-matching filter must still take effect.
    path = work / "mine.txt"
    path.write_text('"MNC"=6; ("Frequency"=806000000)', encoding="utf-8")
    config = json.loads((work / "examples/frekvencie.json").read_text(encoding="utf-8"))
    config["filter_paths"] = [path.name]
    (work / "custom.json").write_text(json.dumps(config), encoding="utf-8")
    result = json.loads(execute("custom.json"))
    lte = next(r for r in result["frequency_stats"] if r["technology"] == "lte")
    require((lte["rows"], lte["matching"], lte["matching_bw"]) == (3, 0, 0), lte)


def check(windows, screenshots=False):
    version = ".".join(map(str, current()[0]))
    kind = "windows_x64" if windows else "macos_" + platform.machine()
    path = ROOT / f"target/dist/100mscript_{version}_{kind}.zip"
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        with zipfile.ZipFile(path) as z:
            require(z.testzip() is None, "Damaged archive")
            for notice in NOTICES:
                require(z.read(Path(notice).name) == (ROOT / notice).read_bytes(), f"Missing notice: {notice}")
            csv_files = {name for name in z.namelist() if name.lower().endswith(".csv")}
            require(csv_files == {"examples/meranie_lte.csv", "examples/meranie_5g.csv"},
                    "Only the two synthetic CSVs belong in a release")
            require(not any("data" in Path(name).parts for name in z.namelist()),
                    "Private data folder in a release")
            require(not any(set(Path(n).parts) & {"filters", "filtre_5G"} or
                            Path(n).name.lower().startswith("filter_pre_") for n in z.namelist()),
                    "Release contains bundled operator filters")
            if windows:
                z.extractall(root)
        if windows:
            exe = root / "measure.exe"
            desktop = root / "100mscript.exe"
            pe64(desktop, 2)
            pe64(exe, 3)
        else:
            subprocess.run(["ditto", "-x", "-k", path, root], check=True)
            app = root / "100mscript.app"
            subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
            desktop = app / "Contents/MacOS/100mscript"
            exe = root / "measure"
        embedded_freemap(desktop if windows else app / "Contents/Resources/100mscript.pack", windows)
        if screenshots:
            screenshot_test(desktop, root)
        expected = {"AKO_ZACAT.txt", "meranie_5g.csv", "meranie_lte.csv",
                    "pokrytie.json", "zony.json", "frekvencie.json"}
        require({f.name for f in (root / "examples").iterdir()} == expected, "Unexpected example set")
        wine = os.environ.get("MEASURE_WINE") if windows and sys.platform != "win32" else None
        if windows and sys.platform != "win32" and not wine:
            print(f"{path.name}: ZIP, PE, offline Freemap and resources passed. Windows execution skipped on this host.")
        else:
            examples(exe, root, version, wine)
            print(f"{path.name}: archive, offline Freemap, resources, CLI, three example exports and explicit filters passed.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--windows", action="store_true", help="Inspect a Windows cross-build from macOS")
    parser.add_argument("--screenshots", action="store_true", help="Render the native app without opening a window")
    args = parser.parse_args()
    check(args.windows or sys.platform == "win32", args.screenshots)

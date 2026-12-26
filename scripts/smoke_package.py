#!/usr/bin/env python3
"""Check the contents of a locally built release and run the examples on the native OS."""
import argparse
import csv
import json
import mmap
from pathlib import Path
import platform
import shutil
import struct
import subprocess
import sys
import tempfile
import zipfile

from distribution import ROOT, current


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


def embedded_freemap(desktop):
    # Check the final executable byte for byte. A build from a checkout
    # with missing data or a stale map should never pass the portable test.
    with desktop.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as app:
        for n in range(9):
            part = ROOT / f"assets/freemap/freemap-{n}.zip"
            require(zipfile.is_zipfile(part), f"Invalid Freemap data: {part.name}")
            require(app.find(part.read_bytes()) >= 0, f"Missing offline map: {part.name}")
        tunnels = (ROOT / "assets/tunely.json").read_bytes().rstrip()
        require(tunnels and app.find(tunnels) >= 0, "Missing tunnel overlay")


def examples(exe, root, version):
    # The working directory deliberately contains no filter files. The CLI
    # must locate the actual installation resources, including inside the .app.
    work = root / "clean"
    work.mkdir()
    shutil.copytree(root / "examples", work / "examples")

    def execute(*args):
        p = subprocess.run([exe, *args], cwd=work, capture_output=True, timeout=30)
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
    with (work / coverage["zones_file"]).open(newline="", encoding="utf-8") as f:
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
        with (work / freq[name]).open(newline="", encoding="utf-8") as f:
            require(next(f) == "\n", name)
            rows = list(csv.DictReader(f, delimiter=";"))
            require(len(rows) == 3 and all(r["Operator_sedi_BW"] == "yes" for r in rows), rows)
    # Force a miss outside every band. If the stock files were missing, both
    # checks would always return yes and the normal example alone would pass.
    path = work / "examples/meranie_lte.csv"
    path.write_text(path.read_text(encoding="utf-8").replace("806000000", "700000000"), encoding="utf-8")
    result = json.loads(execute("examples/frekvencie.json"))
    lte = next(r for r in result["frequency_stats"] if r["technology"] == "lte")
    require((lte["rows"], lte["matching"], lte["matching_bw"]) == (3, 0, 0), lte)


def check(windows):
    version = ".".join(map(str, current()[0]))
    kind = "windows_x64" if windows else "macos_" + platform.machine()
    path = ROOT / f"target/dist/100mscript_{version}_{kind}.zip"
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        with zipfile.ZipFile(path) as z:
            require(z.testzip() is None, "Damaged archive")
            csv_files = {name for name in z.namelist() if name.lower().endswith(".csv")}
            require(csv_files == {"examples/meranie_lte.csv", "examples/meranie_5g.csv"},
                    "Only the two synthetic CSVs belong in a release")
            require(not any("data" in Path(name).parts for name in z.namelist()),
                    "Private data folder in a release")
            if windows:
                z.extractall(root)
        if windows:
            assets = root
            exe = root / "measure.exe"
            desktop = root / "100mscript.exe"
            pe64(desktop, 2)
            pe64(exe, 3)
        else:
            subprocess.run(["ditto", "-x", "-k", path, root], check=True)
            app = root / "100mscript.app"
            subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
            assets = app / "Contents/Resources"
            desktop = app / "Contents/MacOS/100mscript"
            exe = root / "measure"
        embedded_freemap(desktop)
        for name in ("filters", "filtre_5G"):
            originals = sorted((ROOT / name).glob("*.txt"))
            require(len(originals) == 4, name)
            for original in originals:
                require((assets / name / original.name).read_bytes() == original.read_bytes(), name)
        expected = {"AKO_ZACAT.txt", "meranie_5g.csv", "meranie_lte.csv",
                    "pokrytie.json", "zony.json", "frekvencie.json"}
        require({f.name for f in (root / "examples").iterdir()} == expected, "Unexpected example set")
        if windows and sys.platform != "win32":
            print(f"{path.name}: ZIP, PE, offline Freemap and resources passed. Windows execution skipped on this host.")
        else:
            examples(exe, root, version)
            print(f"{path.name}: archive, offline Freemap, resources, CLI, three example exports and filter discovery passed.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--windows", action="store_true", help="Inspect a Windows cross-build from macOS")
    args = parser.parse_args()
    check(args.windows or sys.platform == "win32")

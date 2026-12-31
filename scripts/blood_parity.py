"""Differential checks against the unmodified measurement CLI.

Use a trusted local snapshot and a native release build. All config
paths are relative to two identical temporary directories. Test the actual
stdin/file-argument protocol, byte output and ordered error diagnostics.
"""
from pathlib import Path
from tempfile import TemporaryDirectory
import argparse
import filecmp
import itertools
import json
import os
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / os.environ.get("MEASURE_TARGET_DIR", "target")
WINE = os.environ.get("MEASURE_WINE")
SUFFIX = ".exe" if os.name == "nt" or WINE else ""
CANDIDATE = "x86_64-pc-windows-gnu/release" if WINE else "release"
BASELINE = ROOT / os.environ.get("MEASURE_BASELINE", TARGET / "baseline")
BINS = [d / ("measure" + SUFFIX) for d in (BASELINE, TARGET / CANDIDATE)]
INPUTS = {"examples/meranie_lte.csv", "examples/meranie_5g.csv"}


def command(workdir, binary, args, data=None):
    cmd = [binary, *args] if not WINE else [WINE, binary, *args]
    run = subprocess.run(cmd, input=data, capture_output=True, cwd=workdir, timeout=60)
    # A compiler trap must never be reported as a matching user error.
    assert run.returncode in (0, 1), (args, run.stderr[:300])
    exports = {
        str(p.relative_to(workdir)): p.read_bytes()
        for p in workdir.rglob("*.csv")
        if p.relative_to(workdir).as_posix() not in INPUTS
    }
    if run.returncode == 0 and args in ([], ["-"], ["config.json"]):
        assert len(exports) == 2, ("Missing CSV exports", list(exports))
    for p in exports:
        (workdir / p).unlink()
    return run.returncode, run.stdout, run.stderr, exports


def check(tmp, arguments, settings=None, *, valid=None):
    data = json.dumps(settings, ensure_ascii=False).encode() if settings is not None else None
    if arguments == ["config.json"]:
        for folder in tmp:
            (folder / "config.json").write_bytes(data)
        data = None
    pair = [command(w, b, arguments, data) for w, b in zip(tmp, BINS)]
    for name, a, b in zip(("code", "stdout", "stderr", "exports"), *pair):
        if a != b:
            raise AssertionError((name, arguments, settings, repr(a)[:500], repr(b)[:500]))
    if valid is not None and (pair[0][0] == 0) != valid:
        raise AssertionError(("unexpected status", arguments, settings, pair[0][2][:500]))
    return pair[0][0] == 0


def check_drives(tmp, nr, lte):
    """Drive past the 4096-row boundary and back, with shared networks."""
    csv5 = ["Date;Time;Latitude;Longitude;MCC;MNC;PCI;NR-ARFCN;SSRef;"
            "SSS-RSRP;SSS-SINR;SS_PBCH-RSRP;SS_PBCH-SINR;Note"]
    csv4 = ["Date;Time;Latitude;Longitude;MCC;MNC;PCI;EARFCN;Frequency;RSRP;SINR;5G NR;PLMN"]
    for i in range(4139):
        sec = i // 5
        t = f"14:{sec // 60:02d}:{sec % 60:02d}.{200 * (i % 5):03d}"
        network = (1, 2, 3, 6)[i // 3 % 4]
        x = f"{17.1 + abs(i - 2048) * 0.00005:.7f}"
        if i % 7 == 0:
            x = x.replace(".", ",")
        if 1100 <= i < 1149:
            x = ""
        head = f"10.9.2026;{t};48.14;{x};231;{network};{i % 91};"
        power = -83 - i % 43
        quality = (i % 23) - 16
        hz = (2120000000, 2130000000, 2149999999, 2150000000)[i // 5 % 4]
        note = '"Žilina; ""úsek""\nB"' if i % 257 == 0 else "č."
        csv5.append(head + f"424000;{hz};{power};{quality};{power - 2},5;{quality + 3};{note}")
        flag = "no" if i % 11 == 0 else "yes"
        csv4.append(head + f"6300;806000000;{power + 4};{quality + 1};{flag};231/0{network}")
    rules = {
        "A priradenie.txt": '("MCC" = 231 AND "MNC" = 1);("Frequency" = 2110000000-2130000000)',
        "B zdieľanie.txt": '("MCC" = 231 AND "MNC" = 2 AND "MNC" = 6);'
                           '("Frequency" = 2130000000-2150000000) OR ("Frequency" = 806000000)',
        "C presná.txt": '("MCC" = 231 AND "MNC" = 3);("MNC" = 2 AND "Frequency" = 2130000000)',
    }
    for folder in tmp:
        for path, rows in [(nr, csv5), (lte, csv4)]:
            (folder / path).write_bytes(("\r\n".join(rows) + "\r\n").encode("utf-8-sig"))
        for path, rule in rules.items():
            (folder / path).write_text(rule, encoding="utf-8")

    windows = [{"start": "10.9.2026 14:02:15.800", "end": "10.9.2026 14:02:19.200"}]
    for paths in ([], list(rules)[:1], sorted(rules, reverse=True)):
        for name in ("zony", "frekvencie"):
            config = json.loads((ROOT / "examples" / (name + ".json")).read_text(encoding="utf-8"))
            for kind in ("center", "segments"):
                yield check(tmp, ["-"], dict(config, filter_paths=paths, zone_mode=kind,
                                             time_windows=windows), valid=True)
        for tech, kind, combined in itertools.product(
            ("lte", "5g_sa", "5g_nsa"), ("segments", "center", "points"), (False, True)
        ):
            options = {"technology": tech, "radius_m": 2000, "use_sinr": True,
                       "antenna_db": 1.25, "building_db": 15, "point_prefer_passing": combined}
            if tech == "5g_nsa":
                options["lte"] = {"input_file_paths": [lte], "sinr_threshold": -4.5}
            settings = {
                "file_path": lte if tech == "lte" else nr,
                "mode": "points" if kind == "points" else "coverage",
                "zone_mode": "center" if kind == "center" else "segments",
                "filter_paths": paths, "coverage": options, "rsrp_threshold": -107.5,
                "coverage_export": "any_network" if combined else "both",
                "time_windows": windows if combined else [], "keep_original_rows": not combined,
            }
            if combined and tech != "lte":
                settings["column_mapping_names"] = {"rsrp": "SS_PBCH-RSRP", "sinr": "SS_PBCH-SINR"}
                settings["output_columns"] = {"zones": [
                    "ID", "MCC", "MNC", "RSRP", "SINR", "SS_PBCH-RSRP", "SS_PBCH-SINR",
                ]}
            yield check(tmp, ["config.json"], settings, valid=True)


def compare_recordings():
    """Run opt-in local cases with both CLIs, retaining no files or file names."""
    from audit_exports import real_cases, run

    if WINE:
        raise SystemExit("--real requires native binaries.")
    for i, (_, config) in enumerate(real_cases(), 1):
        with TemporaryDirectory(prefix="measure-local-") as directory:
            results = [run(config, Path(directory) / str(n), binary=b) for n, b in enumerate(BINS)]
            (old, before), (new, after) = results
            assert old == new, ("Different summary", i)
            assert [p.name for p in before] == [p.name for p in after]
            assert all(filecmp.cmp(a, b, shallow=False) for a, b in zip(before, after)), (
                "Different CSV contents", i)
            print(f"Matching recording case {i}", old["exported_zones"], old["exported_rows"], flush=True)


def main():
    if not __debug__:
        raise SystemExit("Run Python without -O to enable verification.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--drives", action="store_true", help="Also test mixed signals, custom rules and gaps.")
    parser.add_argument("--real", action="store_true", help="Compare private recordings from the local data directory.")
    options = parser.parse_args()
    outcomes = []
    with TemporaryDirectory(prefix="measure-compare-") as directory:
        tmp = [Path(directory, name) for name in ("baseline", "blood")]
        for folder in tmp:
            folder.mkdir()
            (folder / "examples").mkdir()
            for name in INPUTS:
                shutil.copyfile(ROOT / name, folder / name)
            (folder / "rule.txt").write_text(
                "if (MCC == 231) { MNC = 1; }", encoding="utf-8"
            )
            # Old installations can still have these directories. Invalid
            # files there must never affect a job without an explicit path.
            for legacy in ("filters", "filtre_5G"):
                (folder / legacy).mkdir()
                (folder / legacy / "old.txt").write_text("broken", encoding="utf-8")
            (folder / "mine.txt").write_text(
                '"MNC"=2; ("Frequency"=806000000)', encoding="utf-8"
            )
            (folder / "paired.txt").write_text(
                '"MNC"=2; ("Frequency"=806000000) OR ("Frequency"=2120000000)', encoding="utf-8"
            )
        lte = "examples/meranie_lte.csv"
        nr = "examples/meranie_5g.csv"
        for args in (
            ["-h"], ["--help"], ["--version"], ["-V"], ["--preview"],
            ["--preview", nr, lte], ["--preview", "missing.csv"], ["-", "extra"],
            ["a", "b"], ["missing.json"], [""],
        ):
            outcomes.append(check(tmp, args))
        for name in ("pokrytie", "zony", "frekvencie"):
            config = json.loads((ROOT / "examples" / (name + ".json")).read_text(encoding="utf-8"))
            config.pop("filter_paths", None)
            for filters in ({}, {"filter_paths": None}, {"filter_paths": ["paired.txt"]}):
                outcomes.append(check(tmp, ["-"], dict(config, **filters), valid=True))
            # Changing just the LTE assignment in legacy mobile mode
            # deliberately prevents pairing the two radios.
            outcomes.append(check(tmp, ["-"], dict(config, filter_paths=["mine.txt"]), valid=name != "zony"))
            if name == "frekvencie":
                legacy = dict(config, frequency_lte_filter_paths=["mine.txt"])
                outcomes.append(check(tmp, ["-"], legacy, valid=True))
                outcomes.append(check(tmp, ["-"], dict(legacy, filter_paths=[]), valid=True))
            config["filter_paths"] = []
            for args in (["config.json"], [], ["-"]):
                outcomes.append(check(tmp, args, config, valid=True))
            for zone, size, suffix in itertools.product(
                ("segments", "center", "original"), (1.5, 100, 250),
                ("", " _mobile ", " skúška žšč "),
            ):
                settings = dict(config, zone_mode=zone, zone_size_m=size, output_suffix=suffix)
                outcomes.append(check(tmp, ["-"], settings, valid=True))

        for name in ("pokrytie", "zony", "frekvencie"):
            config = json.loads((ROOT / "examples" / (name + ".json")).read_text(encoding="utf-8"))
            config["filter_paths"] = []
            for suffix in ("\u00a0žltý kôň\u2002", "\u2009_mobile\u3000", "\u0085", "\uFEFFtest"):
                outcomes.append(check(tmp, ["-"], dict(config, output_suffix=suffix), valid=True))
        start = {"file_path": nr, "filter_paths": []}
        for change in (
            {"file_path": ""}, {"zone_mode": "grid"}, {"zone_size_m": -1},
            {"coverage_export": "both"}, {"mobile_mode_enabled": True},
            {"mobile_mode_enabled": True, "mobile_nsa_lte_file_path": lte, "mobile_time_tolerance_ms": -1},
            {"mode": "zones", "frequency_mode_enabled": True},
            {"mode": "frequencies", "mobile_mode_enabled": True},
            {"mode": "frequencies", "add_custom_operators": True},
            {"mode": "frequencies", "include_empty_zones": True},
            {"mode": "frequencies", "excluded_original_rows": [1]},
            {"mode": "frequencies", "frequency_5g_bv_mhz": -1},
            {"mode": "frequencies", "frequency_lte_bv_mhz": 1e304},
            {"mode": "frequencies", "input_file_paths": [nr, nr]},
            {"mode": "frequencies", "input_file_paths": [nr]},
            {"mode": "coverage", "mobile_mode_enabled": True},
            {"mode": "coverage", "coverage": {"max_speed_kmh": -1}},
            {"mode": "points", "coverage": {"radius_m": 0}},
            {"mode": "area", "coverage": {"contiguous_files": True}},
            {"mode": "area", "coverage": {"start_segment": 1}},
            {"mode": "coverage", "coverage": {"start_segment": 2, "end_segment": 1}},
            {"mode": "area"},
            {"mode": "points", "coverage": {"municipality_code": "01"}},
            {"mode": "coverage", "coverage": {"lte": {"input_file_paths": [""]}}},
            {"mode": "coverage", "coverage": {"lte": {"input_file_paths": [lte, lte]}}},
            {"mode": "coverage", "coverage": {"lte": {"input_file_paths": [nr]}}, "mobile_nsa_lte_file_path": lte},
            {"mode": "coverage", "coverage": {"template_path": "town.xlsx"}},
            {"mode": "points", "coverage": {"template_path": "stations.xls"}},
            {"mode": "points", "coverage": {"db": True}},
            {"mode": "points", "coverage": {"template_path": "s.xlsx", "db": True}},
            {"mode": "points", "coverage": {"technology": "5g_nsa", "lte": {"input_file_paths": [lte, "2"]}}},
            {"mode": "points", "coverage": {"gsm": {"input_file_paths": [lte]}}},
            {"mode": "points", "coverage": {"lte": {"input_file_paths": [lte]}}},
            {"mode": "points", "coverage": {"technology": "5g_nsa", "lte": {"input_file_paths": [nr]}}},
            {"filter_paths": ["missing.txt"]}, {"filter_paths": ["rule.txt"]},
            {"time_windows": [{"start": "12", "end": ""}]},
            {"output_stats_file_path": nr}, {"output_zones_file_path": "config.json"},
        ):
            outcomes.append(check(tmp, ["config.json"], dict(start, **change), valid=False))

        for tech, gsm, l4, db in itertools.product(
            ("gsm", "lte", "5g_sa", "5g_nsa"), (False, True), (False, True), (False, True)
        ):
            # Missing inputs are deliberate. Distinguish planning errors from
            # first-open errors and keep failure ordering identical.
            opt = dict(technology=tech, db=db, grid_file_path="grid.csv", template_path="štatistika.xlsx")
            if gsm:
                opt["gsm"] = {"input_file_paths": ["gsm.csv"]}
            if l4:
                opt["lte"] = {"input_file_paths": [lte]}
            outcomes.append(check(tmp, ["-"], dict(start, mode="area", coverage=opt), valid=False))
        if options.drives:
            outcomes.extend(check_drives(tmp, nr, lte))
    print("Matching CLI cases:", len(outcomes), "success:", sum(outcomes), "errors:", outcomes.count(False))
    if options.real:
        compare_recordings()


if __name__ == "__main__":
    main()

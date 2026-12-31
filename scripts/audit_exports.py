#!/usr/bin/env python3
"""Verify measure's CSV exports and geometry against source data in temporary folders."""
import argparse
import csv
from decimal import Decimal
import itertools
import json
import math
from pathlib import Path
import random
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "data"
MODES = ("segments", "center", "original")


def mapping(tech):
    nr = tech == "5g"
    return dict(latitude="Latitude", longitude="Longitude", mcc="MCC", mnc="MNC",
                pci="PCI", rsrp="SSS-RSRP" if nr else "RSRP",
                sinr="SSS-SINR" if nr else "SINR")


def standard(path, tech, **kwargs):
    columns = dict(mapping(tech), frequency="NR-ARFCN" if tech == "5g" else "EARFCN")
    return dict(file_path=str(path), column_mapping_names=columns, **kwargs)


def frequencies(paths, **kwargs):
    inputs = []
    for path in paths:
        nr = "5G NR" in path.name
        inputs.append(dict(file_path=str(path), technology="5g" if nr else "lte",
                           frequency_column="SSRef" if nr else "Frequency"))
    return dict(frequency_mode_enabled=True, frequency_inputs=inputs,
                frequency_column_mappings={key: mapping(key) for key in ("lte", "5g")}, **kwargs)


def run(cfg, dest, expected_measurements=None, *, binary=None):
    """Invoke the release CLI with both output paths confined to the audit."""
    if binary is None:
        binary = ROOT / "target/release" / ("measure.exe" if sys.platform == "win32" else "measure")
    dest.mkdir(parents=True, exist_ok=True)
    if cfg.get("frequency_mode_enabled"):
        paths = [dest / f"2100_frequencies_{tech}.csv" for tech in ("5g", "lte")]
        keys = ("frequency_5g_output_path", "frequency_lte_output_path")
    else:
        paths = [dest / "zones.csv", dest / "stats.csv"]
        keys = ("output_zones_file_path", "output_stats_file_path")
    config = dict(cfg, progress_enabled=False, **dict(zip(keys, map(str, paths))))
    p = subprocess.run([binary], cwd=ROOT, input=json.dumps(config), capture_output=True,
                       encoding="utf-8", timeout=300)
    if p.returncode:
        raise RuntimeError(f"{dest.name}: {p.stderr}")
    summary = json.loads(p.stdout)
    for name in ("frequency_5g_file", "frequency_lte_file", "zones_file", "stats_file"):
        summary.pop(name, None)
    measured = verify_counts(cfg, paths, summary)
    if expected_measurements is not None:
        assert measured + summary["excluded_measurements"] == expected_measurements, dest
    return summary, paths


def records(path):
    with path.open(newline="", encoding="utf-8") as f:
        assert next(f) == "\n", path
        reader = csv.DictReader(f, delimiter=";")
        assert reader.fieldnames and len(set(reader.fieldnames)) == len(reader.fieldnames), path
        for row in reader:
            assert None not in row and None not in row.values(), path
            yield row


def verify_counts(cfg, paths, summary):
    """Reconstruct summary counters from the actual files, including generated rows."""
    count = filled = measured = 0
    if cfg.get("frequency_mode_enabled"):
        checks = []
        sources = {i["file_path"] for i in cfg["frequency_inputs"]}
        for tech, path in zip(("5g", "lte"), paths):
            rows = matched = wide = 0
            for row in records(path):
                assert row["Zdrojovy_subor"] in sources and int(row["original_excel_row"]) > 0
                assert row["Operator_sedi"] in ("yes", "no")
                assert row["Operator_sedi_BW"] in ("yes", "no")
                assert row["Operator_sedi_BW"] != "yes" or row["Operator_sedi"] == "yes"
                rows += 1
                matched += row["Operator_sedi"] == "yes"
                wide += row["Operator_sedi_BW"] == "yes"
                measured += int(row["Pocet_merani"])
            checks.append(dict(technology=tech, rows=rows, matching=matched, matching_bw=wide))
            count += rows
        assert checks == summary["frequency_stats"], paths
    else:
        for record in records(paths[0]):
            count += 1
            filled += not record["Riadky_v_zone"]
        with paths[1].open(newline="", encoding="utf-8") as stats:
            table = csv.reader(stats, delimiter=";")
            next(table)
            operators = [dict(mnc=mnc, mcc=mcc, good=int(good), bad=int(bad))
                         for mnc, mcc, good, bad in table]
        assert operators == summary.get("operator_stats", []), paths
        assert sum(o["good"] + o["bad"] for o in operators) == count, paths
    assert (count, filled) == (summary["exported_rows"], summary["generated_rows"]), paths
    assert 0 <= summary["exported_zones"] <= count, paths
    return measured


def check_boundaries(dest):
    """Test synthetic band edges, their adjacent floats and shared rules."""
    from audit_frequency_outputs import create_test_rules, evaluate, load_rules, number
    paths = create_test_rules(dest / "test-rules")
    rules = load_rules(dest / "test-rules")
    bounds = {float(v) for _, _, groups in rules for group in groups
              for key, lo, hi in group if key == "Frequency" for v in (lo, hi)}
    probes = sorted({f for v in bounds for f in (math.nextafter(v, -math.inf), v,
                                                math.nextafter(v, math.inf))})
    inputs = []
    expected = {}
    for tech in ("LTE", "5G NR"):
        path = dest / f"edges {tech}.csv"
        inputs.append(path)
        with path.open("w", newline="", encoding="utf-8") as file:
            w = csv.writer(file, delimiter=";")
            w.writerow([*mapping("lte" if tech == "LTE" else "5g").values(),
                        "Frequency" if tech == "LTE" else "SSRef"])
            for mcc, mnc, hz in itertools.product(("230", "231", "232"), ("1", "2", "3", "6"), probes):
                w.writerow(["48.14", "17.10", mcc, mnc, 10, -85, 7, repr(hz)])
                row = dict(MCC=mcc, MNC=mnc)
                expected[mcc, mnc, hz] = evaluate(row, number(repr(hz)), rules)[0]
    _, files = run(frequencies(inputs, filter_paths=paths), dest / "edges")
    for file in files:
        remaining = expected.copy()
        for row in records(file):
            key = row["MCC"], row["MNC"], float(row["Frekvencia_Hz"])
            assert row["Operator_sedi"] == row["Operator_sedi_BW"] == remaining.pop(key), key
        assert not remaining, file
    print(f"{len(bounds)} distinct boundaries, {2 * len(expected)} verified rows")


def generated_cases(dest, count):
    """Reproducible routes with uneven spacing, repeated positions and missing signals."""
    for seed in range(1, count + 1):
        rng = random.Random(seed)
        paths = []
        measured = 0
        for tech in ("lte", "5g"):
            nr = tech == "5g"
            path = dest / f"{seed}-{'5G NR' if nr else 'LTE'}.csv"
            paths.append(path)
            lat, lon = rng.uniform(47.75, 49.15), rng.uniform(17, 21.5)
            with path.open("w", newline="", encoding="utf-8") as f:
                w = csv.writer(f, delimiter=";")
                w.writerow(["Date", "Time", "UTC", *mapping(tech).values(), "NR-ARFCN" if nr else "EARFCN",
                            "SSRef" if nr else "Frequency", "Info"])
                for i in range(1, rng.randint(50, 200)):
                    if rng.random() < 0.5:
                        lat += rng.random() * 0.001
                        lon += rng.random() * 0.001
                    channel = rng.choice([80, 90, 100])
                    network, pci = rng.choice([1, 2, 3, 6]), rng.randint(0, 6)
                    power = rng.randint(-140, -65) if rng.random() < 0.98 else ""
                    measured += power != ""
                    w.writerow(["01.01.2026", f"00:{i // 60:02}:{i % 60:02}", 0, round(lat, 6), round(lon, 6),
                                231, network, pci, power,
                                rng.randint(-20, 25) if rng.random() < 0.72 else "",
                                channel, channel * 10**7, rng.choice(["ok", "a;b", "čč", 'A "B"', ""])])
        for mode in MODES:
            opts = dict(zone_size_m=rng.choice([25, 50, 100, 150, 200, 500]), zone_mode=mode, filter_paths=[])
            if seed % 4 == 0:
                opts["time_windows"] = [dict(start="2026-01-01T00:00:10", end="2026-01-01T00:00:15")]
            zones = standard(paths[0], "lte", include_empty_zones=seed % 3 == 0,
                             add_custom_operators=seed % 6 == 0,
                             custom_operators=[dict(mcc="231", mnc="99", pci="12")], **opts)
            yield f"route-{seed}-{mode}", zones, None
            yield f"mixed-{seed}-{mode}", frequencies(paths, **opts), measured


def overlapping_tracks(dest, count):
    """Multiple recordings of one road, with variable spacing, gaps and direction."""
    for seed in range(1, count + 1):
        rng = random.Random(1300 + seed)
        paths = []
        lat, lon = rng.uniform(47.75, 49.15), rng.uniform(17, 21.5)
        spans = [(0, 130), (45, 205), (15, 120), (180, 240) if seed % 2 else (217, 248)]
        for i, (start, end) in enumerate(spans[:2 + seed % 3]):
            path = dest / f"road-{seed}-{i}-5G NR.csv"
            paths.append(path)
            samples = list(range(start, end, rng.choice([1, 2, 3])))
            if (i + seed) % 2:
                samples.reverse()
            with path.open("w", newline="", encoding="utf-8") as f:
                w = csv.writer(f, delimiter=";")
                w.writerow(["Date", "Time", *mapping("5g").values(), "NR-ARFCN", "SSRef", "Device"])
                for t, j in enumerate(samples):
                    x = round(lat + math.sin(j / 20) * 0.003 + rng.uniform(-0.00005, 0.00005), 7)
                    y = round(lon + j * 0.00035 + rng.uniform(-0.00005, 0.00005), 7)
                    no_fix = 40 < j < 65 and seed % 4 == 0
                    w.writerow(["20.01.2026", f"12:{t // 60:02}:{t % 60:02}",
                                "" if no_fix else x, "" if no_fix else y, 231, (1, 2, 3, 6)[i],
                                rng.randint(1, 9), rng.randint(-120, -80), rng.randint(-10, 10),
                                425000, 2125000000, f"meter {i}"])
        opts = dict(zone_size_m=rng.choice([25, 50, 100, 200]), filter_paths=[])
        if seed % 2 == 0:
            opts["time_windows"] = [dict(start="2026-01-20T12:00:12", end="2026-01-20T12:00:22")]
        yield seed, paths, opts


def track_rows(path, inputs, radio):
    """Translate sequential IDs back to (file, line) before changing input order."""
    rows = list(records(path))
    if not radio:
        addresses = []
        for source in inputs:
            with source.open(newline="", encoding="utf-8") as f:
                data = csv.DictReader(f, delimiter=";")
                addresses.extend((row["Time"], source.name, i) for i, row in enumerate(data, 2))
        addresses.sort(key=lambda t: t[0])
        for row in rows:
            indexes = [int(x) for x in row["Riadky_v_zone"].split(",") if x]
            assert all(1 <= x <= len(addresses) for x in indexes)
            row["Riadky_v_zone"] = tuple(addresses[x - 1] for x in indexes)
    return sorted(tuple(row.items()) for row in rows)


def check_origin(path, inputs, seed):
    points = {(r["Usek_latitude"], r["Usek_longitude"])
              for r in records(path) if r["Usek"] == "segment_0"}
    # Longitude is strictly monotonic on this synthetic road. Meter 1 has
    # the longest track, running west on even seeds and east on odd seeds.
    endpoints = []
    for source in inputs:
        with source.open(newline="", encoding="utf-8") as f:
            valid = [r for r in csv.DictReader(f, delimiter=";") if r["Latitude"]]
        for row in (valid[0], valid[-1]):
            endpoints.append((Decimal(row["Longitude"]), Decimal(row["Latitude"])))
    lon, lat = (min if seed % 2 else max)(endpoints)
    expected = [str(x.quantize(Decimal("0.000001"))) for x in (lat, lon)]
    assert points == {tuple(expected)}, (seed, points, expected)


def check_tracks(dest, count):
    """Changing file order must preserve locations, results and provenance."""
    for seed, paths, opts in overlapping_tracks(dest, count):
        for radio in (True, False):
            results = []
            for inputs in (paths, paths[::-1]):
                if radio:
                    cfg = frequencies(inputs, **opts)
                else:
                    cfg = standard(inputs[0], "5g", input_file_paths=list(map(str, inputs)),
                                   include_empty_zones=True, **opts)
                summary, files = run(cfg, dest / "tracks")
                if radio:
                    check_origin(files[0], inputs, seed)
                results.append((summary, track_rows(files[0], inputs, radio), files[1].read_bytes()))
            assert results[0] == results[1], (seed, radio, "geometry or provenance")
    print(f"Overlaps: {count * 4} export pairs checked")


def real_cases():
    sources = sorted((DATA / "2100").glob("*.csv"))
    assert len(sources) == 2, "Expected two original CSV files in data/2100"
    for mode in MODES:
        yield "2100-" + mode, frequencies(sources, zone_mode=mode, frequency_lte_bv_mhz=2.5,
                                         frequency_5g_bv_mhz=5)
        yield "D1-" + mode, standard(DATA / "real_test/LTE_D1.csv", "lte", zone_mode=mode)
    yield "empty_problem", standard(DATA / "empty_problem/5G_NR_empty_problem.csv", "5g", include_empty_zones=True)
    yield "yes_test", standard(DATA / "yes_test/d1_po_rk_1_5G NR.csv", "5g", mobile_mode_enabled=True,
                               mobile_nsa_lte_file_paths=[str(DATA / "yes_test/d1_po_rk_1_LTE.csv")])
    for key in ("LTE", "5G NR"):
        paths = sorted((DATA / "new_bad_merge").glob(f"*_{key}_*.csv"))
        assert len(paths) == 4
        yield "merge-" + key, frequencies(paths, filter_paths=[])
    for path, tech, field, size, start, end in [
        ("real_test/LTE_D1_S.csv", "lte", "Frequency", 50, "2025-01-16T07:59:30", "2025-01-16T08:01:00"),
        ("empty_problem/5G_NR_empty_problem.csv", "5g", "NR-ARFCN", 100, "2026-03-25T06:50:00",
         "2026-03-25T06:50:10"),
    ]:
        cfg = standard(DATA / path, tech, zone_size_m=size, filter_paths=[], include_empty_zones=True,
                       time_windows=[dict(start=start, end=end)])
        cfg["column_mapping_names"]["frequency"] = field
        yield "ROMES-gap-" + tech, cfg
    for folder in ("issue_multiple_files", "zeleznice", "test_february"):
        paths = sorted(p for p in (DATA / folder).glob("*5G NR*.csv")
                       if not any(k in p.name for k in ("zones", "stats", "filters", "frequencies")))
        assert len(paths) > 1, f"Missing recordings in data/{folder}"
        yield "multi-" + folder, standard(paths[0], "5g", input_file_paths=list(map(str, paths)),
                                          filter_paths=[], include_empty_zones=True)
        yield "freq-" + folder, frequencies(paths, filter_paths=[])
    railway = standard(DATA / "zeleznice/rpv_trencin1_5G NR.csv", "5g", mobile_mode_enabled=True,
                       mobile_nsa_lte_file_paths=[str(DATA / "zeleznice/rpv_trencin1_LTE.csv")])
    railway["column_mapping_names"].update(rsrp="SS-RSRP", sinr="SS-SINR")
    yield "mobile-rail", railway


def split_cases(dest):
    """Keep the original preamble, header, encoding and trailing PLMN cells."""
    whole = sorted((DATA / "2100").glob("*.csv"))
    assert len(whole) == 2, "Expected two original CSV files in data/2100"
    parts = []
    for source in whole:
        tech = "5G NR" if "5G NR" in source.name else "LTE"
        with source.open("rb") as f:
            preamble = bytearray()
            for line in f:
                preamble.extend(line)
                if line.startswith(b"Date;Time;UTC;Latitude;Longitude;"):
                    break
            else:
                raise ValueError(f"No measurement header in {source}")
            while True:
                first = next(f, None)
                if first is None:
                    break
                part = dest / f"{tech}-{len(parts):03}.csv"
                with part.open("wb") as out:
                    out.write(preamble)
                    out.write(first)
                    out.writelines(itertools.islice(f, 99_999))
                parts.append(part)
    print(f"Split {len(whole)} original files into {len(parts)} parts")
    for mode in MODES:
        for label, inputs in (("whole", whole), ("parts", parts)):
            yield f"{label}-{mode}", frequencies(inputs, zone_mode=mode, filter_paths=[])


def groups(folder, mode):
    counts = {}
    total = 0
    for tech in ("lte", "5g"):
        path = folder / f"2100_frequencies_{tech}.csv"
        with path.open(newline="", encoding="utf-8") as f:
            assert next(f).strip() == ""
            for row in csv.DictReader(f, delimiter=";"):
                key = (tech, row["Usek" if mode == "segments" else "Zona"],
                       row["MCC"], row["MNC"], row["Frekvencia_Hz"])
                assert key not in counts
                assert row["Zdrojovy_subor"] and int(row["original_excel_row"]) > 0
                counts[key] = (row["RSRP" if tech == "lte" else "SSS-RSRP"],
                               row["Pocet_merani"], row["Operator_sedi"], row["Operator_sedi_BW"])
                total += int(row["Pocet_merani"])
    assert total == 678520, f"{folder.name}: lost or duplicated measurements ({total})"
    return counts


def verify_split(dest):
    for mode in MODES:
        whole, parts = (groups(dest / f"{label}-{mode}", mode) for label in ("whole", "parts"))
        changes = sum(whole.get(k) != parts.get(k) for k in whole.keys() | parts.keys())
        print(f"{mode}: whole={len(whole)}, parts={len(parts)}, changed groups={changes}, "
              "678520 measurements each")
        # A file is a separate route. Its start can shift segment boundaries.
        if mode == "segments":
            assert (len(whole), len(parts)) == (3072, 3070)
        else:
            assert changes == 0 and len(whole) == 3754


def audit_bandwidth(dest):
    from audit_frequency_outputs import audit, create_test_rules, SCENARIOS
    paths = create_test_rules(dest / "test-rules")
    sources = sorted((DATA / "2100").glob("*.csv"))
    assert len(sources) == 2
    for mode, (name, widths) in itertools.product(MODES, SCENARIOS.items()):
        cfg = frequencies(sources, zone_mode=mode, frequency_lte_bv_mhz=float(widths[0]),
                          frequency_5g_bv_mhz=float(widths[1]))
        cfg["filter_paths"] = [] if name == "filters_off" else paths
        result, _ = run(cfg, dest / mode / name)
        assert result["corrected_mnc"] == 105403
        print(mode, name, result["total_zone_rows"], flush=True)
    report = audit(dest)
    print({k: v for k, v in report.items() if isinstance(v, int)})


# (exported areas, exported rows) for private, unmodified recordings.
# Recorded with the reference CLI (23f5d11) after bundled TXT removal.
# The opt-in differential suite also compares each entire CSV and summary.
REAL_COUNTS = {
    "2100-segments": (769, 3072), "2100-center": (940, 3754), "2100-original": (940, 3754),
    "D1-segments": (967, 3660), "D1-center": (1115, 4185), "D1-original": (1115, 4185),
    "empty_problem": (769, 2307), "yes_test": (958, 1865),
    "merge-LTE": (1847, 1852), "merge-5G NR": (1877, 7387),
    "ROMES-gap-lte": (23, 23), "ROMES-gap-5g": (763, 2289),
    "multi-issue_multiple_files": (725, 2175), "freq-issue_multiple_files": (598, 2543),
    "multi-zeleznice": (769, 3076), "freq-zeleznice": (769, 3916),
    "multi-test_february": (4088, 36792), "freq-test_february": (1390, 4498),
    "mobile-rail": (760, 1398),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--real", action="store_true", help="check the original local datasets")
    parser.add_argument("--split", action="store_true", help="split the 2100 data every 100,000 rows")
    parser.add_argument("--bandwidth", action="store_true", help="audit 21 BW scenarios with Decimal")
    parser.add_argument("--generated", type=int, default=20, metavar="N", help="number of random route pairs")
    parser.add_argument("--tracks", type=int, default=15, metavar="N", help="number of overlapping routes")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        tmp = Path(directory)
        check_boundaries(tmp)
        for name, cfg, measured in generated_cases(tmp, args.generated):
            run(cfg, tmp / name, measured)
        print(f"Generated routes: {6 * args.generated} export pairs checked")
        check_tracks(tmp, args.tracks)
        if args.real:
            for name, cfg in real_cases():
                result, _ = run(cfg, tmp / name)
                actual = result["exported_zones"], result["exported_rows"]
                assert actual == REAL_COUNTS[name], (name, actual)
                print(name, actual)
        if args.split:
            for name, cfg in split_cases(tmp):
                run(cfg, tmp / name)
            verify_split(tmp)
        if args.bandwidth:
            audit_bandwidth(tmp / "audit")
    print("PASS: CSV exports, counts and geometry")


if __name__ == "__main__":
    main()

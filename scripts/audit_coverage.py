#!/usr/bin/env python3
"""Compare the release CLI with independent Decimal calculations on synthetic area surveys."""
import csv
import json
import math
import random
import subprocess
import sys
import tempfile
from collections import defaultdict
from decimal import Decimal, ROUND_HALF_UP
from itertools import product
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CLI = ROOT / "target/release" / ("measure.exe" if sys.platform == "win32" else "measure")
# Independent PROJ EPSG:32634 -> EPSG:4326 results. Include sites west of zone 34.
CENTRES = [
    (190000, 5310000, 16.85442338, 47.86842207),
    (236000, 5342400, 17.44829588, 48.17992374),
    (282000, 5374800, 18.04945479, 48.48847939),
    (328000, 5407200, 18.65798495, 48.79398578),
    (374000, 5439600, 19.27396768, 49.09633849),
    (420000, 5472000, 19.89748038, 49.39543199),
    (466000, 5310000, 20.54471442, 47.94241301),
    (512000, 5342400, 21.16160199, 48.23470619),
    (558000, 5374800, 21.78551159, 48.52362930),
    (604000, 5407200, 22.41649439, 48.80908025),
]
NETWORKS = (1, 2, 3, 6)
PEOPLE = (0, 1, 0, 2, 10, 440, 10, 0, 75, 12000)
# Same grid centres, projected independently in PROJ using the inverse of
# "S-JTSK to WGS 84 (4)" and Krovak East North (EPSG:5514).
SJTSK = [
    (-595680.7518, -1309375.7005), (-548129.8966, -1279355.6278),
    (-500578.1920, -1249316.3369), (-453023.6227, -1219261.1745),
    (-405464.1250, -1189193.6521), (-357897.5971, -1159117.4687),
    (-320036.0070, -1323259.2179), (-272458.1617, -1293190.2848),
    (-224882.4454, -1263121.8052), (-177307.3308, -1233057.8229),
]


def write_csv(path, rows, sep):
    with path.open("w", newline="", encoding="utf-8-sig") as file:
        csv.writer(file, delimiter=sep).writerows(rows)


def fixture(root, technology, seed):
    rng = random.Random(seed)
    columns = ["Latitude", "Longitude", "MCC", "MNC", "Speed"]
    gsm = technology == "gsm"
    if gsm:
        columns += ["Frequency", "TotalPower", "SCHPower"]
    elif technology == "lte":
        columns += ["PCI", "Frequency", "RSRP", "SINR", "5G NR"]
    else:
        columns += ["PCI", "SSRef", "SS_PBCH-RSRP", "SS_PBCH-SINR"]
    samples = []
    records = [[], []]
    # The last definition is intentionally never visited. Each file has different
    # row order, signal availability and separators, and some cells are revisited.
    for index, (_, _, lon, lat) in enumerate(CENTRES[:-1]):
        for mnc in rng.sample(NETWORKS, rng.randint(1, 4)):
            for freq in rng.sample([806000000, 955000000, 2120000000], rng.randint(1, 3)):
                for pci in ([0] if gsm else [1, 4, 10]):
                    for _ in range(rng.randint(1, 6)):
                        power = rng.choice([-155, -122, -110, -105, -96, -86, -75, None])
                        quality = rng.choice([-17, -10, -5, -5, 1, 4, None])
                        speed = rng.choice([25, 50, 150, 151])
                        yes = technology == "lte" and rng.choice([False, True])
                        values = [lat, lon, 231, f"{mnc:02}", speed]
                        if gsm:
                            values.extend([freq, power, -85])
                        else:
                            values.extend([pci, freq, power, quality])
                            if technology == "lte":
                                values.append("yes" if yes else "no")
                        records[rng.randrange(2)].append(values)
                        samples.append((index, mnc, freq, pci, power, quality, speed, yes))
    paths = []
    for i, rows in enumerate(records):
        path = root / f"{technology}-{i}.csv"
        rng.shuffle(rows)
        write_csv(path, [columns] + rows, [";", ","][i])
        paths.append(str(path))
    return samples, paths


def mean(values):
    return (Decimal(sum(values)) / len(values)).quantize(Decimal("0.01"), rounding=ROUND_HALF_UP)


def evaluate(samples, tech, use_sinr, corrections, lte=None):
    cells = defaultdict(list)
    for site, mnc, freq, pci, power, sinr, speed, nr in samples:
        if power is None or tech in ("lte", "gsm") and speed > 150:
            continue
        if use_sinr and sinr is None:
            continue
        cells[site, mnc, freq, pci].append((power, sinr, nr))
    winners = {}
    anchors = defaultdict(set)
    for (site, mnc, freq, pci), data in cells.items():
        key = site, mnc
        power = mean([r[0] for r in data])
        values = [r[1] for r in data if r[1] is not None]
        quality = mean(values) if values else None
        good = not use_sinr or quality >= -5
        passing = set()
        for side, adjust in enumerate([corrections[0], sum(corrections)]):
            if good and power >= -110 + adjust:
                if any(r[2] for r in data):
                    anchors[key].add(side)
                if lte is None or side in lte.get(key, ()):
                    passing.add(side)
        rank = (0 in passing, power, len(data), -freq, -pci)
        if key not in winners or rank > winners[key][0]:
            winners[key] = rank, quality, passing
    return winners, anchors


def read(path):
    with path.open(encoding="utf-8", newline="") as file:
        reader = csv.DictReader(file, delimiter=";")
        assert reader.fieldnames and len(set(reader.fieldnames)) == len(reader.fieldnames)
        return list(reader)


def municipality(i):
    return f"{1 + i % 3:06}"


def check_union(root, cfg, baseline, operators, winners, sites, scope):
    # Check every field in both mode and an unordered subset in best-only mode.
    by_network = {(int(r["ID"]) - 100, int(r["MNC"])): r for r in operators}
    detail = list(operators[0]) if scope == "both" else [
        "ID", "MCC", "MNC", "PCI", "Frequency", "RSRP", "SINR", "Samples", "Outside",
        "Inside", "Source", "Row", "KOD_OBEC"]
    columns = detail + ["Networks_measured", "Networks_outside", "Networks_inside", "Scope"]
    cfg = dict(cfg, coverage_export=scope, output_columns={"zones": columns[::-1]})
    p = subprocess.run([CLI, "-"], input=json.dumps(cfg), text=True, capture_output=True,
                       encoding="utf-8", timeout=60, cwd=root)
    assert p.returncode == 0, (cfg, p.stderr)
    output = json.loads(p.stdout)
    for key in ("coverage_stats", "overall_coverage", "municipal_coverage"):
        assert output[key] == baseline[key]
    rows = read(root / "zones.csv")
    assert len(rows) == output["exported_rows"] == len(sites) * (5 if scope == "both" else 1)
    assert list(rows[0]) == columns
    combined = [row for row in rows if row["Scope"] == "any_network"]
    assert len(combined) == len(sites)
    assert {int(row["ID"]) - 100 for row in combined} == sites
    for row in combined:
        site = int(row["ID"]) - 100
        candidates = {op: w for (i, op), w in winners.items() if i == site}
        passing = [ok for _, _, ok in candidates.values()]
        # Completed coverage first, then average signal, count, lower
        # frequency, lower PCI and finally lower PLMN on a perfect tie.
        chosen = max(candidates, key=lambda op: (
            len(candidates[op][2]), *candidates[op][0][1:], -op))
        original = by_network[site, chosen]
        assert row["KOD_OBEC"] == municipality(site)
        for field in detail:
            assert row[field] == original[field], (site, chosen, field, row, original)
        assert int(row["Networks_measured"]) == len(passing)
        for side, field in enumerate(("outside", "inside")):
            networks = sum(side in sides for sides in passing)
            assert row[field.title()] == ("yes" if networks else "no")
            assert int(row["Networks_" + field]) == networks

    stats = [row for row in read(root / "stats.csv") if row["Scope"] != "operator"]
    towns = sorted({municipality(i) for i in sites})
    assert [r["code"] for r in output["municipal_coverage"]] == towns
    summaries = output["overall_coverage"] + output["municipal_coverage"]
    assert len(stats) == len(summaries) == len(towns) + 1
    for record, summary in zip(stats, summaries):
        code = summary.get("code", "")
        area = {i for i in sites if not code or municipality(i) == code}
        assert record["Scope"] == ("municipality" if code else "any_network")
        assert record["KOD_OBEC"] == code and record["MCC"] == record["MNC"] == ""
        assert int(record["Zones"]) == summary["zones"] == len(area)
        total = sum(PEOPLE[i] for i in area)
        assert int(record["Residents"]) == summary["residents"] == total
        for side, field in enumerate(("outside", "inside")):
            ok = {i for (i, _), (_, _, passing) in winners.items() if side in passing} & area
            people = sum(PEOPLE[i] for i in ok)
            for key, n, d in ((field, len(ok), len(area)), ("residents_" + field, people, total)):
                assert int(record[key.capitalize()]) == summary[key] == n
                pct = summary[key + "_percent"]
                value = record[key.capitalize() + "_percent"]
                if d:
                    assert abs(pct - n * 100 / d) < 1e-8
                    assert abs(float(value) - pct) <= .005001
                else:
                    assert value == "" and pct is None


def check(root, inputs, technology, sinr, corrections):
    source = "5g" if technology.startswith("5g") else technology
    samples, paths = inputs[source]
    settings = dict(technology=technology, use_sinr=sinr, grid_file_path=str(root / "grid.csv"),
                    antenna_db=corrections[0], building_db=corrections[1])
    anchors = None
    if technology == "5g_nsa":
        lte, aux = inputs["lte"]
        settings["lte"] = dict(input_file_paths=aux, use_sinr=True)
        _, anchors = evaluate(lte, "lte", True, corrections)
    winners, _ = evaluate(samples, source, sinr, corrections, anchors)
    cfg = dict(mode="area", input_file_paths=paths, coverage=settings, progress_enabled=False,
               filter_paths=[], output_stats_file_path=str(root / "stats.csv"),
               output_zones_file_path=str(root / "zones.csv"))
    p = subprocess.run([CLI, "-"], input=json.dumps(cfg), text=True, capture_output=True,
                       encoding="utf-8", timeout=60, cwd=root)
    assert p.returncode == 0, (cfg, p.stderr)
    output = json.loads(p.stdout)
    rows = read(root / "zones.csv")
    sites = {key[0] for key in winners}
    expected = set(product(sites, NETWORKS))
    assert output["diagnostics"]["outside_grid"] == 0
    diag = output["diagnostics"]
    assert sum(diag["invalid_by_reason"].values()) == diag["invalid"]
    assert len(rows) == output["exported_rows"] == len(expected)
    assert output["generated_rows"] == len(expected) - len(winners)
    for row in rows:
        key = i, mnc = int(row["ID"]) - 100, int(row["MNC"])
        expected.remove(key)
        assert int(row["MCC"]) == 231 and int(row["POCET_OBYV"]) == PEOPLE[i]
        assert (int(row["X_UTM"]), int(row["Y_UTM"])) == CENTRES[i][:2]
        assert math.dist((float(row["X_SJTSK"]), float(row["Y_SJTSK"])), SJTSK[i]) < 0.01
        assert abs(float(row["Latitude"]) - CENTRES[i][3]) < 2e-8
        assert abs(float(row["Longitude"]) - CENTRES[i][2]) < 2e-8
        assert (row["Generated"] == "yes") == (key not in winners)
        gsm = source == "gsm"
        level = Decimal(row["GSM_dBm" if gsm else row["Power_column"]])
        if key in winners:
            (_, power, count, freq, pci), quality, passing = winners[key]
            assert level == power and int(row["Samples"]) == count, (row, winners[key])
            assert int(row["Frequency"]) == -freq
            if not gsm:
                assert int(row["PCI"]) == -pci
                assert (Decimal(row["SINR"]) if row["SINR"] else None) == quality
        else:
            assert level == (-174 if gsm else -175) and row["Samples"] == "0"
            assert gsm or Decimal(row[row["SINR_column"]]) == -20
            if source == "5g":
                assert row["RSRP"] == row["SINR"] == ""
            passing = set()
        for side, column in enumerate(["Outside", "Inside"]):
            assert row[column] == ("yes" if side in passing else "no"), (row, key, passing)
    assert not expected
    stats = read(root / "stats.csv")
    assert len(stats) == len(output["coverage_stats"]) == 4
    for record, summary, mnc in zip(stats, output["coverage_stats"], NETWORKS):
        assert int(record["MNC"]) == summary["mnc"] == mnc
        assert int(record["Zones"]) == summary["zones"] == len(sites)
        total = sum(PEOPLE[i] for i in sites)
        assert int(record["Residents"]) == summary["residents"] == total
        for side, column in enumerate(["outside", "inside"]):
            covered = [i for (i, op), (_, _, ok) in winners.items() if op == mnc and side in ok]
            count = sum(PEOPLE[i] for i in covered)
            assert int(record[column.title()]) == summary[column] == len(covered)
            assert int(record["Residents_" + column]) == summary["residents_" + column] == count
            for key, n, d in [(column, len(covered), len(sites)), ("residents_" + column, count, total)]:
                assert abs(float(record[key.capitalize() + "_percent"]) - n * 100 / d) <= .005001
                assert abs(summary[key + "_percent"] - n * 100 / d) < 1e-8
    check_union(root, cfg, output, rows, winners, sites, "both" if sinr else "any_network")
    return len(rows)


def main():
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        write_csv(root / "grid.csv", [["ID", "POCET_OBYV", "X_UTM", "Y_UTM", "KOD_OBEC"]] +
                  [[100 + i, PEOPLE[i], x, y, municipality(i)]
                   for i, (x, y, _, _) in enumerate(CENTRES)], "\t")
        runs = rows = 0
        for seed in [149, 439, 612]:
            inputs = {t: fixture(root, t, seed + i) for i, t in enumerate(["gsm", "lte", "5g"])}
            for technology in ("gsm", "lte", "5g_sa", "5g_nsa"):
                for sinr in ([False] if technology == "gsm" else [True, False]):
                    for corrections in [(0, 0), (3, 10), (-5, 7)]:
                        rows += check(root, inputs, technology, sinr, corrections)
                        runs += 1
        print(f"Verified {runs} coverage exports and {rows} rows against independent averages and population counts.")
        print(f"Verified {runs} more exports with selected columns and overlapping coverage across three villages.")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Check zone exports against independently grouped, exact synthetic measurements.

Distinct test sites are over 200 m apart, so each occupies its own 100 m
segment or square. Check unmeasured segments using the exported positions.
"""
import csv
from collections import Counter, defaultdict
from fractions import Fraction
from pathlib import Path
import random
import tempfile

from audit_exports import MODES, run, standard

SITES = 96
NETWORKS = [(231, 1), (231, 2), (231, 3), (231, 6), (230, 1)]
CUSTOM = (231, 8)
CHANNELS = [(50, 20), (50, 10), (100, 10), (500, 35)]
LEVELS = [-133, -120, -110, -110, -109, -96, -90, -73]
QUALITY = [None, None, -20, -7, -5, -5, -2, 0, 7]


def fixture(path, tech, with_sinr):
    rng = random.Random(7731)
    names = standard(path, tech)["column_mapping_names"]
    headers = ["latitude", "longitude", "mcc", "mnc", "frequency", "pci", "rsrp"]
    if with_sinr:
        headers.append("sinr")
    groups = defaultdict(lambda: defaultdict(list))
    index = 0

    def spelling(n):
        return rng.choice((str(n), f"0{n}", f"{n}.0", f"{n},00", f" {n} "))

    with path.open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, delimiter=";")
        writer.writerow([names[k] for k in headers] + ["Site", "Sample"])
        for site in range(SITES):
            lat = f"{48 + site * 0.002:.6f}"
            for network in rng.sample(NETWORKS, rng.randint(1, len(NETWORKS))):
                for pair in rng.sample(CHANNELS, rng.randint(1, len(CHANNELS))):
                    for _ in range(rng.randint(1, 8)):
                        index += 1
                        level, quality = rng.choice(LEVELS), rng.choice(QUALITY)
                        ids = list(map(spelling, (*network, *pair)))
                        row = [lat, 17.1, *ids, level]
                        if with_sinr:
                            row.append(quality)
                        writer.writerow([*row, site, index])
                        groups[site, network][pair].append(
                            (index, level, quality if with_sinr else None, ids[2].strip())
                        )
            # Strong rows with no location must not enter any averages.
            index += 1
            writer.writerow(["", "", 231, 1, 50, 20, -35] + ([20] if with_sinr else []) + [site, index])
    return groups, index


def candidates(observations, power_limit, quality_limit):
    def mean(values):
        return Fraction(sum(values), len(values)) if values else None

    for (channel, pci), rows in observations.items():
        power = mean([r[1] for r in rows])
        quality = mean([r[2] for r in rows if r[2] is not None])
        good = power >= power_limit and (quality is None or quality >= quality_limit)
        rank = (good and quality is not None, power, len(rows), -channel, -pci)
        yield rank, good, {
            "PCI": str(pci),
            "RSRP": f"{float(power):.2f}",
            "SINR": "" if quality is None else f"{float(quality):.2f}",
            "Sample": str(rows[0][0]),
            "Riadky_v_zone": ",".join(str(r[0]) for r in rows),
            "Frekvencie_v_zone": f"{rows[0][3]} # Meraní: {len(rows)}",
        }


def check(path, tech, groups, with_sinr, mode, fill, power, quality):
    cfg = standard(path, tech, zone_mode=mode, zone_size_m=100, filter_paths=[],
                   rsrp_threshold=power, sinr_threshold=quality, include_empty_zones=fill,
                   add_custom_operators=fill, custom_operators=[dict(mcc="231", mnc="08", pci="38")])
    summary, (zones, stats) = run(cfg, path.parent / "out")
    assert summary["unique_zones"] == SITES
    expected = {key: max(candidates(data, power, quality)) for key, data in groups.items()}
    good = Counter(op for (_, op), (_, passed, _) in expected.items() if passed)
    counts, generated = Counter(), 0
    positions = defaultdict(set)
    networks = set(NETWORKS + ([CUSTOM] if fill else []))
    names = cfg["column_mapping_names"]
    with zones.open(newline="", encoding="utf-8") as f:
        assert not next(f).strip()
        for row in csv.DictReader(f, delimiter=";"):
            op = (int(row["MCC"]), int(row["MNC"]))
            assert op in networks
            counts[op] += 1
            if mode == "original":
                position = round((float(row["Latitude"]) - 48) / 0.002)
                assert 0 <= position < SITES
            else:
                position = row["Latitude"], row["Longitude"]
            assert position not in positions[op], (position, op)
            positions[op].add(position)
            rsrp, sinr = row[names["rsrp"]], row.get(names["sinr"], "")
            if not row["Riadky_v_zone"]:
                assert fill and rsrp == "-174" and sinr == ("-50" if with_sinr else "")
                if op == CUSTOM:
                    assert row["PCI"] == "38"
                generated += 1
                continue
            key = int(row["Site"]), op
            _, _, wanted = expected.pop(key)
            for column, value in wanted.items():
                actual = {"RSRP": rsrp, "SINR": sinr}.get(column, row.get(column))
                assert actual == value, (tech, mode, key, column, actual, value)
    assert not expected, f"Missing measurements in {len(expected)} areas"
    if fill:
        assert all(positions[op] == positions[CUSTOM] for op in networks)
        assert len(positions[CUSTOM]) == summary["exported_zones"]
    if not fill or mode != "segments":
        assert summary["exported_zones"] == SITES
    assert summary["generated_rows"] == generated
    assert summary["exported_rows"] == sum(counts.values()) == generated + len(groups)
    predicted = {op: (good[op], counts[op] - good[op]) for op in networks}
    with stats.open(newline="", encoding="utf-8") as f:
        reader = csv.reader(f, delimiter=";")
        next(reader)
        for mnc, mcc, passed, failed in reader:
            assert (int(passed), int(failed)) == predicted.pop((int(mcc), int(mnc)))
        assert not predicted
    return generated, len(networks)


def main():
    runs = readings = selected = generated = stats = 0
    with tempfile.TemporaryDirectory() as work:
        path = Path(work) / "vstup.csv"
        for tech in ("lte", "5g"):
            for quality in (False, True):
                groups, size = fixture(path, tech, quality)
                readings += size
                for mode in MODES:
                    for fill in (False, True):
                        for limits in [(-110, -5), (-95, -2)]:
                            added, operators = check(path, tech, groups, quality, mode, fill, *limits)
                            generated += added
                            stats += operators
                            runs += 1
                            selected += len(groups)
    print(f"PASS: {runs} standard runs, {readings} source rows, {selected} winners, "
          f"{generated} generated rows, {stats} operator counts")


if __name__ == "__main__":
    main()

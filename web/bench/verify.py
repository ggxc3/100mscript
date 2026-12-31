"""Recompute the reported statistics from the individual benchmark runs.

Run without arguments to audit the complete local suite, or name individual
reports from new runs. Export comparisons happen in the drivers before any
time is included. This script checks the numbers and the stored evidence.
"""
from pathlib import Path
from statistics import median
import argparse
import json
import math
import re

DEFAULT = Path(__file__).resolve().parents[2] / "target/benchmarks"
METHODS = ("baseline", "blood")
DIGEST = re.compile(r"[a-f0-9]{64}")


def close(x, expected):
    assert math.isclose(x, expected, abs_tol=0.00051, rel_tol=0), (x, expected)


def quantile(values, q):
    values = sorted(values)
    i = (len(values) - 1) * q
    a = values[math.floor(i)]
    return a + (values[math.ceil(i)] - a) * (i % 1)


def measurements(host, runs):
    for key in METHODS:
        samples = host["timing"][key]
        assert len(samples) == runs and len(host[key]) == 5
        for row in samples:
            assert len(row) == 5 and min(row) >= 0 and row[4] > 0
            assert abs(sum(row[:4]) - row[4]) <= 0.00251
        for i, value in enumerate(host[key]):
            close(value, median(t[i] for t in samples))
        for i, q in enumerate((0.25, 0.75)):
            close(host["iqr"][key][i], quantile([t[4] for t in samples], q))
        memory = host["memory"][key]
        if host["bytes"] is None:
            assert not memory
        else:
            assert len(memory) == runs and min(memory) > 0
            close(host["bytes"][key], median(memory))
    close(host["pct"], 100 * (host["blood"][4] / host["baseline"][4] - 1))


def output(case, local):
    result = case["result"]
    if local:
        assert set(case) <= {"name", "ruleFiles", "native", "web", "result"}
        assert case["ruleFiles"] == 0 and result == {"verified": True}
        return
    assert len(result["files"]) == (1 if case["name"].startswith("XLSX") else 2)
    assert all(DIGEST.fullmatch(v) for v in result["files"])
    assert result["read"] > 0 and case["bytes"] > 0
    if case["name"].startswith("XLSX"):
        workbook = case["workbook"]
        assert workbook["verifiedCells"] > 0
        assert len(workbook["baselineFiles"]) == 1 and DIGEST.fullmatch(workbook["baselineFiles"][0])
    if "referenceRounding" not in case:
        return
    info = case["referenceRounding"]
    assert case["name"] in ("CSV NSA", "SQC NSA", "CSV LTE + NR") and info["changes"]
    frequencies = case["name"] == "CSV LTE + NR"
    assert info["webFiles"][0] != result["files"][0]
    assert info["webFiles"][1:] == result["files"][1:]
    digits = ({"Usek_longitude": 6, "Usek_latitude": 6} if frequencies
              else {"Longitude": 8, "Latitude": 8, "X_SJTSK": 3, "Y_SJTSK": 3})
    header = 2 if frequencies else 1
    seen = set()
    for change in info["changes"]:
        key = change["row"], change["field"]
        assert key not in seen and header < key[0] <= result["rows"] + header
        seen.add(key)
        pattern = r"-?\d+\.\d{%d}" % digits[key[1]]
        a, b = change["desktop"], change["web"]
        assert re.fullmatch(pattern, a) and re.fullmatch(pattern, b)
        assert abs(int(a.replace(".", "")) - int(b.replace(".", ""))) == 1


def verify_cache(report):
    for key in ("js", "wasm", "sw", "raster"):
        assert DIGEST.fullmatch(report[key])
    samples = report["samples"]
    assert samples and report["rows"] > 0
    assert samples[0]["cold"]["pixels"] == report["raster"]
    for phase in ("cold", "reopen", "offline"):
        for sample in samples:
            event = sample[phase]
            assert 0 < event["ready"] <= event["frame"]
            assert DIGEST.fullmatch(event["pixels"])
            if not report["diagnostics"]:
                assert event["pixels"] == report["raster"]
            if phase == "cold":
                assert event["requests"] > 0
            else:
                assert event["requests"] == 0
        close(report["median"][phase], median(s[phase]["frame"] for s in samples))


def verify(report):
    if "samples" in report:
        verify_cache(report)
        return
    n = report["rounds"]
    assert n > 0 and re.fullmatch("[a-f0-9]{40}", report["reference"])
    if "versions" in report:
        assert DIGEST.fullmatch(report["pixels"]) and report["versions"]["blood"]["pixels"] == report["pixels"]
        assert len(report["rasterChecks"]) == (n + 1) * len(METHODS)
        for check in report["rasterChecks"]:
            assert 0 <= check["peak"] <= 32
            assert 0 <= check["mean"] < 0.00003 and 0 <= check["edges"] < 0.0002
        for key in METHODS:
            version = report["versions"][key]
            assert DIGEST.fullmatch(version["js"]) and DIGEST.fullmatch(version["wasm"])
            assert len(version["timing"]) == n
            for field, value in version["median"].items():
                close(value, median(t[field] for t in version["timing"]))
        return
    assert report["warmups"] == 1 and report["cases"]
    names = [c["name"] for c in report["cases"]]
    assert len(set(names)) == len(names)
    assert report["rules"] in ("none", "synthetic")
    hosts = ["native"]
    if "browser" in report:
        hosts.append("web")
    for case in report["cases"]:
        assert case["ruleFiles"] == (2 if report["rules"] == "synthetic" else 0)
        output(case, report.get("local"))
        for host in hosts:
            measurements(case[host], n)
    large = [c for c in report["cases"] if not c["name"].startswith("XLSX")]
    if large:
        for host in hosts:
            delta = median(c[host]["pct"] for c in large)
            print(f"  {host}: {len(large)} CSV/SQC tasks, median time change {delta:+.2f}%")


def main():
    if not __debug__:
        raise SystemExit("Run Python without -O to enable verification.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reports", nargs="*", type=Path)
    parser.add_argument("--directory", type=Path, default=DEFAULT,
                        help="Directory holding the complete suite")
    parser.add_argument("--extended", action="store_true",
                        help="Include the pre-migration, reparse and cache comparisons")
    args = parser.parse_args()
    if args.reports and args.extended:
        parser.error("--extended requires the whole suite, without individual filenames")
    saved = ("none", "rules", "million", "firefox", "webkit", "map")
    if args.extended:
        saved += ("pure-none", "pure-rules", "reparse", "cache-previous", "cache")
    paths = args.reports or [args.directory / (name + ".json") for name in saved]
    data = {}
    for path in paths:
        print(path.name)
        report = json.loads(path.read_text())
        verify(report)
        data[path.stem] = report
    if not args.reports:
        base = data["none"]
        assert all(data[k]["reference"] == base["reference"] for k in saved[:6])
        for name in saved[:5]:
            r = data[name]
            assert r["binaries"] == base["binaries"]
            assert r["rules"] == ("synthetic" if name == "rules" else "none")
            assert len(r["cases"]) == (9 if name in ("none", "rules") else 4)
        for key in METHODS:
            assert data["map"]["versions"][key]["wasm"] == base["binaries"][key]["digest"]
        for name in ("firefox", "webkit"):
            assert [(c["name"], c["result"]) for c in data[name]["cases"]] == [
                (c["name"], c["result"]) for c in base["cases"][:4]
            ]
        if args.extended:
            assert data["pure-none"]["reference"] != base["reference"]
            assert data["pure-none"]["reference"] == data["pure-rules"]["reference"]
            assert data["pure-none"]["binaries"] == data["pure-rules"]["binaries"]
            assert data["reparse"]["reference"] == base["reference"]
            assert data["reparse"]["binaries"] == base["binaries"]
            for name in ("pure-none", "pure-rules", "reparse"):
                r = data[name]
                expected = data["rules"] if name == "pure-rules" else base
                assert r["reuse"] == (name != "reparse")
                assert r["binaries"]["blood"] == base["binaries"]["blood"]
                for key in ("cpu", "arch", "rounds", "browser", "rows", "fixes", "rules"):
                    assert r[key] == expected[key]
                cases = expected["cases"][:4] if name == "reparse" else expected["cases"]
                assert [(c["name"], c["result"]) for c in r["cases"]] == [
                    (c["name"], c["result"]) for c in cases
                ]
            for name, method in zip(("cache-previous", "cache"), METHODS):
                cache = data[name]
                assert len(cache["samples"]) == data["map"]["rounds"]
                assert cache["rows"] == data["map"]["rows"]
                assert cache["viewport"] == data["map"]["viewport"]
                assert cache["platform"] + " " + cache["version"] == data["map"]["browser"]
                assert cache["diagnostics"] == (method == "baseline")
                for key in ("wasm", "js"):
                    assert cache[key] == data["map"]["versions"][method][key]
    print(f"Verified {len(paths)} reports")


if __name__ == "__main__":
    main()

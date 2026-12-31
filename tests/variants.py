"""Synthetic edge cases for tests/replay.py. No binary samples are required."""
from synthetic import archive, put, single, stream, template


def recording(case):
    if case == "invalid-archive":
        return b"no zip"
    if case == "no-recording":
        return archive({"a.sqz": b""})
    if case == "two-recordings":
        return archive({"a.rscmd": stream(), "b.rscmd": stream()})
    if case in ("lte", "nr"):
        return archive({"standalone.rscmd": single(case == "nr")})
    if case in ("nsa", "no-anchor", "unknown-anchor"):
        flag = {"nsa": 1, "no-anchor": 0, "unknown-anchor": 255}[case]
        members = {"test.RSCMD": stream(flag)}
        if case == "nsa":
            members["RomesFileInfo.txt"] = b"synthetic"
        return archive(members)
    raw = bytearray(stream())
    if case in ("summer", "winter"):
        # The two UTC times both correspond to 02:00 on the same October day.
        put(raw, 584, "5H", 2026, 10, 0, 25, int(case == "winter"))
        return archive({"test.rscmd": raw})
    if case == "truncated":
        raw.pop()
    elif case == "wrong-version":
        raw[12] ^= 1
    elif case == "packet-length":
        put(raw, 768 + 4, "I", 0xffffffff)
    elif case == "sample-count":
        put(raw, 1728 + 80, "I", 0xffffffff)
    else:
        raise ValueError(case)
    return archive({"a.rscmd": raw})


def workbook(case):
    if case.startswith("merged-"):
        cells = {}
        merges = []
        for row, name in [(8, "GSM"), (16, "LTE"), (24, "5G NR")]:
            cells[row, 3] = "Vyhodnotenie pokrytia " + name
            cells[row + 5, 3] = None
            cells[row, 7] = "Celkový počet zón 100x100m/obyvateľov:"
            cells[row, 11] = "predošlý súčet"
            merges.extend([f"C{row}:F{row}", f"G{row}:J{row}"])
        cells[16, 7] = "Celkový počet zón 100 × 100 m/obyvateľov"
        if case == "merged-missing":
            cells[16, 7] = None
        elif case == "merged-formula":
            cells[16, 11] = "=1+1"
        elif case != "merged-total":
            raise ValueError(case)
        return template(False, changes=cells, extra_merges=merges)
    changes = {
        "area": {},
        "area-prefixed": {(10, 2): "Filter", (16, 3): "2. LTE (meranie)",
                          (24, 3): "3. Pokrytie 5G NR", (41, 14): "x: Popis & príklad"},
        "area-doubled": {(18, 3): "231/1"},
        "area-formula": {(25, 4): "=1+1"},
        "area-outside": {(8, 4): "Vonkajšie prostredie"},
        "area-zones": {(8, 4): "Zóny vonku (%)"},
        "area-uncovered": {(8, 4): "Nepokryté zóny (%)"},
        "stations": {},
        "stations-nr": {(4, 10): "NR v LTE"},
        "stations-formula": {(6, 7): "=1+1"},
    }
    return template(case.startswith("stations"), case == "area-prefixed", changes[case])


def long_csv(case):
    fields = b"Latitude;Longitude;MCC;MNC;PCI;EARFCN;RSRP"
    sample = b"48.14;17.10;231;1;10;50;-90"
    if case == "repeated":
        return fields + b"\n" + (sample + b"\n") * 120000
    if case == "late-cp1250":
        return fields + b";Text\n" + b" \n" * 530000 + b"\n" + sample + b";\x8eilina"
    head = fields + b";Frequency"
    if case in ("oversized", "beyond-preview"):
        content = head + b"\n" + sample + b";790000000\n"
        if case == "oversized":
            return content + b" " * (2**24 + 1) + b"\n" + sample + b";800000000\n"
        return content + b" " * 2**20 + b"\n" + sample + b";810000000;231/06\n"
    if case not in ("boundary-crlf", "boundary-utf8"):
        raise ValueError(case)
    prefix = head + b";Text\r\n" + sample + b";790000000;sample\r\n" + sample + b";810000000;"
    crossing = "žltý".encode() if case == "boundary-utf8" else b""
    return prefix + b"a" * (2**20 - len(prefix) - 1) + crossing + b"\r\n" + sample + b";850000000;end"


def content(item):
    if isinstance(item, str):
        return item.encode("utf-8")
    if "encoding" in item:
        return item["text"].encode(item["encoding"])
    kind, case = next(iter(item.items()))
    return {"sqc": recording, "xlsx": workbook, "csv": long_csv}[kind](case)

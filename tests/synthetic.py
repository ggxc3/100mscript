"""Small, deterministic test drives, dual-scanner SQC packets and Excel forms.

Nothing here reads user data. The same fixtures feed CLI, browser, desktop
and benchmark entry points. Python's standard library suffices.
"""
import argparse
from io import BytesIO
from pathlib import Path
from struct import pack_into
from xml.sax.saxutils import escape
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED


def put(buf, offset, fmt, *values):
    pack_into("<" + fmt, buf, offset, *values)


def packet(slot, device, flags, size):
    buf = bytearray(size)
    put(buf, 0, "HHIHH", 0xaffe, slot, size, device, flags)
    put(buf, size - 4, "I", size)
    return buf


def header():
    buf = packet(0, 1300, 0x900f, 768)
    put(buf, 12, "II", 0x9655c121, 144)
    put(buf, 24, "I", 3)
    for i, device in enumerate((8013, 8025, 1000)):
        put(buf, 28 + i * 48, "I4xH", 48, device)
    put(buf, 768 - 184, "8H", 2026, 2, 1, 16, 7, 0, 0, 900)
    return buf


def scanner(nr):
    buf = packet(2, 8025, 7, 384) if nr else packet(1, 8013, 0x407, 384)
    put(buf, 40, "I", 1)
    put(buf, 72, "d", 2_120_000_000 if nr else 806_000_000)
    return buf


def gps(ms, lon, interpolated=False):
    buf = packet(3, 1000, 0x817, 128) if interpolated else packet(3, 1000, 0x2937, 192)
    put(buf, 16, "Iddd", ms, 48.14, lon, 101.125)
    put(buf, 108 if interpolated else 140, "d", 32.12)
    return buf


def network(nr, ms, flag=1):
    buf = packet(2, 8025, 0x80b, 232) if nr else packet(1, 8013, 0x884b, 280)
    put(buf, 16 if nr else 20, "I", ms)
    put(buf, 108 if nr else 120, "I", 21 if nr else 12)
    code = 65 if nr else 7
    put(buf, 40, "I", code)
    put(buf, 64 if nr else 56, "H", 12 if nr else 11)
    buf[69] = flag
    put(buf, 124 if nr else 136, "I", 10)
    pos = 144 if nr else 152
    put(buf, pos, "I4xHHI", code, 231, 1, 3214)
    put(buf, pos + (20 if nr else 16), "I", 81)
    return buf


def lte(ms):
    buf = packet(1, 8013, 0x43db, 272)
    put(buf, 12, "III", 0x30021, 0x4000111, ms)
    put(buf, 32, "I", 36)
    put(buf, 80, "I4xI", 1, 11)
    put(buf, 104, "II", 2, 7)
    put(buf, 132, "hh", -8590, -1286)
    put(buf, 184, "I", 2)
    put(buf, 196, "hh4xhh", -6500, 0, -6500, 1000)
    return buf


def ports(ms):
    buf = packet(1, 8013, 0x4b, 260)
    put(buf, 20, "I", ms)
    put(buf, 40, "I", 1)
    put(buf, 96, "I", 2)
    for pos in (104, 168):
        put(buf, pos, "I2xH40xH", 7, 50, 11)
    return buf


def nr(ms):
    buf = packet(2, 8025, 0x48eb, 1292)
    put(buf, 16, "I", ms)
    put(buf, 32, "dd", 2_119_985_000, 3_600_000)
    put(buf, 80, "d", 10)
    for pos, n in [(156, 6), (928, 128), (1056, 6)]:
        put(buf, pos, "I", n)
    for i, code in enumerate((4, 5, 6, 7, 9, 8)):
        put(buf, 160 + i * 128, "IHH8xd12xI4xB", 64, 12, code, 10.0025, i, 3)
        put(buf, 1072 + 32 * i, "hhh10xh", -7200, 500 + code, -9000 - code, -1100)
    return buf


def stream(flag=1):
    # Late network information, reversed NR timestamps and an antenna-only
    # snapshot. The GPS samples cross a second boundary.
    return b"".join([header(), scanner(False), scanner(True), gps(100, 17.10075),
                     lte(110), nr(150), nr(109), gps(150, 17.10095, True),
                     ports(160), network(False, 130, flag), network(True, 180)])


def single(only_nr):
    buf = header()
    put(buf, 16, "I", 96)
    put(buf, 24, "I", 2)
    put(buf, 36, "H", 8025 if only_nr else 8013)
    put(buf, 84, "H", 1000)
    fix = gps(100, 17.10075)
    put(fix, 2, "H", 2)
    buf.extend(fix)
    for frame in [scanner(only_nr), nr(109) if only_nr else lte(110), network(only_nr, 130)]:
        put(frame, 2, "H", 1)
        buf.extend(frame)
    return buf


def archive(entries):
    buf = BytesIO()
    with ZipFile(buf, "w") as z:
        for name, data in entries.items():
            z.writestr(ZipInfo(name), data, compress_type=ZIP_DEFLATED)
    return buf.getvalue()


def drive(path, samples):
    with ZipFile(path, "w", compression=ZIP_DEFLATED) as z, z.open("synthetic.rscmd", "w") as dst:
        dst.write(b"".join((header(), scanner(False), scanner(True), network(False, 10), network(True, 11))))
        for i in range(samples):
            t = 100 + 500 * i
            dst.write(gps(t, 17.1 + abs(i % 4000 - 2000) * 0.0001))
            dst.write(lte(t + 5))
            dst.write(nr(t + 8))


MAIN = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
PACKAGE = "http://schemas.openxmlformats.org/package/2006/relationships"


def template(points, prefixed=False, changes=None, extra_merges=()):
    labels = []
    cells = {(40, 14): "=1+1"}
    if points:
        cells[4, 3] = "Dátum"
        for i, network_id in enumerate((3, 1, 2, 6)):
            cells[3, 7 + 4 * i] = 231
            cells[3, 8 + 4 * i] = network_id
    else:
        cells[3, 3] = "Meraná obec:"
        cells[4, 3] = "Dátum merania:"
        cells[5, 3] = "Korekcia výšky antény (dB):"
        cells[6, 3] = "Korekcia vnútorného prostredia (dB):"
        for start, label in [(8, "GSM"), (16, "LTE"), (24, "5G NR")]:
            cells[start, 3] = label
            for i, network_id in enumerate((1, 2, 3, 6)):
                cells[start + 1 + i, 3] = f"231 0{network_id}"
            cells[start + 5, 3] = "Celkový počet zón 100 × 100 m/obyvateľov:"
    cells.update(changes or {})
    rows = {}
    for (row, col), value in sorted(cells.items()):
        if value is None:
            continue
        name = f"{chr(64 + col)}{row}"
        if isinstance(value, int):
            xml = f'<c r="{name}"><v>{value}</v></c>'
        elif value.startswith("="):
            xml = f'<c r="{name}"><f>{escape(value[1:])}</f></c>'
        else:
            if value not in labels:
                labels.append(value)
            xml = f'<c t="s" r="{name}"><v>{labels.index(value)}</v></c>'
        rows.setdefault(row, []).append(xml)
    sheet = "".join(f'<row r="{n}">{"".join(row)}</row>' for n, row in rows.items())
    ranges = ([] if points else ["C3:E3"]) + list(extra_merges)
    merges = "".join(f'<mergeCell ref="{span}"/>' for span in ranges)
    if ranges:
        merges = f'<mergeCells count="{len(ranges)}">{merges}</mergeCells>'
    office = 'application/vnd.openxmlformats-officedocument.spreadsheetml.'
    types = {'workbook.xml': 'sheet.main', 'sharedStrings.xml': 'sharedStrings',
             'worksheets/sheet1.xml': 'worksheet', 'worksheets/sheet2.xml': 'worksheet'}
    content = ''.join(f'<Override PartName="/xl/{name}" ContentType="{office}{kind}+xml"/>' for name, kind in types.items())
    members = {
        '[Content_Types].xml': '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
            '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
            '<Default Extension="xml" ContentType="application/xml"/>' + content + '</Types>',
        '_rels/.rels': f'<Relationships xmlns="{PACKAGE}"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>',
        'xl/workbook.xml': f'<workbook xmlns="{MAIN}" xmlns:r="{REL}"><sheets>'
            '<sheet name="Protokol" sheetId="1" r:id="rId1"/><sheet name="Ďalší hárok" sheetId="2" r:id="rId2"/>'
            '</sheets></workbook>',
        'xl/_rels/workbook.xml.rels': f'<Relationships xmlns="{PACKAGE}">'
            f'<Relationship Id="rId1" Type="{REL}/worksheet" Target="worksheets/sheet1.xml"/>'
            f'<Relationship Id="rId2" Type="{REL}/worksheet" Target="worksheets/sheet2.xml"/>'
            f'<Relationship Id="rId3" Type="{REL}/sharedStrings" Target="sharedStrings.xml"/></Relationships>',
        'xl/sharedStrings.xml': f'<sst xmlns="{MAIN}">' + ''.join(f'<si><t>{escape(x)}</t></si>' for x in labels) + '</sst>',
        'xl/worksheets/sheet1.xml': f'<worksheet xmlns="{MAIN}"><dimension ref="C3:N40"/><sheetData>{sheet}</sheetData>{merges}</worksheet>',
        'xl/worksheets/sheet2.xml': f'<worksheet xmlns="{MAIN}"><sheetData><row r="1">'
            '<c r="A1" t="inlineStr"><is><t>Ponechať</t></is></c></row></sheetData></worksheet>',
    }
    if prefixed:
        import re
        for key in members:
            if MAIN in members[key]:
                members[key] = re.sub(r'<(/?)(\w)', r'<\1x:\2', members[key]).replace('xmlns=', 'xmlns:x=')
    return archive(members)


def generate(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for name in ("grid", "gsm", "lte", "nr"):
        (folder / f"{name}.csv").write_bytes((Path(__file__).parent / "samples" / f"{name}.csv").read_bytes())
    for name, data in (("lte", single(False)), ("nr", single(True))):
        (folder / f"{name}.sqc").write_bytes(archive({"standalone.rscmd": data}))
    (folder / "station.sqc").write_bytes(archive({"test.RSCMD": stream(), "RomesFileInfo.txt": b"synthetic"}))
    for mode in ("points", "area"):
        (folder / f"{mode}.xlsx").write_bytes(template(mode == "points"))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--drive", type=int)
    args = parser.parse_args()
    generate(args.folder)
    if args.drive:
        drive(args.folder / "drive.sqc", args.drive)

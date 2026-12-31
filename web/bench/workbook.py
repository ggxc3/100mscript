"""Verify the synthetic two-sheet protocols outside the timed interval.

The previous writer re-created whole workbooks, including default themes,
identifiers, styles and properties. Compare typed cells, positions, formulas
and merges, then prove all other original ZIP members survived untouched.
"""
from decimal import Decimal
from pathlib import Path
import sys
import xml.etree.ElementTree as ET
import zipfile

NS = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
TARGET = "xl/worksheets/sheet1.xml"


def text(node):
    return "".join(t.text or "" for t in node.iter(NS + "t"))


def parts(book):
    with zipfile.ZipFile(book) as z:
        assert len(z.namelist()) == len(set(z.namelist()))
        return {key: z.read(key) for key in z.namelist()}


def model(files):
    strings = [text(si) for si in ET.fromstring(files["xl/sharedStrings.xml"]).findall(NS + "si")]
    names = [s.get("name") for s in ET.fromstring(files["xl/workbook.xml"]).iter(NS + "sheet")]
    assert names == ["Protokol", "Ďalší hárok"]
    result = {}
    for i, name in enumerate(names, 1):
        tree = ET.fromstring(files[f"xl/worksheets/sheet{i}.xml"])
        cells = {}
        for c in tree.iter(NS + "c"):
            kind = c.get("t", "n")
            value = c.findtext(NS + "v")
            formula = c.find(NS + "f")
            if formula is not None:
                item = ("formula", formula.text, formula.attrib)
            elif kind == "inlineStr":
                item = ("string", text(c))
            elif value is None:
                continue
            elif kind == "s":
                item = ("string", strings[int(value)])
            elif kind == "n":
                item = ("number", Decimal(value))
            else:
                item = (kind, value)
            addr = c.attrib["r"]
            assert addr not in cells
            cells[addr] = item
        result[name] = (cells, sorted(c.get("ref") for c in tree.iter(NS + "mergeCell")))
    return result


def compare(original, baseline, current):
    template, previous, actual = map(parts, (original, baseline, current))
    before = model(previous)
    after = model(actual)
    assert before == after, "Workbook values, formulas, types, addresses or merges differ"
    assert after["Protokol"][0]["N40"] == ("formula", "1+1", {})
    assert after["Ďalší hárok"][0]["A1"] == ("string", "Ponechať")
    assert template.keys() == actual.keys()
    for path in template:
        if path != TARGET:
            assert template[path] == actual[path], path
    old = ET.fromstring(template[TARGET])
    new = ET.fromstring(actual[TARGET])
    styles = {c.get("r"): c.get("s") for c in new.iter(NS + "c")}
    for c in old.iter(NS + "c"):
        if c.get("s") is not None:
            assert styles[c.get("r")] == c.get("s"), c.get("r")
    return sum(len(row[0]) for row in after.values())


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Use Python without -O")
    print(compare(*(Path(p) for p in sys.argv[1:])))

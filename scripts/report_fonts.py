"""Recreate the bundled PDF faces from the UI's Inter variable font.

Only required when the source font changes. Use fonttools==4.69.1.
All glyphs are retained. The renderer reads horizontal advances and the
legacy kern table directly, without depending on installed system fonts.
"""

from collections import defaultdict
from pathlib import Path

from fontTools.ttLib import TTFont, newTable
from fontTools.ttLib.tables._k_e_r_n import KernTable_format_0
from fontTools.varLib.instancer import instantiateVariableFont

ROOT = Path(__file__).resolve().parents[1] / 'assets' / 'fonts'


def pairs(font):
    # GPOS class to horizontal kerning pairs for the Latin typography of
    # the protocol. A specific pair takes precedence over its class pair.
    names = {name for code, name in font.getBestCmap().items()
             if code < 0x250 or 0x2000 <= code <= 0x206f}
    gpos = font['GPOS'].table
    lookups = next(r.Feature.LookupListIndex for r in gpos.FeatureList.FeatureRecord if r.FeatureTag == 'kern')
    result = defaultdict(int)
    for index in dict.fromkeys(lookups):
        adjustments = {}
        for table in gpos.LookupList.Lookup[index].SubTable:
            table = getattr(table, 'ExtSubTable', table)
            if table.Format == 1:
                for left, group in zip(table.Coverage.glyphs, table.PairSet):
                    if left in names:
                        for rec in group.PairValueRecord:
                            if rec.SecondGlyph in names:
                                adjustments.setdefault((left, rec.SecondGlyph), rec.Value1.XAdvance)
            else:
                for left in names.intersection(table.Coverage.glyphs):
                    row = table.Class1Record[table.ClassDef1.classDefs.get(left, 0)]
                    for right in names:
                        rec = row.Class2Record[table.ClassDef2.classDefs.get(right, 0)]
                        adjustments.setdefault((left, right), rec.Value1.XAdvance)
        for key, delta in adjustments.items():
            result[key] += delta
    return sorted((k, v) for k, v in result.items() if v)


def build(weight):
    font = TTFont(ROOT / "InterVariable.ttf", recalcTimestamp=False)
    instantiateVariableFont(font, {"wght": weight, "opsz": 14}, inplace=True)
    offsets = pairs(font)
    table = newTable("kern")
    table.version = 0
    table.kernTables = []
    for pos in range(0, len(offsets), 10000):
        sub = KernTable_format_0()
        sub.version = 0
        sub.coverage = 1
        sub.kernTable = dict(offsets[pos:pos + 10000])
        table.kernTables.append(sub)
    font["kern"] = table
    for tag in ("GPOS", "GDEF", "GSUB", "STAT"):
        if tag in font:
            del font[tag]
    for name in font['name'].names:
        if name.nameID in (1, 4, 6, 16):
            name.string = f"InterReport-{weight}".encode(name.getEncoding())
    font.save(ROOT / f"InterReport-{weight}.ttf")


if __name__ == "__main__":
    for value in (440, 675):
        build(value)

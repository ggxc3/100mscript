"""Bundle the offline atlas, report fonts and artwork for the Blood desktop.

The same indexed payload fits in the Windows executable and macOS Resources.
It has no absolute paths. Only the index and requested tiles are read at runtime.
"""
from contextlib import ExitStack
from pathlib import Path
import argparse
import os
import struct
import sys
import tempfile
import zlib

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "assets"
SYS_FILES = (
    "area.svg", "route.svg", "points.svg", "hills.svg", "tunely.json",
    "fonts/InterReport-440.ttf", "fonts/InterReport-675.ttf",
    "fonts/Inter-LICENSE", "Blood-LICENSE.txt",
)
TAG = b"100mscriptMAP01!"
sys.path.insert(0, str(ROOT / "web/build"))
from atlas import sources  # noqa: E402


def deflate(data):
    c = zlib.compressobj(9, zlib.DEFLATED, -15)
    return c.compress(data) + c.flush()


def assemble(stream):
    tiles, license_text = sources()
    start = stream.tell()
    directory = bytearray()
    seen = set()

    def put(key, raw, size, crc):
        if key in seen:
            raise ValueError(f"Duplicate asset {key}")
        seen.add(key)
        name = key.encode()
        directory.extend(struct.pack("<IIIII", stream.tell() - start, len(raw), size, crc, len(name)))
        directory.extend(name)
        stream.write(raw)

    extra = {
        "ODbL.txt": license_text,
        "geographiclib.txt": (ROOT / "licenses/geographiclib.txt").read_bytes(),
        "zony-app.txt": (ROOT / "licenses/zony-app.txt").read_bytes(),
    }
    for name in (*SYS_FILES, *extra):
        data = extra[name] if name in extra else (ASSETS / name).read_bytes()
        put(name, deflate(data), len(data), zlib.crc32(data))
    with ExitStack() as stack:
        files = {path: stack.enter_context(path.open("rb")) for path in {t[1] for t in tiles}}
        for _, path, key, offset, length, size, crc in tiles:
            src = files[path]
            src.seek(offset)
            raw = src.read(length)
            if len(raw) != length:
                raise ValueError(f"Truncated tile {key}")
            put(key, raw, size, crc)
    payload = stream.tell() - start
    packed = deflate(directory)
    stream.write(packed)
    stream.write(struct.pack("<16sIIII", TAG, payload, len(packed), len(directory), zlib.crc32(directory)))
    print(f"Native assets • {len(tiles)} tiles, {len(packed):,} index bytes, {stream.tell() - start:,} bytes total")


def pack(path):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=path.parent) as tmp:
        target = Path(tmp) / path.name
        with target.open("wb") as stream:
            assemble(stream)
        os.replace(target, path)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("destination", type=Path)
    pack(p.parse_args().destination)

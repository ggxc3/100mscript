"""Repack the stock Freemap tiles into small, immutable static assets.

Keep every original tile in S-JTSK and preserve its raw deflate stream. A
regional view needs just a few bundles, never the entire national archive.
"""
import hashlib
import json
from pathlib import Path
import struct
import zipfile

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "assets" / "freemap"
OUT = ROOT / "web" / "dist" / "atlas"
LIMIT = 1024 * 1024


def sources():
    """Identify original raw DEFLATE ranges for both native and web builds."""
    tiles = []
    licenses = set()
    for part in range(9):
        name = SRC / f"freemap-{part}.zip"
        with zipfile.ZipFile(name) as z, name.open("rb") as f:
            licenses.add(z.read("ODbL.txt"))
            for item in z.infolist():
                if item.filename == "ODbL.txt":
                    continue
                level, x, y = map(int, item.filename.split("/"))
                if item.compress_type != zipfile.ZIP_DEFLATED:
                    raise ValueError(f"Unknown encoding for {item.filename}")
                f.seek(item.header_offset + 26)
                n, extra = struct.unpack("<HH", f.read(4))
                # Group neighbouring tiles at all levels of detail.
                step = (64, 8, 2, 1, 2, 16, 16, 16, 64)[level]
                order = (level not in (0, 5, 8), x * step // 8, y * step // 8, level, x, y)
                tiles.append((order, name, item.filename, item.header_offset + 30 + n + extra, item.compress_size, item.file_size, item.CRC))
    return sorted(tiles), b"\n".join(sorted(licenses))


def pack():
    OUT.mkdir(exist_ok=True, parents=True)
    index, chunks = {}, []
    tiles, license_text = sources()
    (OUT / "ODbL.txt").write_bytes(license_text)
    files = {path: path.open("rb") for path in SRC.glob("freemap-*.zip")}

    def flush(buf):
        digest = hashlib.sha256(buf).hexdigest()[:20]
        name = digest + ".bin"
        path = OUT / name
        if not path.exists() or path.read_bytes() != buf:
            path.write_bytes(buf)
        chunks.append([name, len(buf)])

    block = bytearray()
    for _, path, key, start, length, _, _ in tiles:
        if len(block) + length > LIMIT:
            flush(block)
            block.clear()
        if key in index:
            raise ValueError(f"Duplicate tile {key}")
        index[key] = [len(chunks), len(block), length]
        files[path].seek(start)
        block += files[path].read(length)
    if block:
        flush(block)
    for f in files.values():
        f.close()
    for path in OUT.glob("*.bin"):
        if path.name not in {name for name, _ in chunks}:
            path.unlink()
    spec = {"chunks": chunks, "tiles": index}
    raw = json.dumps(spec, separators=(",", ":"), sort_keys=True).encode()
    (OUT / "index.json").write_bytes(raw)
    print(f"Freemap • {len(index)} tiles, {len(chunks)} packs, {sum(c[1] for c in chunks):,} bytes")


if __name__ == "__main__":
    pack()

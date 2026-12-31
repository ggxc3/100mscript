"""Replay a local reference in Chrome, then check every screenshot and export.

Requires Pillow, pypdf, openpyxl and Poppler. Inputs are synthetic. A
reference is a complete, already built static folder, never a remote site.
"""
import argparse
from collections import Counter
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import warnings

from PIL import Image, ImageChops, ImageStat
from openpyxl import load_workbook
from pypdf import PdfReader

ROOT = Path(__file__).resolve().parents[1]


def capture(dist, output, *, legacy=False):
    env = dict(os.environ, MEASURE_BROWSER="chromium", MEASURE_CHANNEL="chrome",
               MEASURE_LEGACY_REFERENCE="1" if legacy else "0",
               MEASURE_COMPARE_PIXELS="1", MEASURE_TEST_OFFLINE="full",
               MEASURE_TEST_BUILD=str(dist.resolve()), MEASURE_COMPARE_OUTPUT=str(output))
    env.pop("MEASURE_TEST_URL", None)
    subprocess.run(["node", "--test", "web/tests/browser.mjs"], cwd=ROOT, env=env, check=True)


def sheet(path):
    with warnings.catch_warnings():
        warnings.filterwarnings("ignore", message="Workbook contains no .*style.*")
        book = load_workbook(path)
    return {s.title: (sorted(map(str, s.merged_cells.ranges)), {
        c.coordinate: (c.value, c.data_type, c.number_format) for row in s for c in row if c.value is not None
    }) for s in book}


def document(path):
    reader = PdfReader(path)
    words = subprocess.check_output(["pdftotext", "-layout", path, "-"]).decode()
    text = [part.split() for part in words.split("\f")]
    bookmarks = [(item.title, reader.get_destination_page_number(item)) for item in reader.outline]
    # Compare each embedded map at original resolution, even if multiple
    # pages in one file reuse the same underlying image.
    pictures = [[(image.image.size, image.data) for image in page.images] for page in reader.pages]
    return reader.metadata.title, reader.metadata.author, text, bookmarks, pictures


def render(path, prefix):
    subprocess.run(["pdftoppm", "-scale-to", "1200", path, prefix], check=True)
    return sorted(prefix.parent.glob(prefix.name + "-*.ppm"))


def verify(before, after, *, reports=False, legacy=False):
    # New map search and per-tab update states have no old screen to compare.
    # Browser tests verify their UI and retain separate captures for review.
    def comparable(folder):
        return {p.name for p in folder.iterdir() if not (p.is_dir() and p.name in ("updates", "lookup"))}

    names = comparable(before)
    if names != comparable(after):
        raise SystemExit("Different screenshots or downloads")
    if legacy:
        # The old alert was attached to the top of the form. Now the invalid
        # input takes focus and includes the alert. Test those semantics in
        # Playwright, and keep both screenshots available for human review.
        names.remove("error.png")
        print("New screens: focused workbook error, update dialog, map lookup.")
    counts = Counter(Path(name).suffix for name in names)
    required = (".pdf",) if reports else (".pdf", ".csv", ".xlsx", ".png")
    if not all(counts[ext] for ext in required):
        raise SystemExit("Incomplete browser comparison")
    worst = 0.0
    pages = 0
    maps = 0
    for name in sorted(names):
        a, b = before / name, after / name
        if legacy and name == "stations-dark.png":
            # The search form moves the detail text down in the 350 px side
            # panel. The map, heading, toolbar, tabs and controls must match.
            with Image.open(a) as old, Image.open(b) as new:
                if old.size != new.size:
                    raise SystemExit("Different station screenshot dimensions")
                box = ImageChops.difference(old.convert("RGB"), new.convert("RGB")).getbbox()
                if not box or box[0] < old.width - 350 or box[1] < 180:
                    raise SystemExit("Unexpected change outside the map detail panel in " + name)
            print("Station screenshot matches outside the new lookup and shifted details.")
        elif a.suffix == ".xlsx":
            if sheet(a) != sheet(b):
                raise SystemExit("Different Excel data, formulas, merges or number formats in " + name)
        elif a.suffix == ".pdf":
            left, right = document(a), document(b)
            if left != right:
                raise SystemExit("Different PDF text, bookmarks or map content in " + name)
            maps += sum(map(len, left[-1]))
            with TemporaryDirectory() as tmp:
                old = render(a, Path(tmp) / "old")
                new = render(b, Path(tmp) / "new")
                if len(old) != len(new):
                    raise SystemExit("Different page count in " + name)
                for i, (x, y) in enumerate(zip(old, new)):
                    with Image.open(x) as original, Image.open(y) as actual:
                        if original.size != actual.size:
                            raise SystemExit("Different page dimensions in " + name)
                        diff = ImageChops.difference(original, actual)
                        error = sum(ImageStat.Stat(diff).mean) / (3 * 255)
                        worst = max(worst, error)
                        pages += 1
                        if error > 0.001:
                            raise SystemExit(f"Mean channel difference {error:.4%} in {name}, page {i + 1}")
        elif a.read_bytes() != b.read_bytes():
            raise SystemExit("Different pixels or CSV bytes in " + name)
    print("Matching browser outputs", dict(sorted(counts.items())))
    print(f"{pages} PDF pages, {maps} original-resolution maps, max page mean channel difference {worst:.4%}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path, nargs="?", default=ROOT / "web/dist")
    parser.add_argument("--captures", action="store_true", help="Compare existing capture directories")
    parser.add_argument("--reports", action="store_true", help="Compare directories containing only synthetic PDFs")
    parser.add_argument("--legacy", action="store_true", help="Compare against the pre-migration interface (7cf4b6f)")
    args = parser.parse_args()
    if args.reports and args.legacy:
        parser.error("--reports compares PDF content only")
    if args.captures or args.reports:
        verify(args.reference, args.candidate, reports=args.reports, legacy=args.legacy)
        return
    with TemporaryDirectory(prefix="screen-check-", dir=ROOT / "target") as tmp:
        before, after = Path(tmp) / "before", Path(tmp) / "after"
        capture(args.reference, before, legacy=args.legacy)
        capture(args.candidate, after)
        verify(before, after, legacy=args.legacy)


if __name__ == "__main__":
    main()

"""Regression tests for versioning and the contents of source packages."""
import shutil
import zipfile
import tempfile
import unittest
from pathlib import Path

from distribution import ROOT, VERSION_FILE, bump, current, label, package_source, source_files


class SourcePackage(unittest.TestCase):
    def test_only_shipped_examples_are_included_without_git(self):
        # A local project copy may have no repository or .gitignore.
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            required = {
                "README.md", "workspace.blood", "package.lock", "blood/package.blood",
                "blood/src/measure.blood", "blood/workflow/src/navigation.blood",
                "blood/cartography/src/atlas.blood", "web/panel/src/form.blood",
                "scripts/setup_blood.py", "scripts/build.py", "assets/Blood-LICENSE.txt",
                "native/package.blood", "web/engine/package.blood", "desktop/package.blood",
                "desktop/host/100mscript.manifest", "desktop/src/main.blood", "desktop/host/windows.c",
                "assets/icon.icns", "assets/icon.ico", "assets/icon.png",
                "assets/area.svg", "assets/route.svg", "assets/points.svg", "assets/hills.svg",
                "assets/tunely.json", "scripts/build_tunnels.py", "docs/mapa.md",
                *(f"assets/freemap/freemap-{n}.zip" for n in range(9)),
                *(f"scripts/freemap/src/{name}.blood" for name in
                  ("main", "features", "geometry", "mapsforge", "overview", "relief")),
                "web/src/app.tsx", "web/src/map/map.css", "web/build/app.mjs", "tests/synthetic.py",
                "tests/replay.py", "tests/variants.py", "tests/cases/inputs.json", "tests/cases/expected.json",
                "tests/cases/requests.json", "web/tests/replay.mjs",
                "examples/meranie_lte.csv", "examples/meranie_5g.csv",
                "examples/pokrytie.json", "examples/zony.json", "examples/frekvencie.json",
                "examples/AKO_ZACAT.txt", "docs/benchmarks/none.json",
            }
            private = {
                "data/measurements.csv", "data/results/audit.json", "data/notes.txt",
                "filters/old.txt", "filtre_5G/old.txt", "blood/src/example.txt", "web/dist/measure.wasm",
                "docs/benchmarks/private.json", "docs/benchmarks/drive.json",
                "target/benchmarks/none.json", "target/toolchain/local/bin/blood",
                "examples/meranie_lte_zones.csv", "examples/own.csv", "examples/custom.json",
                "examples/meranie_lte_zones.xlsx", "docs/private.docx", "tests/cases/private.json",
                "assets/freemap/own.zip", "assets/freemap/freemap-private.zip",
                "assets/freemap/freemapV5-slovakia.osm.map",
                "assets/other.zip", "assets/other.svg", "assets/icon.old", "docs/private.md", "docs/private.txt",
                "measurements.csv", "my-config.json", "scripts/__pycache__/test.pyc",
            }
            for name in required | private:
                path = root / name
                path.parent.mkdir(exist_ok=True, parents=True)
                path.touch()
            (root / VERSION_FILE).write_bytes((ROOT / VERSION_FILE).read_bytes())
            contents = set(source_files(root))
            package_source(root)
            with zipfile.ZipFile(root / "target/dist" / f"100mscript_{label(root)}_source.zip") as zipped:
                self.assertEqual(set(zipped.namelist()), contents)
            self.assertTrue(required <= contents, required - contents)
            self.assertFalse(private & contents, private & contents)


class Versions(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / VERSION_FILE).parent.mkdir(parents=True)
        shutil.copyfile(ROOT / VERSION_FILE, self.root / VERSION_FILE)

    def test_bump(self):
        major, minor, patch = current(self.root)[0]
        self.assertEqual(bump("patch", root=self.root), f"{major}.{minor}.{patch+1}")
        self.assertEqual(bump("minor", root=self.root), f"{major}.{minor+1}.0")
        self.assertEqual(bump("major", root=self.root), f"{major+1}.0.0")
        self.assertEqual(current(self.root)[0], (major + 1, 0, 0))

    def test_override_and_invalid_inputs(self):
        self.assertEqual(bump("patch", " 10000.23.456 ", self.root), "10000.23.456")
        for value in ("10000.23.456", "0.0.0", "1.2", "10001.1.01", "65536.0.0", "x", "10002.0.0-a"):
            with self.subTest(value=value), self.assertRaises(ValueError):
                bump("patch", value, self.root)
        self.assertEqual(current(self.root)[0], (10000, 23, 456))

    def test_missing_or_duplicate_version_does_not_change_files(self):
        manifest = self.root / VERSION_FILE
        first = manifest.read_bytes()
        for content in [b"", first + first, b'pub const VERSION:str = "1.1.201000"\n']:
            manifest.write_bytes(content)
            with self.assertRaises(ValueError):
                bump("patch", root=self.root)
            self.assertEqual(manifest.read_bytes(), content)

    def test_changes_only_the_version_even_on_windows(self):
        manifest = self.root / VERSION_FILE
        contents = b'namespace measure\r\npub const VERSION: str = "4.0.0"\r\n// 4.0.0\r\n'
        manifest.write_bytes(contents)
        self.assertEqual(bump("minor", root=self.root), "4.1.0")
        self.assertEqual(manifest.read_bytes(), contents.replace(b"4.0.0", b"4.1.0", 1))

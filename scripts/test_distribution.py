"""Regression tests for versioning and the contents of source packages."""
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from distribution import ROOT, bump, current


class SourcePackage(unittest.TestCase):
    def test_only_shipped_examples_are_included_without_git(self):
        # A local project copy may have no repository or .gitignore.
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            for name in ("Cargo.toml", "Cargo.lock", "build.rs", "README.md"):
                shutil.copyfile(ROOT / name, root / name)
            required = {
                "src/main.rs", "src/lib.rs", "src/cli.rs", "tests/regression.rs",
                "workspace.blood", "blood/build.py", "blood/windows.rs", "blood/package.blood",
                "blood/src/measure.blood", "blood/workflow/src/navigation.blood",
                "blood/cartography/src/atlas.blood", "web/panel/src/form.blood",
                "scripts/setup_blood.py", "scripts/blood_reference.txt", "assets/Blood-LICENSE.txt",
                "assets/icon.icns", "assets/icon.ico", "assets/icon.png",
                "assets/area.svg", "assets/route.svg", "assets/points.svg", "assets/hills.svg",
                "assets/tunely.json", "scripts/build_tunnels.py", "docs/mapa.md",
                *(f"assets/freemap/freemap-{n}.zip" for n in range(9)),
                *(f"scripts/freemap/{name}.rs" for name in
                  ("main", "features", "geometry", "mapsforge", "overview", "relief")),
                "src/desktop/map/basemap/format.rs",
                "examples/meranie_lte.csv", "examples/meranie_5g.csv",
                "examples/pokrytie.json", "examples/zony.json", "examples/frekvencie.json",
                "examples/AKO_ZACAT.txt",
            }
            private = {
                "data/measurements.csv", "data/results/audit.json", "data/notes.txt",
                "filters/old.txt", "filtre_5G/old.txt", "blood/src/example.txt", "web/dist/measure.wasm",
                "target/benchmarks/none.json", "target/toolchain/local/bin/blood",
                "examples/meranie_lte_zones.csv", "examples/own.csv", "examples/custom.json",
                "examples/meranie_lte_zones.xlsx", "docs/private.docx",
                "assets/freemap/own.zip", "assets/freemap/freemap-private.zip",
                "assets/freemap/freemapV5-slovakia.osm.map",
                "assets/other.zip", "assets/other.svg", "assets/icon.old", "docs/private.md", "docs/private.txt",
                "measurements.csv", "my-config.json", "scripts/__pycache__/test.pyc",
            }
            for name in required | private:
                path = root / name
                path.parent.mkdir(exist_ok=True, parents=True)
                path.touch()
            result = subprocess.run(
                ["cargo", "package", "--list", "--locked", "--offline", "--allow-dirty"],
                cwd=root, capture_output=True, encoding="utf-8", timeout=60,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            contents = {Path(p).as_posix() for p in result.stdout.splitlines()}
            self.assertTrue(required <= contents, required - contents)
            self.assertFalse(private & contents, private & contents)


class Versions(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        for f in ("Cargo.toml", "Cargo.lock"):
            shutil.copyfile(ROOT / f, self.root / f)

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

    def test_mismatch_leaves_manifest_untouched(self):
        manifest = self.root / "Cargo.toml"
        before = manifest.read_bytes()
        (self.root / "Cargo.lock").write_text("")
        with self.assertRaises(ValueError):
            bump("patch", root=self.root)
        self.assertEqual(manifest.read_bytes(), before)

    def test_dependency_versions_are_ignored_in_normalized_manifests(self):
        manifest = self.root / "Cargo.toml"
        dependency = '\n[dependencies.sample_library]\nversion = "1.2.3"\n'
        with manifest.open("a", encoding="utf-8") as file:
            file.write(dependency)
        major, minor, patch = current(self.root)[0]
        self.assertEqual(bump("patch", root=self.root), f"{major}.{minor}.{patch+1}")
        self.assertTrue(manifest.read_text(encoding="utf-8").endswith(dependency))

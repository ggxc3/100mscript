"""Offline checks for the build prerequisite. Never download or run code here."""
import hashlib
import io
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from setup_blood import SHA256, host, install


class CompilerPackage(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.archive = self.root / "archive"
        self.dest = self.root / "local"

    def extract(self, system):
        digest = hashlib.sha256(self.archive.read_bytes()).hexdigest()
        with patch.dict(SHA256, {system: digest}):
            install(self.archive, self.dest, system)

    def test_select_release(self):
        for os_name, cpu, expected in (
            ("Darwin", "arm64", "macos-arm64"), ("Windows", "AMD64", "windows-x86_64"),
            ("Linux", "aarch64", "linux-arm64"), ("Linux", "x86_64", "linux-x86_64"),
        ):
            with patch("platform.system", return_value=os_name), patch("platform.machine", return_value=cpu):
                self.assertEqual(host(), expected)

    def test_wrong_digest_prevents_extraction(self):
        self.archive.write_bytes(b"unexpected response")
        with self.assertRaisesRegex(ValueError, "SHA-256"):
            install(self.archive, self.dest, "linux-x86_64")
        self.assertFalse(self.dest.exists())

    def test_windows_uses_sibling_share_directory(self):
        with zipfile.ZipFile(self.archive, "w") as archive:
            archive.writestr("bin/blood.exe", b"test")
            archive.writestr("share/blood/std-store/sysroot.k2", b"std")
        self.extract("windows-x86_64")
        self.assertEqual((self.dest / "bin/blood.exe").read_bytes(), b"test")

    def test_parent_components_rejected(self):
        with zipfile.ZipFile(self.archive, "w") as archive:
            archive.writestr("../outside", b"test")
        with self.assertRaisesRegex(ValueError, "Invalid compiler path"):
            self.extract("windows-x86_64")
        self.assertFalse((self.root / "outside").exists())

    def test_unix_keeps_standard_library_next_to_executable(self):
        with tarfile.open(self.archive, "w:gz") as archive:
            for name in ("blood", "std-store/sysroot.k2"):
                item = tarfile.TarInfo(name)
                item.size = 4
                item.mode = 0o755 if name == "blood" else 0o644
                archive.addfile(item, io.BytesIO(b"test"))
        self.extract("linux-x86_64")
        self.assertEqual((self.dest / "bin/std-store/sysroot.k2").read_bytes(), b"test")
        self.assertEqual((self.dest / "bin/blood").read_bytes(), b"test")

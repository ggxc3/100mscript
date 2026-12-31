"""Guard the inventory and the process exit contract of Windows UI tests."""
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import desktop_checks


class DesktopChecks(unittest.TestCase):
    def stage_sample(self, case, expected):
        with tempfile.TemporaryDirectory() as test:
            root = Path(test)
            project = root / "desktop/src"
            project.mkdir(parents=True)
            (project / "main.blood").write_text(
                "namespace desktop\npub fn main() -> u8 {\n    0u8\n}\nfn kept() {}\n")
            (project / "sample_tests.blood").write_text("namespace desktop\n" + case)
            with patch.object(desktop_checks, "ROOT", root):
                files = ["desktop/src/main.blood", "desktop/src/sample_tests.blood"]
                with patch.object(desktop_checks, "source_files", return_value=files):
                    names = desktop_checks.stage(root / "test", expected)
            output = root / "test/desktop/src"
            self.assertIn("fn kept()", (output / "main.blood").read_text())
            self.assertNotIn("pub fn main()", (output / "main.blood").read_text())
            return names, (output / "verify.blood").read_text()

    def test_keep_each_body_and_order(self):
        body = "{\n    if true {\n        assert false\n    }\n}"
        other = "{\n    assert 2 == 2\n}"
        names, code = self.stage_sample(
            f'test "one" {body}\n{desktop_checks.BOTH}test "two" {other}\n',
            {"desktop.one", "desktop.two"})
        self.assertEqual(names, ["desktop.one", "desktop.two"])
        self.assertIn(f'if id == "0" {body}', code)
        self.assertIn(f'if id == "1" {other}', code)

    def test_refuse_to_skip_unknown_or_missing_cases(self):
        for case in ('test "one" {\n}\n', 'test "one" (seed:u64) {\n}\n', '@skip("skip")\ntest "one" {\n}\n'):
            with self.subTest(case=case), self.assertRaises(ValueError):
                self.stage_sample(case, {"desktop.one", "desktop.two"})

    def test_check_result_and_exit_code(self):
        for code, output in [(1, b"verified 0"), (0, b""), (0, b"verified 1")]:
            result = subprocess.CompletedProcess([], code, stdout=output)
            with self.subTest(code=code, output=output), patch("subprocess.run", return_value=result):
                with self.assertRaises(SystemExit):
                    desktop_checks.run_cases("dummy", ["desktop.one"], {})


if __name__ == "__main__":
    unittest.main()

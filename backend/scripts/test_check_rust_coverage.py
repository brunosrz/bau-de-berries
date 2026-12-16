"""Regression tests for the Rust coverage gate."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
CHECK = ROOT / "backend/scripts/check-rust-coverage.py"


class CoverageGateTests(unittest.TestCase):
    def run_gate(self, *, uncovered=False, missing=False):
        paths = sorted((ROOT / "backend/crates").glob("*/src/**/*.rs"))
        files = [
            {"filename": str(path), "summary": {"lines": {
                "count": 10, "covered": 9 if uncovered and i == 0 else 10,
                "percent": 90 if uncovered and i == 0 else 100,
            }}}
            for i, path in enumerate(paths)
        ]
        if missing:
            files.pop()
        with tempfile.TemporaryDirectory() as directory:
            report = Path(directory) / "report.json"
            report.write_text(json.dumps({"data": [{"files": files}]}))
            return subprocess.run(
                [sys.executable, str(CHECK), str(report)],
                capture_output=True, text=True, check=False,
            )

    def test_complete_report_passes(self):
        self.assertEqual(self.run_gate().returncode, 0)

    def test_one_uncovered_line_fails_even_when_rounded(self):
        self.assertEqual(self.run_gate(uncovered=True).returncode, 1)

    def test_missing_source_fails(self):
        result = self.run_gate(missing=True)
        self.assertEqual(result.returncode, 1)
        self.assertIn("ausente:", result.stdout)


if __name__ == "__main__":
    unittest.main()

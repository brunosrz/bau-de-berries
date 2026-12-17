"""Regressões do leitor LCOV usado na união de testes nativos e Wasm."""
import importlib.util
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location(
    "merge_rust_coverage", Path(__file__).with_name("merge-rust-coverage.py")
)
coverage = importlib.util.module_from_spec(spec)
spec.loader.exec_module(coverage)


class MergeCoverageTests(unittest.TestCase):
    def test_repeated_records_accumulate_counts_and_preserve_uncovered_lines(self):
        with tempfile.TemporaryDirectory() as directory:
            report = Path(directory) / "report.lcov"
            source = Path(directory) / "lib.rs"
            report.write_text(
                f"SF:{source}\nDA:1,0\nDA:2,3\nend_of_record\n"
                f"SF:{source}\nDA:1,2\nDA:3,0\nend_of_record\n"
            )
            self.assertEqual(coverage.read_lcov(report)[source.resolve()], {1: 2, 2: 3, 3: 0})

    def test_invalid_line_numbers_and_counts_are_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            report = Path(directory) / "report.lcov"
            for entry in ("DA:0,1", "DA:1,-1"):
                report.write_text(f"SF:/tmp/lib.rs\n{entry}\nend_of_record\n")
                with self.subTest(entry=entry), self.assertRaises(ValueError):
                    coverage.read_lcov(report)

    def test_lines_outside_a_source_record_are_ignored(self):
        with tempfile.TemporaryDirectory() as directory:
            report = Path(directory) / "report.lcov"
            report.write_text("DA:1,4\nSF:/tmp/lib.rs\nDA:2,1\nend_of_record\nDA:3,9\n")
            self.assertEqual(coverage.read_lcov(report), {Path("/tmp/lib.rs"): {2: 1}})


if __name__ == "__main__":
    unittest.main()

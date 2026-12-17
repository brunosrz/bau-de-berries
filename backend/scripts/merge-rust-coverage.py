#!/usr/bin/env python3
"""Union LLVM LCOV line counts from native tests and the local wasm Worker."""
import argparse
import json
from pathlib import Path


def read_lcov(path):
    files = {}
    current = None
    for line in path.read_text().splitlines():
        if line.startswith("SF:"):
            current = Path(line[3:]).resolve()
            files.setdefault(current, {})
        elif line.startswith("DA:") and current is not None:
            number, count, *_ = line[3:].split(",")
            number, count = int(number), int(count)
            if number < 1 or count < 0:
                raise ValueError(f"Invalid LCOV line in {path}: {line}")
            files[current][number] = files[current].get(number, 0) + count
        elif line == "end_of_record":
            current = None
    return files


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("reports", type=Path, nargs="+")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    sources = {p.resolve() for p in (root / "backend/crates").glob("*/src/**/*.rs")}
    merged = {}
    for report in args.reports:
        for path, lines in read_lcov(report).items():
            if path not in sources:
                continue
            target = merged.setdefault(path, {})
            for number, count in lines.items():
                target[number] = target.get(number, 0) + count
    entries = []
    for path, lines in sorted(merged.items()):
        count = len(lines)
        covered = sum(n > 0 for n in lines.values())
        entries.append({
            "filename": str(path),
            "summary": {"lines": {
                "count": count, "covered": covered,
                "percent": 100 * covered / count if count else 0,
            }},
            "missing_lines": sorted(n for n, count in lines.items() if count == 0),
        })
    if not entries:
        parser.error("no workspace source lines found in reports")
    args.output.write_text(json.dumps({"data": [{"files": entries}]}))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Validate LLVM JSON line coverage against every Rust workspace source file."""
import argparse
import json
from pathlib import Path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("report", type=Path)
    parser.add_argument("--minimum", type=float, default=100.0)
    args = parser.parse_args()
    if not 0 <= args.minimum <= 100:
        parser.error("--minimum must be between 0 and 100")

    root = Path(__file__).resolve().parents[2]
    sources = {p.resolve() for p in (root / "backend/crates").glob("*/src/**/*.rs")}
    if not sources:
        parser.error("no Rust source files found")
    data = json.loads(args.report.read_text())["data"]
    # LLVM may emit more than one export. Require a merged report to avoid
    # double counting overlapping binaries.
    if len(data) != 1:
        parser.error("expected one merged LLVM coverage export")
    files = {}
    for entry in data[0]["files"]:
        path = Path(entry["filename"]).resolve()
        if path in sources:
            if path in files:
                parser.error(f"duplicate coverage entry: {path}")
            files[path] = entry["summary"]["lines"]
    missing = sources - files.keys()
    covered = sum(item["covered"] for item in files.values())
    total = sum(item["count"] for item in files.values())
    print(f"Linhas Rust instrumentadas: {covered}/{total} ({100 * covered / total if total else 0:.2f}%)")
    print(f"Arquivos ausentes no relatório: {len(missing)}")
    for path in sorted(missing):
        print(f"  ausente: {path.relative_to(root)}")
    for path, lines in sorted(files.items(), key=lambda pair: pair[1]["percent"]):
        if lines["covered"] < lines["count"]:
            print(f"  {lines['covered']}/{lines['count']} {path.relative_to(root)}")
    # Missing files never count as covered, even when the reported total is 100%.
    if missing or not total or covered * 100 < args.minimum * total:
        raise SystemExit(1)


if __name__ == "__main__":
    main()

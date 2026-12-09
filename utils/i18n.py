"""Ordena as chaves de arquivos JSON de tradução de forma determinística."""

from __future__ import annotations

import argparse
import json
from pathlib import Path

METADATA_KEYS = ("$schema", "$comment")
DEFAULT_FILES = tuple(sorted(Path("packages/i18n/messages").glob("*.json")))


def sorted_messages(data: dict[str, object]) -> dict[str, object]:
    """Mantém metadados no início e ordena as mensagens alfabeticamente."""
    metadata = {key: data[key] for key in METADATA_KEYS if key in data}
    messages = {key: value for key, value in data.items() if key not in metadata}
    return {**metadata, **dict(sorted(messages.items()))}


def check_file(path: Path, *, write: bool) -> bool:
    """Verifica ou reescreve um arquivo de mensagens."""
    original = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(original, dict):
        raise TypeError(f"arquivo de traduções inválido: {path}")
    ordered = sorted_messages(original)
    if list(original) == list(ordered):
        return True
    if write:
        path.write_text(
            json.dumps(ordered, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        return True
    print(f"chaves de tradução fora de ordem: {path}")
    return False


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="*", type=Path)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--check", action="store_true")
    group.add_argument("--write", action="store_true")
    args = parser.parse_args()
    paths = tuple(args.paths) or DEFAULT_FILES
    return 0 if all(check_file(path, write=args.write) for path in paths) else 1


if __name__ == "__main__":
    raise SystemExit(main())

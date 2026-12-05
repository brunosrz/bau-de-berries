#!/usr/bin/env python3
"""Checks leves de metadados do repositório usados pelo GitHub Actions."""

from __future__ import annotations

import os
import re
import sys


CONVENTIONAL_TITLE = re.compile(
    r"^(?:build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test)"
    r"(?:\([a-z0-9][a-z0-9._/-]*\))?!?: \S.*$"
)
PR_NUMBER_SUFFIX = re.compile(r"\s+\(#\d+\)$")


def check_pr_title() -> int:
    """Validate the pull request title as a Conventional Commit subject."""
    title = os.environ.get("PR_TITLE", "").strip()
    subject = PR_NUMBER_SUFFIX.sub("", title)
    if len(subject) <= 72 and CONVENTIONAL_TITLE.fullmatch(subject):
        print("Título do PR válido.")
        return 0

    print(
        "Título inválido. Use Conventional Commits, com até 72 caracteres; "
        "exemplos: `feat: adiciona blog` ou `fix(hero): corrige layout`.",
        file=sys.stderr,
    )
    return 1


def main() -> int:
    """Run the requested repository check."""
    if sys.argv[1:] == ["pr-title"]:
        return check_pr_title()
    print("Uso: python utils/checks.py pr-title", file=sys.stderr)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())

"""Configuração temporária para builds locais da Vercel com dependências instaladas."""

import json
import tempfile
from contextlib import contextmanager
from pathlib import Path


def missing_build_tools(root):
    root = Path(root)
    return [
        str(path.relative_to(root))
        for app, tools in {
            "web": ("vite",),
            "social": ("vite", "paraglide-js"),
            "loja": ("vite",),
        }.items()
        for tool in tools
        if not (path := root / "apps" / app / "node_modules" / ".bin" / tool).is_file()
    ]


@contextmanager
def local_vercel_config(project_directory):
    project_directory = Path(project_directory)
    source = project_directory / "vercel.json"
    config = json.loads(source.read_text(encoding="utf-8")) if source.is_file() else {}
    config["installCommand"] = "true"
    directory = project_directory / ".vercel"
    directory.mkdir(exist_ok=True)
    with tempfile.NamedTemporaryFile(
        mode="w", encoding="utf-8", suffix=".json", dir=directory, delete=False
    ) as output:
        path = Path(output.name)
        json.dump(config, output)
    try:
        yield path
    finally:
        path.unlink(missing_ok=True)

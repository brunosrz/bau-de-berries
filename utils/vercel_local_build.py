"""Configuração temporária para builds locais da Vercel com dependências instaladas."""

import json
import shutil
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
def vercel_build_cache(root):
    """Isola os arquivos locais da CLI e restaura o vínculo original ao sair."""
    root = Path(root)
    cache = root / ".vercel"
    with tempfile.TemporaryDirectory(prefix="scons-vercel-", dir=root / ".git") as backup:
        original = Path(backup) / "original"
        if cache.exists():
            cache.rename(original)
        try:
            cache.mkdir()
            yield
        finally:
            if cache.exists():
                shutil.rmtree(cache)
            if original.exists():
                original.rename(cache)


@contextmanager
def local_vercel_config(project_directory, cache_root=None):
    project_directory = Path(project_directory)
    source = project_directory / "vercel.json"
    config = json.loads(source.read_text(encoding="utf-8")) if source.is_file() else {}
    config["installCommand"] = "true"
    directory = Path(cache_root or project_directory) / ".vercel"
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


def deployment_failure_message(output):
    """Traduz a recusa por cota sem ocultar a saída original da Vercel."""
    if "api-deployments-free-per-day" in output:
        return (
            "A Vercel atingiu a cota diária de publicações do plano gratuito. "
            "Aguarde a renovação da cota ou altere o plano da equipe antes de tentar novamente. "
            "O build foi concluído, mas esta publicação não foi criada."
        )
    return None


def validate_prebuilt_sources(root):
    """Verifica os arquivos que a CLI enviará para as funções prebuilt."""
    root = Path(root).resolve()
    output = root / ".vercel" / "output"
    if not (output / "config.json").is_file():
        raise SystemExit("Saída prebuilt da Vercel ausente. Execute o build antes do deploy.")
    for config in (output / "functions").rglob(".vc-config.json"):
        data = json.loads(config.read_text(encoding="utf-8"))
        for source in data.get("filePathMap", {}).values():
            path = root / source
            if (
                Path(source).is_absolute()
                or ".." in Path(source).parts
                or not path.resolve().is_relative_to(root)
                or not path.is_file()
                or "node_modules" in Path(source).parts
            ):
                raise SystemExit(
                    f"Arquivo prebuilt inválido: {source}. "
                    "A função deve incluir arquivos reais do monorepo, sem links de node_modules."
                )

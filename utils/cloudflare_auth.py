"""Resolve a credencial Cloudflare para comandos locais sem gravá-la em disco."""

import json
import subprocess


def merge_environment(dotenv, shell, arguments):
    """Valores vazios do shell não ocultam valores preenchidos no .env."""
    overrides = {
        key: value for key, value in shell.items()
        if value.strip() or key not in dotenv
    }
    return {**dotenv, **overrides, **arguments}


def resolve_cloudflare_token(config, wrangler, root):
    """Prefere o token explícito e usa a sessão local do Wrangler como alternativa."""
    token = config.get("CLOUDFLARE_API_TOKEN", "").strip()
    if token:
        return token

    try:
        result = subprocess.run(
            [wrangler, "auth", "token", "--json"],
            cwd=root,
            env={**config, "WRANGLER_HIDE_BANNER": "true"},
            capture_output=True,
            text=True,
            check=True,
            timeout=30,
        )
        token = json.loads(result.stdout).get("token", "")
    except (OSError, ValueError, subprocess.SubprocessError):
        return ""
    return token.strip() if isinstance(token, str) else ""


def list_cloudflare_secret_names(config, wrangler, root):
    """Lista apenas nomes do Worker de produção, sem imprimir a saída da CLI."""
    try:
        result = subprocess.run(
            [wrangler, "secret", "list", "--config", "wrangler.toml"],
            cwd=root,
            env={**config, "WRANGLER_HIDE_BANNER": "true"},
            capture_output=True,
            text=True,
            check=True,
            timeout=60,
        )
        entries = json.loads(result.stdout)
        if not isinstance(entries, list) or any(
            not isinstance(entry, dict) or not isinstance(entry.get("name"), str)
            for entry in entries
        ):
            raise ValueError("Resposta inválida")
        return {entry["name"] for entry in entries}
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        raise RuntimeError("Não foi possível verificar os secrets do Worker de produção.") from error

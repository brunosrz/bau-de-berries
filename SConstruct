"""SCons workflows for the Baú de Berries site and Cloudflare API.

Local commands (from the repository root):
    scons                         show targets
    scons quality                 run the repository quality checks
    scons cloudflare-preview      build and deploy an isolated PR API
    scons cloudflare-prod         sync OAuth secrets, migrate D1 and deploy API
    scons vercel-env-sync         sync public build envs into Vercel
    scons vercel-preview          sync Preview envs, build and deploy a preview
    scons vercel-prod             sync Preview/Production envs and deploy production

SCons reads the shell environment first and fills missing values from the
ignored .env file. Secret values are passed through stdin; they are never added
to a command line, generated config, log file or repository file.
"""

import json
import os
import shutil
import subprocess
from pathlib import Path

ROOT = Path(Dir(".").abspath)
DOTENV = ROOT / ".env"

CLOUDFLARE_RUNTIME_SECRETS = (
    "GOOGLE_OAUTH_CLIENT_ID",
    "GOOGLE_OAUTH_CLIENT_SECRET",
    "GITHUB_OAUTH_CLIENT_ID",
    "GITHUB_OAUTH_CLIENT_SECRET",
)
VERCEL_BUILD_ENV = (
    "VITE_GA_MEASUREMENT_ID",
    "VITE_GOOGLE_SITE_VERIFICATION",
)


def _dotenv_values(path):
    values = {}
    if not path.is_file():
        return values
    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, value = line.split("=", 1)
        key = key.strip()
        value = value.strip()
        if value[:1] in ("'", '"') and value[-1:] == value[:1]:
            value = value[1:-1]
        if key:
            values[key] = value
    return values


DOTENV_VALUES = _dotenv_values(DOTENV)
CONFIG = {**DOTENV_VALUES, **os.environ}
PNPM = shutil.which("pnpm") or "pnpm"
VERCEL = shutil.which("vercel") or "vercel"


def _run(command, *, input_text=None, env=None):
    """Run a command without logging its input values."""
    merged_env = {**CONFIG, **(env or {})}
    print(f"\n>> {' '.join(str(part) for part in command)}")
    try:
        result = subprocess.run(
            command,
            cwd=ROOT,
            env=merged_env,
            input=input_text,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=False,
        )
    except FileNotFoundError as error:
        raise SystemExit(f"Comando não encontrado: {command[0]}") from error
    if result.returncode:
        raise SystemExit(result.returncode)


def _require(names, provider):
    missing = [name for name in names if not CONFIG.get(name, "").strip()]
    if missing:
        joined = ", ".join(missing)
        raise SystemExit(
            f"{provider}: configure {joined} no ambiente ou no .env ignorado. "
            "Não use valores de produção no .env.example."
        )


def _action_help(target, source, env):
    print(
        """
Baú de Berries — SCons

  Verificações
    scons quality                 i18n, format, lint, typecheck, build e testes Rust/Worker

  Cloudflare Workers
    scons cloudflare-preview      provisiona Worker/D1/R2 isolados para GITHUB_PR_NUMBER
    scons cloudflare-prod         sincroniza secrets OAuth, aplica migrations e publica api.baudeberries.com

  Vercel
    scons vercel-env-sync         atualiza VITE_* no Vercel (VERCEL_ENVIRONMENTS, padrão: preview,production)
    scons vercel-preview          sincroniza Preview, compila e publica uma deployment de preview
    scons vercel-prod             sincroniza Preview/Production, compila e publica produção

  Ambiente
    Valores do shell têm prioridade; valores ausentes podem vir de .env.
    VITE_API_URL é calculada pelo vite.config.ts para cada deployment.
    CLOUDFLARE_API_TOKEN, VERCEL_TOKEN e credenciais R2 de administração
    nunca são copiadas para os runtimes.
""".strip()
    )


def _action_quality(target, source, env):
    for command in (
        [PNPM, "i18n:check"],
        [PNPM, "graphql:schema:check"],
        [PNPM, "cf:build"],
        [PNPM, "cf:test:local"],
        [PNPM, "graphql:check"],
        [PNPM, "check"],
        [PNPM, "lint"],
        [PNPM, "typecheck"],
        ["cargo", "fmt", "--manifest-path", "backend/Cargo.toml", "--check"],
        ["cargo", "test", "--manifest-path", "backend/Cargo.toml", "--workspace"],
        [
            "cargo",
            "clippy",
            "--manifest-path",
            "backend/Cargo.toml",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        [PNPM, "build"],
    ):
        _run(command)


def _check_cloudflare():
    _require(("CLOUDFLARE_ACCOUNT_ID", "CLOUDFLARE_API_TOKEN"), "Cloudflare")
    _run([PNPM, "exec", "wrangler", "whoami"])


def _sync_cloudflare_secrets():
    secrets = {
        name: CONFIG[name]
        for name in CLOUDFLARE_RUNTIME_SECRETS
        if CONFIG.get(name, "").strip()
    }
    if not secrets:
        print(">> nenhum secret OAuth foi definido; os existentes serão preservados")
        return
    _run(
        [PNPM, "exec", "wrangler", "secret", "bulk", "--config", "wrangler.toml"],
        input_text=json.dumps(secrets),
    )
    print(f">> secrets OAuth enviados ao Worker: {', '.join(sorted(secrets))}")


def _action_cloudflare_secrets(target, source, env):
    _check_cloudflare()
    _sync_cloudflare_secrets()


def _action_cloudflare_prod(target, source, env):
    _check_cloudflare()
    _run([PNPM, "cf:build"])
    _run([PNPM, "cf:d1:migrate:remote"])
    _sync_cloudflare_secrets()
    _run([PNPM, "cf:deploy"])
    _run(
        [PNPM, "cf:test:remote"],
        env={"CLOUDFLARE_WORKER_URL": "https://api.baudeberries.com"},
    )


def _action_cloudflare_preview(target, source, env):
    _require(
        ("CLOUDFLARE_ACCOUNT_ID", "CLOUDFLARE_API_TOKEN", "GITHUB_PR_NUMBER"),
        "Cloudflare preview",
    )
    _run([PNPM, "cf:build"])
    _run(["node", "backend/scripts/deploy-preview.mjs"])


def _check_vercel():
    _require(("VERCEL_TOKEN", "VERCEL_ORG_ID", "VERCEL_PROJECT_ID"), "Vercel")
    if not shutil.which("vercel"):
        raise SystemExit(
            "Instale a Vercel CLI (`pnpm add --global vercel`) antes de continuar."
        )


def _link_vercel(environment):
    if not (ROOT / ".vercel" / "project.json").is_file():
        _run(
            [
                VERCEL,
                "pull",
                "--yes",
                f"--environment={environment}",
            ]
        )


def _sync_vercel_environment(environment):
    _check_vercel()
    _link_vercel(environment)
    synced = []
    for name in VERCEL_BUILD_ENV:
        value = CONFIG.get(name, "").strip()
        if not value:
            print(f">> {name} vazio; valor remoto existente preservado")
            continue
        _run(
            [
                VERCEL,
                "env",
                "add",
                name,
                f"--environment={environment}",
                "--no-sensitive",
                "--force",
                "--yes",
            ],
            input_text=value + "\n",
        )
        synced.append(name)
    print(
        f">> variáveis sincronizadas em Vercel/{environment}: {', '.join(synced) or 'nenhuma'}"
    )


def _selected_vercel_environments():
    raw = CONFIG.get("VERCEL_ENVIRONMENTS", "preview,production")
    selected = [part.strip() for part in raw.split(",") if part.strip()]
    invalid = set(selected) - {"preview", "production"}
    if not selected or invalid:
        raise SystemExit("VERCEL_ENVIRONMENTS aceita somente preview e production.")
    return selected


def _action_vercel_env_sync(target, source, env):
    environments = _selected_vercel_environments()
    for environment in environments:
        _sync_vercel_environment(environment)


def _action_vercel_preview(target, source, env):
    _check_vercel()
    if not CONFIG.get("VERCEL_GIT_PULL_REQUEST_ID", "").isdigit():
        raise SystemExit(
            "VERCEL_GIT_PULL_REQUEST_ID numérico é necessário para Preview."
        )
    _sync_vercel_environment("preview")
    _run(
        [
            VERCEL,
            "pull",
            "--yes",
            "--environment=preview",
        ]
    )
    _run([VERCEL, "build"])
    _run([VERCEL, "deploy", "--prebuilt", "--yes"])


def _action_vercel_prod(target, source, env):
    _check_vercel()
    _link_vercel("production")
    _sync_vercel_environment("preview")
    _sync_vercel_environment("production")
    _run(
        [
            VERCEL,
            "pull",
            "--yes",
            "--environment=production",
        ]
    )
    _run([VERCEL, "build", "--prod"])
    _run(
        [
            VERCEL,
            "deploy",
            "--prebuilt",
            "--prod",
            "--yes",
        ]
    )


Environment(ENV=CONFIG)
help_target = Alias("help", [], _action_help)
targets = [
    help_target,
    Alias("quality", [], _action_quality),
    Alias("cloudflare-secrets", [], _action_cloudflare_secrets),
    Alias("cloudflare-preview", [], _action_cloudflare_preview),
    Alias("cloudflare-prod", [], _action_cloudflare_prod),
    Alias("vercel-env-sync", [], _action_vercel_env_sync),
    Alias("vercel-preview", [], _action_vercel_preview),
    Alias("vercel-prod", [], _action_vercel_prod),
]
for target in targets:
    AlwaysBuild(target)
Default(help_target)

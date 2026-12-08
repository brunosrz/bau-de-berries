"""SCons workflows for the Baú de Berries site and Cloudflare API.

Local commands (from the repository root):
    scons preview                 deploy API + site to the fixed local preview ID 1212
    scons prod                    deploy API + site to production
    scons env                     sync configured variables/secrets without building or deploying code
    scons lint                    run frontend and Rust lint checks
    scons tests                   run Rust, GraphQL and local Worker tests

SCons reads the ignored .env file, then applies shell values and explicit
NAME=value arguments (highest priority). Production and local deploys are
manual; PR API previews are updated automatically by GitHub Actions.
Secret values are passed through stdin; they are never added to a command line,
generated config, log file or repository file.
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
CONFIG = {**DOTENV_VALUES, **os.environ, **ARGUMENTS}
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

  Deploy e configuração
    scons preview                 API Cloudflare + site Vercel no ID fixo 1212
    scons prod                    API Cloudflare + site Vercel em produção
    scons env                     sincroniza variáveis/secrets sem publicar código

  Qualidade
    scons lint                    lint frontend e Rust
    scons tests                   testes Rust, GraphQL e Worker local

  Ambiente
    Valores do shell têm prioridade; valores ausentes podem vir de .env.
    VITE_API_URL é calculada pelo vite.config.ts para cada deployment.
    CLOUDFLARE_API_TOKEN, VERCEL_TOKEN e credenciais R2 de administração
    nunca são copiadas para os runtimes.
""".strip()
    )


def _action_tests(target, source, env):
    for command in (
        [PNPM, "graphql:schema:check"],
        [PNPM, "cf:build"],
        [PNPM, "cf:test:local"],
        [PNPM, "graphql:check"],
        ["cargo", "test", "--manifest-path", "backend/Cargo.toml", "--workspace"],
    ):
        _run(command)


def _action_lint(target, source, env):
    for command in (
        [PNPM, "i18n:check"],
        [PNPM, "check"],
        [PNPM, "lint"],
        [PNPM, "typecheck"],
        ["cargo", "fmt", "--manifest-path", "backend/Cargo.toml", "--check"],
        ["cargo", "clippy", "--manifest-path", "backend/Cargo.toml", "--workspace", "--all-targets", "--", "-D", "warnings"],
    ):
        _run(command)


def _check_cloudflare():
    _require(("CLOUDFLARE_ACCOUNT_ID", "CLOUDFLARE_API_TOKEN"), "Cloudflare")
    _run([PNPM, "exec", "wrangler", "whoami"])


def _sync_cloudflare_secrets(worker_name=None):
    secrets = {
        name: CONFIG[name]
        for name in CLOUDFLARE_RUNTIME_SECRETS
        if CONFIG.get(name, "").strip()
    }
    if not secrets:
        print(">> nenhum secret OAuth foi definido; os existentes serão preservados")
        return
    command = [PNPM, "exec", "wrangler", "secret", "bulk"]
    if worker_name:
        command.extend(["--name", worker_name])
    else:
        command.extend(["--config", "wrangler.toml"])
    _run(command, input_text=json.dumps(secrets))
    print(f">> secrets OAuth enviados ao Worker: {', '.join(sorted(secrets))}")


def _deploy_cloudflare_prod():
    _check_cloudflare()
    _run([PNPM, "cf:build"])
    _run([PNPM, "cf:d1:migrate:remote"])
    _sync_cloudflare_secrets()
    _run([PNPM, "cf:deploy"])
    _run(
        [PNPM, "cf:test:remote"],
        env={"CLOUDFLARE_WORKER_URL": "https://api.baudeberries.com"},
    )


def _deploy_cloudflare_preview(preview_id):
    _require(("CLOUDFLARE_ACCOUNT_ID", "CLOUDFLARE_API_TOKEN"), "Cloudflare preview")
    _run([PNPM, "cf:build"])
    _run(
        ["node", "backend/scripts/deploy-preview.mjs"],
        env={"GITHUB_PR_NUMBER": preview_id},
    )
    _run(
        [
            "node",
            "--input-type=module",
            "-e",
            'const id = process.env.GITHUB_PR_NUMBER; '
            'const response = await fetch(`https://api-preview.baudeberries.com/pr-${id}/forum/posts?first=1`); '
            'if (!response.ok) throw new Error(`API preview returned ${response.status}`); '
            'const body = await response.json(); '
            'if (!Array.isArray(body.nodes) || !body.pageInfo) throw new Error("API preview response shape is invalid"); '
            'console.log(`API preview pr-${id} is responding`);',
        ],
        env={"GITHUB_PR_NUMBER": preview_id},
    )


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


def _deploy_vercel_preview(preview_id):
    _check_vercel()
    _sync_vercel_environment("preview")
    _run(
        [
            VERCEL,
            "pull",
            "--yes",
            "--environment=preview",
        ],
        env={"VERCEL_GIT_PULL_REQUEST_ID": preview_id},
    )
    _run([VERCEL, "build"], env={"VERCEL_GIT_PULL_REQUEST_ID": preview_id})
    _run(
        [VERCEL, "deploy", "--prebuilt", "--yes"],
        env={"VERCEL_GIT_PULL_REQUEST_ID": preview_id},
    )


def _action_preview(target, source, env):
    preview_id = "1212"
    _require(
        (
            "CLOUDFLARE_ACCOUNT_ID",
            "CLOUDFLARE_API_TOKEN",
            "VERCEL_TOKEN",
            "VERCEL_ORG_ID",
            "VERCEL_PROJECT_ID",
        ),
        "Preview associado",
    )
    _check_cloudflare()
    _check_vercel()
    _run([VERCEL, "whoami"])
    _deploy_cloudflare_preview(preview_id)
    _deploy_vercel_preview(preview_id)


def _deploy_vercel_prod():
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


def _action_prod(target, source, env):
    _require(
        (
            "CLOUDFLARE_ACCOUNT_ID",
            "CLOUDFLARE_API_TOKEN",
            "VERCEL_TOKEN",
            "VERCEL_ORG_ID",
            "VERCEL_PROJECT_ID",
        ),
        "Deploy de produção",
    )
    _check_cloudflare()
    _check_vercel()
    _run([VERCEL, "whoami"])
    _deploy_cloudflare_prod()
    _deploy_vercel_prod()


def _action_env(target, source, env):
    _check_cloudflare()
    _check_vercel()
    for environment in _selected_vercel_environments():
        _sync_vercel_environment(environment)
    _sync_cloudflare_secrets()
    _sync_cloudflare_secrets("bau-de-berries-api-pr-1212")


Environment(ENV=CONFIG)
help_target = Alias("help", [], _action_help)
targets = [
    help_target,
    Alias("lint", [], _action_lint),
    Alias("tests", [], _action_tests),
    Alias("preview", [], _action_preview),
    Alias("prod", [], _action_prod),
    Alias("env", [], _action_env),
]
for target in targets:
    AlwaysBuild(target)
Default(help_target)

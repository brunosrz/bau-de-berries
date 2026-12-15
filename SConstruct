"""SCons workflows for Baú de Berries apps and the Cloudflare API.

Local commands (from the repository root):
    scons preview                 deploy API + web/social apps to preview ID 1212
    scons prod                    deploy API + web/social apps to production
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
    "RESEND_API_KEY",
    "SITE_ADMIN_EMAIL",
    "ATPROTO_JWT_SECRET",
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
UV = shutil.which("uv") or "uv"


def _run(command, *, input_text=None, env=None, unset_env=(), cwd=ROOT):
    """Run a command without logging its input values."""
    merged_env = {**CONFIG, **(env or {})}
    for name in unset_env:
        merged_env.pop(name, None)
    print(f"\n>> {' '.join(str(part) for part in command)}")
    try:
        result = subprocess.run(
            command,
            cwd=cwd,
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
    scons preview                 API Cloudflare + site e rede social Vercel no ID 1212
    scons prod                    API Cloudflare + site e rede social Vercel em produção
    scons env                     sincroniza variáveis/secrets sem publicar código

  Qualidade
    scons lint                    lint frontend e Rust
    scons tests                   testes Rust, GraphQL e Worker local
    scons pitch                   gera o pitch deck editável em docs/

  Ambiente
    Valores do shell têm prioridade; valores ausentes podem vir de .env.
    VITE_API_URL é calculada pela configuração Vite de cada app.
    CLOUDFLARE_API_TOKEN, VERCEL_TOKEN e credenciais R2 de administração
    nunca são copiadas para os runtimes.
""".strip()
    )


def _action_pitch(target, source, env):
    _run(
        [
            UV,
            "run",
            "--no-project",
            "--with-requirements",
            "utils/requirements-pitch.txt",
            "python",
            "utils/generate_pitch_deck.py",
        ]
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


def _require_resend_key():
    if not (
        CONFIG.get("RESEND_SENDING_API_KEY", "").strip()
        or CONFIG.get("RESEND_API_KEY", "").strip()
    ):
        raise SystemExit(
            "Resend: configure RESEND_SENDING_API_KEY in .env or the shell."
        )


def _sync_cloudflare_secrets(worker_name=None):
    secrets = {}
    for name in CLOUDFLARE_RUNTIME_SECRETS:
        value = CONFIG.get(name, "")
        if name == "RESEND_API_KEY":
            value = CONFIG.get("RESEND_SENDING_API_KEY", "") or value
        if value.strip():
            secrets[name] = value
    if not secrets:
        print(">> nenhum secret OAuth foi definido; os existentes serão preservados")
        return
    command = [PNPM, "exec", "wrangler", "secret", "bulk"]
    if worker_name:
        command.extend(["--name", worker_name])
    else:
        command.extend(["--config", "wrangler.toml"])
    _run(command, input_text=json.dumps(secrets))
    print(f">> secrets de runtime enviados ao Worker: {', '.join(sorted(secrets))}")


def _deploy_cloudflare_prod():
    _require_resend_key()
    _require(("SITE_ADMIN_EMAIL",), "Administrador global do site")
    _require(("ATPROTO_JWT_SECRET",), "Sessões AT Protocol")
    _check_cloudflare()
    _run([PNPM, "cf:build"])
    _run([PNPM, "cf:d1:migrate:remote"])
    _sync_cloudflare_secrets()
    _run(
        ["node", "backend/scripts/bootstrap-site-admin.mjs"],
        env={"CLOUDFLARE_D1_DATABASE_NAME": "bau-de-berries-api"},
    )
    _run([PNPM, "cf:deploy"])
    _run(
        [PNPM, "cf:test:remote"],
        env={"CLOUDFLARE_WORKER_URL": "https://api.baudeberries.com"},
    )


def _deploy_cloudflare_preview(preview_id):
    _require(("CLOUDFLARE_ACCOUNT_ID", "CLOUDFLARE_API_TOKEN"), "Cloudflare preview")
    _require_resend_key()
    _require(("SITE_ADMIN_EMAIL",), "Administrador global do site")
    _require(("ATPROTO_JWT_SECRET",), "Sessões AT Protocol")
    _run([PNPM, "cf:build"])
    _run(
        ["node", "backend/scripts/deploy-preview.mjs"],
        env={
            "GITHUB_PR_NUMBER": preview_id,
            "RESEND_API_KEY": CONFIG.get("RESEND_SENDING_API_KEY", "")
            or CONFIG.get("RESEND_API_KEY", ""),
            "SITE_ADMIN_EMAIL": CONFIG.get("SITE_ADMIN_EMAIL", ""),
        },
    )
    _run(
        [
            "node",
            "--input-type=module",
            "-e",
            'const id = process.env.GITHUB_PR_NUMBER; '
            'const response = await fetch(`https://api-preview.baudeberries.com/pr-${id}/social/posts?first=1`); '
            'if (!response.ok) throw new Error(`API preview returned ${response.status}`); '
            'const body = await response.json(); '
            'if (!Array.isArray(body.nodes) || !body.pageInfo) throw new Error("API preview response shape is invalid"); '
            'console.log(`API preview pr-${id} is responding`);',
        ],
        env={"GITHUB_PR_NUMBER": preview_id},
    )


def _check_vercel():
    _require(
        ("VERCEL_ORG_ID", "VERCEL_PROJECT_ID", "VERCEL_SOCIAL_PROJECT_ID", "VERCEL_LOJA_PROJECT_ID"),
        "Vercel (site, rede social e loja)",
    )
    if not shutil.which(VERCEL):
        raise SystemExit(
            "Instale a Vercel CLI (`pnpm add --global vercel`) antes de continuar."
        )


def _run_vercel(args, *, input_text=None, env=None, cwd=ROOT):
    """Use the local Vercel CLI login, ignoring any stale API token in .env."""
    _run(
        [VERCEL, *args],
        input_text=input_text,
        env=env,
        unset_env=("VERCEL_TOKEN",),
        cwd=cwd,
    )


def _link_vercel(environment, project_id, cwd):
    linked = any(
        (cwd / ".vercel" / filename).is_file()
        for filename in ("project.json", "repo.json")
    )
    if not linked:
        _run_vercel(
            [
                "link",
                "--yes",
                "--scope",
                CONFIG["VERCEL_ORG_ID"],
                "--project",
                project_id,
            ],
            cwd=cwd,
        )


def _sync_vercel_environment(environment, project_id, cwd):
    _check_vercel()
    _link_vercel(environment, project_id, cwd)
    synced = []
    for name in VERCEL_BUILD_ENV:
        value = CONFIG.get(name, "").strip()
        if not value:
            print(f">> {name} vazio; valor remoto existente preservado")
            continue
        _run_vercel(
            [
                "env",
                "add",
                name,
                f"--environment={environment}",
                "--no-sensitive",
                "--force",
                "--yes",
            ],
            input_text=value + "\n",
            cwd=cwd,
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


def _deploy_vercel_preview(preview_id, project_id, cwd):
    _check_vercel()
    _sync_vercel_environment("preview", project_id, cwd)
    _run_vercel(
        [
            "pull",
            "--yes",
            "--environment=preview",
        ],
        env={"VERCEL_GIT_PULL_REQUEST_ID": preview_id},
        cwd=cwd,
    )
    _run_vercel(
        ["build"], env={"VERCEL_GIT_PULL_REQUEST_ID": preview_id}, cwd=cwd
    )
    _run_vercel(
        ["deploy", "--prebuilt", "--yes"],
        env={"VERCEL_GIT_PULL_REQUEST_ID": preview_id},
        cwd=cwd,
    )


def _action_preview(target, source, env):
    preview_id = "1212"
    _require(
        (
            "CLOUDFLARE_ACCOUNT_ID",
            "CLOUDFLARE_API_TOKEN",
            "VERCEL_ORG_ID",
            "VERCEL_PROJECT_ID",
            "VERCEL_SOCIAL_PROJECT_ID",
            "VERCEL_LOJA_PROJECT_ID",
        ),
        "Preview associado",
    )
    _check_cloudflare()
    _check_vercel()
    _run_vercel(["whoami"])
    _deploy_cloudflare_preview(preview_id)
    _deploy_vercel_preview(preview_id, CONFIG["VERCEL_PROJECT_ID"], ROOT)
    _deploy_vercel_preview(
        preview_id,
        CONFIG["VERCEL_SOCIAL_PROJECT_ID"],
        ROOT / "apps" / "social",
    )
    _deploy_vercel_preview(
        preview_id,
        CONFIG["VERCEL_LOJA_PROJECT_ID"],
        ROOT / "apps" / "loja",
    )


def _deploy_vercel_prod(project_id, cwd):
    _check_vercel()
    _link_vercel("production", project_id, cwd)
    _sync_vercel_environment("preview", project_id, cwd)
    _sync_vercel_environment("production", project_id, cwd)
    _run_vercel(
        [
            "pull",
            "--yes",
            "--environment=production",
        ],
        cwd=cwd,
    )
    _run_vercel(["build", "--prod"], cwd=cwd)
    _run_vercel(
        [
            "deploy",
            "--prebuilt",
            "--prod",
            "--yes",
        ],
        cwd=cwd,
    )


def _action_prod(target, source, env):
    _require(
        (
            "CLOUDFLARE_ACCOUNT_ID",
            "CLOUDFLARE_API_TOKEN",
            "VERCEL_ORG_ID",
            "VERCEL_PROJECT_ID",
            "VERCEL_SOCIAL_PROJECT_ID",
            "VERCEL_LOJA_PROJECT_ID",
        ),
        "Deploy de produção",
    )
    _check_cloudflare()
    _check_vercel()
    _run_vercel(["whoami"])
    _deploy_cloudflare_prod()
    _deploy_vercel_prod(CONFIG["VERCEL_PROJECT_ID"], ROOT)
    _deploy_vercel_prod(
        CONFIG["VERCEL_SOCIAL_PROJECT_ID"], ROOT / "apps" / "social"
    )
    _deploy_vercel_prod(
        CONFIG["VERCEL_LOJA_PROJECT_ID"], ROOT / "apps" / "loja"
    )


def _action_env(target, source, env):
    _require(("ATPROTO_JWT_SECRET",), "Sessões AT Protocol")
    _check_cloudflare()
    _check_vercel()
    for environment in _selected_vercel_environments():
        _sync_vercel_environment(
            environment, CONFIG["VERCEL_PROJECT_ID"], ROOT
        )
        _sync_vercel_environment(
            environment,
            CONFIG["VERCEL_SOCIAL_PROJECT_ID"],
            ROOT / "apps" / "social",
        )
        _sync_vercel_environment(
            environment,
            CONFIG["VERCEL_LOJA_PROJECT_ID"],
            ROOT / "apps" / "loja",
        )
    _sync_cloudflare_secrets()
    _sync_cloudflare_secrets("bau-de-berries-api-pr-1212")


Environment(ENV=CONFIG)
help_target = Alias("help", [], _action_help)
targets = [
    help_target,
    Alias("lint", [], _action_lint),
    Alias("tests", [], _action_tests),
    Alias("pitch", [], _action_pitch),
    Alias("preview", [], _action_preview),
    Alias("prod", [], _action_prod),
    Alias("env", [], _action_env),
]
for target in targets:
    AlwaysBuild(target)
Default(help_target)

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
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(Dir(".").abspath)
DOTENV = ROOT / ".env"
sys.path.insert(0, str(ROOT / "backend" / "scripts"))
sys.path.insert(0, str(ROOT / "utils"))
from cloudflare_secret_config import atproto_secret_sources, preview_worker_names
from cloudflare_auth import list_cloudflare_secret_names, merge_environment, resolve_cloudflare_token
from oauth_configuration import incomplete_oauth_pairs
from vercel_local_build import (
    deployment_failure_message, local_vercel_config, missing_build_tools, vercel_build_cache,
    validate_prebuilt_sources,
)

CLOUDFLARE_RUNTIME_SECRETS = (
    "GOOGLE_OAUTH_CLIENT_ID",
    "GOOGLE_OAUTH_CLIENT_SECRET",
    "GITHUB_OAUTH_CLIENT_ID",
    "GITHUB_OAUTH_CLIENT_SECRET",
    "RESEND_API_KEY",
    "SITE_ADMIN_EMAIL",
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
CONFIG = merge_environment(DOTENV_VALUES, os.environ, ARGUMENTS)
PNPM = shutil.which("pnpm") or "pnpm"
LOCAL_WRANGLER = ROOT / "node_modules" / ".bin" / "wrangler"
WRANGLER = str(LOCAL_WRANGLER) if LOCAL_WRANGLER.is_file() else (shutil.which("wrangler") or "wrangler")
VERCEL = shutil.which("vercel") or "vercel"
UV = shutil.which("uv") or "uv"


def _run(command, *, input_text=None, env=None, unset_env=(), cwd=ROOT, vercel_deploy=False):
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
            stdout=subprocess.PIPE if vercel_deploy else None,
            stderr=subprocess.STDOUT if vercel_deploy else None,
        )
    except FileNotFoundError as error:
        raise SystemExit(f"Comando não encontrado: {command[0]}") from error
    if vercel_deploy:
        print(result.stdout or "", end="", flush=True)
        if result.returncode and (message := deployment_failure_message(result.stdout or "")):
            raise SystemExit(message)
    if result.returncode:
        raise SystemExit(result.returncode)


def _require(names, provider):
    if "CLOUDFLARE_API_TOKEN" in names and not CONFIG.get("CLOUDFLARE_API_TOKEN", "").strip():
        token = resolve_cloudflare_token(CONFIG, WRANGLER, ROOT)
        if token:
            CONFIG["CLOUDFLARE_API_TOKEN"] = token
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
        ["python3", "-m", "unittest", "discover", "-s", "utils", "-p", "test_cloudflare_auth.py"],
        ["python3", "-m", "unittest", "discover", "-s", "utils", "-p", "test_vercel_local_build.py"],
        ["python3", "-m", "unittest", "discover", "-s", "backend/scripts", "-p", "test_cloudflare_secret_config.py"],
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
    _run([WRANGLER, "whoami"])


def _require_resend_key(remote_names=()):
    if not (
        CONFIG.get("RESEND_SENDING_API_KEY", "").strip()
        or CONFIG.get("RESEND_API_KEY", "").strip()
        or "RESEND_API_KEY" in remote_names
    ):
        raise SystemExit(
            "Resend: configure RESEND_SENDING_API_KEY in .env or the shell."
        )


def _sync_cloudflare_secrets(worker_name=None):
    if incomplete := incomplete_oauth_pairs(CONFIG):
        raise SystemExit(
            "Configure o ID e o segredo OAuth juntos para: " + ", ".join(incomplete)
        )
    secrets = {}
    for name in CLOUDFLARE_RUNTIME_SECRETS:
        value = CONFIG.get(name, "")
        if name == "RESEND_API_KEY":
            value = CONFIG.get("RESEND_SENDING_API_KEY", "") or value
        if value.strip():
            secrets[name] = value
    for name, source in atproto_secret_sources(worker_name).items():
        if CONFIG.get(source, "").strip():
            secrets[name] = CONFIG[source]
    if not secrets:
        print(">> nenhum secret OAuth foi definido; os existentes serão preservados")
        return
    command = [WRANGLER, "secret", "bulk"]
    if worker_name:
        command.extend(["--name", worker_name])
    else:
        command.extend(["--config", "wrangler.toml"])
    _run(command, input_text=json.dumps(secrets))
    print(f">> secrets de runtime enviados ao Worker: {', '.join(sorted(secrets))}")


def _require_atproto_keys(*names, remote_names=()):
    local_names = [name for name in names if CONFIG.get(name, "").strip()]
    _require(
        [name for name in names if name not in remote_names],
        "Sessões e identidade AT Protocol",
    )
    for name in local_names:
        if len(CONFIG[name].encode("utf-8")) < 32:
            raise SystemExit(f"{name} precisa conter pelo menos 32 bytes.")
    if len({CONFIG[name] for name in local_names}) != len(local_names):
        raise SystemExit("As chaves AT Protocol de sessão, repositório, produção e preview devem ser distintas.")


def _existing_cloudflare_preview_workers():
    """List only this project's existing PR Workers without exposing secrets."""
    try:
        prs = subprocess.run(
            ["gh", "pr", "list", "--state", "open", "--limit", "1000", "--json", "number"],
            cwd=ROOT, capture_output=True, text=True, check=True,
        )
        open_ids = {int(pr["number"]) for pr in json.loads(prs.stdout)} | {1212}
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        raise SystemExit("Não foi possível listar os PRs abertos com gh.") from error
    _require(("CLOUDFLARE_ACCOUNT_ID", "CLOUDFLARE_API_TOKEN"), "Cloudflare")
    account = CONFIG["CLOUDFLARE_ACCOUNT_ID"]
    token = CONFIG["CLOUDFLARE_API_TOKEN"]
    workers = []
    page = 1
    while True:
        request = urllib.request.Request(
            f"https://api.cloudflare.com/client/v4/accounts/{account}/workers/workers?page={page}&per_page=100",
            headers={"Authorization": f"Bearer {token}"},
        )
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                result = json.load(response)
        except (OSError, ValueError, urllib.error.URLError) as error:
            raise SystemExit("Não foi possível listar os Workers de preview na Cloudflare.") from error
        if not result.get("success") or not isinstance(result.get("result"), list):
            raise SystemExit("Resposta inválida ao listar os Workers da Cloudflare.")
        workers.extend(result["result"])
        total_pages = result.get("result_info", {}).get("total_pages")
        if (total_pages is not None and page >= total_pages) or (
            total_pages is None and len(result["result"]) < 100
        ):
            break
        page += 1
    return preview_worker_names(workers, open_ids)


def _deploy_cloudflare_prod():
    try:
        remote_names = list_cloudflare_secret_names(CONFIG, WRANGLER, ROOT)
    except RuntimeError as error:
        raise SystemExit(str(error)) from error
    _require_resend_key(remote_names)
    _require(("SITE_ADMIN_EMAIL",), "Administrador global do site")
    _require_atproto_keys(
        "ATPROTO_JWT_SECRET", "ATPROTO_REPO_SIGNING_SECRET", remote_names=remote_names
    )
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
    _require_atproto_keys("ATPROTO_PREVIEW_JWT_SECRET", "ATPROTO_PREVIEW_REPO_SIGNING_SECRET")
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
    _sync_cloudflare_secrets(f"bau-de-berries-api-pr-{preview_id}")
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
        vercel_deploy=bool(args and args[0] == "deploy"),
    )


def _run_vercel_project(args, project_id, *, env=None, input_text=None):
    """A CLI parte sempre da raiz do monorepo e seleciona o projeto pelo ID."""
    _run_vercel(
        args,
        input_text=input_text,
        env={
            **(env or {}),
            "VERCEL_ORG_ID": CONFIG["VERCEL_ORG_ID"],
            "VERCEL_PROJECT_ID": project_id,
        },
        cwd=ROOT,
    )


def _sync_vercel_environment(environment, project_id):
    _check_vercel()
    synced = []
    for name in VERCEL_BUILD_ENV:
        value = CONFIG.get(name, "").strip()
        if not value:
            print(f">> {name} vazio; valor remoto existente preservado")
            continue
        _run_vercel_project(
            [
                "env",
                "add",
                name,
                f"--environment={environment}",
                "--no-sensitive",
                "--force",
                "--yes",
            ],
            project_id,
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


def _build_vercel(project_id, config, *, production=False, env=None):
    args = ["build", "--local-config", str(config)]
    if production:
        args.append("--prod")
    _run_vercel_project(args, project_id, env=env)
    validate_prebuilt_sources(ROOT)


def _check_local_build_tools():
    missing = missing_build_tools(ROOT)
    if missing:
        raise SystemExit(
            "Dependências locais incompletas: " + ", ".join(missing)
            + ". Execute pnpm install --frozen-lockfile antes do deploy."
        )


def _deploy_vercel_preview(preview_id, project_id, cwd):
    _check_vercel()
    preview_env = {"VERCEL_GIT_PULL_REQUEST_ID": preview_id}
    with vercel_build_cache(ROOT):
        _sync_vercel_environment("preview", project_id)
        _run_vercel_project(["pull", "--yes", "--environment=preview"], project_id, env=preview_env)
        with local_vercel_config(cwd, cache_root=ROOT) as config:
            _build_vercel(project_id, config, env=preview_env)
            _run_vercel_project(
                ["deploy", "--prebuilt", "--yes", "--local-config", str(config)],
                project_id, env=preview_env,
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
    _check_local_build_tools()
    _run_vercel(["whoami"])
    _deploy_cloudflare_preview(preview_id)
    _deploy_vercel_preview(preview_id, CONFIG["VERCEL_PROJECT_ID"], ROOT / "apps" / "web")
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
    with vercel_build_cache(ROOT):
        _sync_vercel_environment("preview", project_id)
        _sync_vercel_environment("production", project_id)
        _run_vercel_project(["pull", "--yes", "--environment=production"], project_id)
        with local_vercel_config(cwd, cache_root=ROOT) as config:
            _build_vercel(project_id, config, production=True)
            _run_vercel_project(
                ["deploy", "--prebuilt", "--prod", "--yes", "--local-config", str(config)],
                project_id,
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
    _check_local_build_tools()
    _run_vercel(["whoami"])
    _deploy_cloudflare_prod()
    _deploy_vercel_prod(CONFIG["VERCEL_PROJECT_ID"], ROOT / "apps" / "web")
    _deploy_vercel_prod(
        CONFIG["VERCEL_SOCIAL_PROJECT_ID"], ROOT / "apps" / "social"
    )
    _deploy_vercel_prod(
        CONFIG["VERCEL_LOJA_PROJECT_ID"], ROOT / "apps" / "loja"
    )


def _action_env(target, source, env):
    _require_atproto_keys(
        "ATPROTO_JWT_SECRET", "ATPROTO_PREVIEW_JWT_SECRET",
        "ATPROTO_REPO_SIGNING_SECRET", "ATPROTO_PREVIEW_REPO_SIGNING_SECRET"
    )
    _check_cloudflare()
    _check_vercel()
    preview_workers = _existing_cloudflare_preview_workers()
    for environment in _selected_vercel_environments():
        for project_id in (
            CONFIG["VERCEL_PROJECT_ID"],
            CONFIG["VERCEL_SOCIAL_PROJECT_ID"],
            CONFIG["VERCEL_LOJA_PROJECT_ID"],
        ):
            _sync_vercel_environment(environment, project_id)
    _sync_cloudflare_secrets()
    for worker_name in preview_workers:
        _sync_cloudflare_secrets(worker_name)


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

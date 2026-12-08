# Deploy e variáveis de ambiente

O `SConstruct` oferece alvos locais para os mesmos caminhos de deploy do CI:

- `scons cloudflare-preview` cria ou reutiliza Worker, D1 e R2 exclusivos para `GITHUB_PR_NUMBER`, em `api-preview.baudeberries.com/pr-<n>`.
- `scons cloudflare-prod` aplica migrations, sincroniza secrets OAuth configurados e publica a API em `api.baudeberries.com`.
- `scons vercel-preview` sincroniza as variáveis de build no ambiente Preview, compila e publica um preview.
- `scons vercel-prod` sincroniza os ambientes Preview e Production e publica em produção.
- `scons vercel-env-sync` sincroniza sem publicar. `VERCEL_ENVIRONMENTS` aceita `preview`, `production` ou ambos, separados por vírgula.

Instale SCons e as ferramentas do projeto (`pnpm`, Rust/`worker-build`, Wrangler e Vercel CLI). Para execução local, o SCons combina as variáveis do shell com o `.env` ignorado pelo Git; o shell tem prioridade. No GitHub Actions, o workflow injeta os secrets diretamente no processo do SCons.

## Destino das variáveis

| Variável                                                                                                       | Destino                                  | Motivo                                                                                                                                                                             |
| -------------------------------------------------------------------------------------------------------------- | ---------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `GOOGLE_OAUTH_CLIENT_ID`, `GOOGLE_OAUTH_CLIENT_SECRET`, `GITHUB_OAUTH_CLIENT_ID`, `GITHUB_OAUTH_CLIENT_SECRET` | Secrets do Worker Cloudflare             | Credenciais usadas pelo backend Rust. Só valores não vazios são enviados; valores remotos existentes são preservados quando uma chave não está configurada no GitHub ou no `.env`. |
| `VITE_GA_MEASUREMENT_ID`, `VITE_GOOGLE_SITE_VERIFICATION`                                                      | Ambientes Preview e Production da Vercel | São variáveis de build do site. A escolha afirmativa de consentimento continua obrigatória antes de carregar o GA4.                                                                |
| `VITE_API_URL`                                                                                                 | Calculada pelo `vite.config.ts`          | Preview Vercel usa `api-preview.baudeberries.com/pr-<id>` e Production usa `api.baudeberries.com`. Não cadastre um valor estático no painel Vercel.                                |
| `CLOUDFLARE_API_TOKEN`, `VERCEL_TOKEN`, IDs de conta/projeto                                                   | Somente CI ou ferramenta de deploy       | São credenciais administrativas; nunca são instaladas nos runtimes dos Workers ou do site.                                                                                         |
| `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`                                                                     | Não enviados ao Worker                   | O backend usa o binding nativo `OBJECTS`; não precisa de credenciais S3 no runtime.                                                                                                |

O workflow de PR atualiza o ambiente Preview da Vercel e publica uma deployment do site; também publica a API Cloudflare no mesmo ID. Em `main`, os jobs atualizam os ambientes da Vercel e publicam a API principal. Depois de alterar uma variável da Vercel, é necessário gerar um deployment novo para ela ser aplicada.

Tokens de OAuth precisam ser configurados nos GitHub Actions Secrets correspondentes. A criação de credenciais de provedor e o cadastro de URIs de callback continuam sendo feitos no Google Cloud Console e no GitHub OAuth Apps; não coloque valores no repositório.

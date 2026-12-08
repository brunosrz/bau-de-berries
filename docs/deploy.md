# Deploy e variáveis de ambiente

O `SConstruct` oferece alvos locais para publicar manualmente. O GitHub Actions executa qualidade em todos os PRs, sem sincronizar ambientes nem fazer deploy.

- `scons cloudflare-preview PREVIEW_ID=123` cria ou reutiliza Worker, D1 e R2 exclusivos para o ID, em `api-preview.baudeberries.com/pr-<n>`.
- `scons cloudflare-prod` aplica migrations, sincroniza secrets OAuth configurados e publica a API em `api.baudeberries.com`.
- `scons vercel-preview PREVIEW_ID=123` sincroniza as variáveis de build no ambiente Preview, compila e publica um preview.
- `scons vercel-prod` sincroniza os ambientes Preview e Production e publica em produção.
- `scons vercel-env-sync` sincroniza sem publicar. `VERCEL_ENVIRONMENTS` aceita `preview`, `production` ou ambos, separados por vírgula.
- `scons preview PREVIEW_ID=123` publica a API e o site com o mesmo ID, conectando o site ao endpoint `api-preview.baudeberries.com/pr-123`.

Instale SCons e as ferramentas do projeto (`pnpm`, Rust/`worker-build`, Wrangler e Vercel CLI). O SCons combina as variáveis do shell, os argumentos `NOME=valor` e o `.env` ignorado pelo Git; argumentos e shell têm prioridade. Os deploys iniciados pelo SCons e a sincronização das variáveis são manuais. Uma integração nativa da Vercel com GitHub pode continuar criando previews independentemente do GitHub Actions.

## Destino das variáveis

| Variável                                                                                                       | Destino                                  | Motivo                                                                                                                                                           |
| -------------------------------------------------------------------------------------------------------------- | ---------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `GOOGLE_OAUTH_CLIENT_ID`, `GOOGLE_OAUTH_CLIENT_SECRET`, `GITHUB_OAUTH_CLIENT_ID`, `GITHUB_OAUTH_CLIENT_SECRET` | Secrets do Worker Cloudflare             | Credenciais usadas pelo backend Rust. Só valores não vazios do `.env` ou shell são enviados; valores já configurados são preservados quando ausentes localmente. |
| `VITE_GA_MEASUREMENT_ID`, `VITE_GOOGLE_SITE_VERIFICATION`                                                      | Ambientes Preview e Production da Vercel | São variáveis de build do site. A escolha afirmativa de consentimento continua obrigatória antes de carregar o GA4.                                              |
| `VITE_API_URL`                                                                                                 | Calculada pelo `vite.config.ts`          | Preview Vercel usa `api-preview.baudeberries.com/pr-<id>` e Production usa `api.baudeberries.com`. Não cadastre um valor estático no painel Vercel.              |
| `CLOUDFLARE_API_TOKEN`, `VERCEL_TOKEN`, IDs de conta/projeto                                                   | SCons local via `.env` ou shell          | São credenciais administrativas; não são enviadas ao GitHub Actions nem instaladas nos runtimes dos Workers ou do site.                                          |
| `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`                                                                     | Não enviados ao Worker                   | O backend usa o binding nativo `OBJECTS`; não precisa de credenciais S3 no runtime.                                                                              |

O GitHub Actions roda verificações em PRs direcionados a qualquer branch e em pushes para `main`/`master`. Não recebe credenciais de deploy. Para previews associados via SCons, informe o mesmo ID em `scons preview PREVIEW_ID=<n>`; deploy de produção é iniciado separadamente com `scons cloudflare-prod` e `scons vercel-prod`. Depois de alterar uma variável da Vercel, gere um deployment novo para aplicá-la.

Credenciais OAuth ficam no `.env` local do operador e são enviadas ao Worker apenas pelo alvo manual `scons cloudflare-prod` (ou ficam no Cloudflare já configuradas). A criação de credenciais de provedor e o cadastro de URIs de callback continuam sendo feitos no Google Cloud Console e no GitHub OAuth Apps; não coloque valores no repositório.

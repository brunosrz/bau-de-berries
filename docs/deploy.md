# Deploy e variáveis de ambiente

Os comandos públicos de deploy ficam consolidados no `SConstruct`:

- `scons preview` publica/atualiza a API Cloudflare e o site Vercel com o ID local fixo `1212`. Cada execução reutiliza `pr-1212` e substitui a publicação anterior desse mesmo preview.
- `scons prod` sincroniza as configurações necessárias, aplica migrations e publica API e site de produção.
- `scons env` sincroniza variáveis de build da Vercel e secrets configurados do Worker Cloudflare; não compila nem publica o código do site ou da API. A Cloudflare aplica secrets como configuração/versionamento do Worker.
- `scons lint` roda lint, formatação, typecheck e validação de traduções.
- `scons tests` roda testes Rust, geração/verificação GraphQL e testes locais do Worker.

Instale SCons e as ferramentas (`pnpm`, Rust/`worker-build`, Wrangler e Vercel CLI). O SCons combina `.env` ignorado pelo Git, ambiente do shell e argumentos `NOME=valor`, com precedência para shell e argumentos.

## Preview automático por PR

O GitHub Actions publica somente a API Cloudflare em PRs internos, depois da qualidade. O número da PR é o ID estável: todo commit atualiza o mesmo Worker, D1, bucket e rota `https://api-preview.baudeberries.com/pr-<n>`. A concorrência é serializada por PR, evitando duas atualizações simultâneas do mesmo preview. PRs de forks não recebem credenciais.

A integração Git nativa da Vercel cria o preview do site. O `vite.config.ts` lê `VERCEL_GIT_PULL_REQUEST_ID` e aponta o frontend para a rota Cloudflare com o mesmo número. Vercel fornece essa variável de sistema em builds de preview; não é necessário sincronizar envs pela Actions.

Cadastre `CLOUDFLARE_ACCOUNT_ID`, `CLOUDFLARE_API_TOKEN` e a chave de envio restrita do Resend como GitHub Actions Secrets (`RESEND_API_KEY`) para habilitar o deploy de API preview e o envio de confirmações. O token Cloudflare deve ter escopo mínimo para provisionar/atualizar Worker, D1, R2, DNS e rota. A chave Resend fica isolada no job confiável de deploy; o job que compila o código da PR não recebe secrets. Para deploys manuais, configure `RESEND_SENDING_API_KEY` no `.env` e use `scons env` ou `scons preview`/`scons prod`.

## Destino das variáveis

| Variável                                                                                                       | Destino                                                                                                          | Motivo                                                                                                                                                                                                                                 |
| -------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `GOOGLE_OAUTH_CLIENT_ID`, `GOOGLE_OAUTH_CLIENT_SECRET`, `GITHUB_OAUTH_CLIENT_ID`, `GITHUB_OAUTH_CLIENT_SECRET` | Secrets dos Workers Cloudflare por `scons env`                                                                   | Credenciais do backend Rust; nunca ficam no bundle do site.                                                                                                                                                                            |
| `RESEND_SENDING_API_KEY`                                                                                       | Secret `RESEND_API_KEY` dos Workers por `scons env`; GitHub Actions Secret `RESEND_API_KEY` para previews por PR | Chave restrita a envio e ao domínio do projeto; usada somente pelo backend Rust e pelo job confiável de deploy.                                                                                                                        |
| `VITE_GA_MEASUREMENT_ID`, `VITE_GOOGLE_SITE_VERIFICATION`                                                      | Ambientes Preview e Production da Vercel por `scons env`                                                         | Configuração de build pública. GA4 só carrega após consentimento específico.                                                                                                                                                           |
| `VITE_API_URL`                                                                                                 | Calculada pelo `vite.config.ts`                                                                                  | Preview usa `api-preview.baudeberries.com/pr-<id>`; produção usa `api.baudeberries.com`.                                                                                                                                               |
| `CLOUDFLARE_API_TOKEN`, IDs de conta/projeto                                                                   | `.env` local ignorado ou shell                                                                                   | Credenciais administrativas. SCons usa `vercel login` para a sessão Vercel local e os IDs do projeto; não precisa de `VERCEL_TOKEN`. O token Cloudflare também é necessário no GitHub Actions para o deploy automático de API preview. |
| `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`                                                                     | Não enviados ao Worker                                                                                           | O backend acessa R2 pelo binding nativo `OBJECTS`.                                                                                                                                                                                     |

OAuth fica disponível nos previews quando as credenciais forem sincronizadas aos respectivos Workers e os provedores tiverem callbacks cadastrados para o domínio de preview. Atualize o inventário e o aviso de privacidade antes de habilitar novas finalidades ou fornecedores.

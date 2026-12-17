# Baú de Berries Social

Aplicação web da comunidade em [social.baudeberries.com](https://social.baudeberries.com/).

## Desenvolvimento

Na raiz do monorepo, execute `pnpm dev` para iniciar os aplicativos e a API. Para iniciar apenas o Social, use `pnpm --filter @baudeberries/social dev`. A aplicação fica em http://localhost:5174.

## Arquitetura

- `web/` contém a interface web e o transporte GraphQL.
- `packages/api-client/src/graphql/social/` contém os documentos GraphQL compartilhados.
- `packages/types` gera os tipos a partir do schema Rust.
- `packages/i18n` contém as mensagens em português e inglês, compiladas pelo Paraglide.
- `public/banners/` contém os banners localizados. Para regenerá-los, execute `pnpm --filter @baudeberries/social banners:generate` com `rsvg-convert` instalado.
- `api/render.mjs` gera metadados públicos para perfis e publicações na Vercel.

A sessão pertence ao Baú de Berries. O Social redireciona ao login central quando necessário e utiliza o cookie da API para operações autenticadas. O ambiente de preview seleciona a API vinculada ao número do PR.

## Verificação

Execute `pnpm --filter @baudeberries/social typecheck`, `test`, `lint` e `build` pelo mesmo filtro. A compilação gera páginas estáticas, robots e cartões sociais. O índice de sitemap consulta as publicações públicas na API e distribui os links em páginas. Perfis e publicações recebem metadados na função da Vercel.

Para testar a interface no Firefox com a API Rust, D1 e R2 locais isolados, execute
`pnpm --filter @baudeberries/social test:e2e`. É necessário ter Firefox, Node com
WebSocket global e `worker-build` instalados. A variável `FIREFOX_BIN` permite
indicar outro executável do Firefox. O teste compila o Worker, usa contas de teste
locais e encerra os processos e remove os dados temporários ao terminar.

O GA4 usa `VITE_GA_MEASUREMENT_ID` do ambiente compartilhado. A medição só é carregada após consentimento no centro de privacidade.

## Código importado

Os arquivos em `src/` e `modules/` incluem a base original importada para referência durante a adaptação. A interface web ativa entra por `web/main.tsx`. Consulte [NOTICE.md](./NOTICE.md), [ASSETS.md](./ASSETS.md) e [LICENSE](./LICENSE) para as licenças e atribuições de terceiros.

# Baú de Berries Social

Rede social pública do ecossistema Baú de Berries. A versão web é publicada em
[ social.baudeberries.com ](https://social.baudeberries.com/) e o aplicativo
nativo usa React Native e Expo. A identidade e a sessão pertencem ao Baú,
compartilhadas com o site e a loja.

## Desenvolvimento

Na raiz, execute `pnpm install --frozen-lockfile` e `pnpm dev`. O Turbo inicia a
API Rust/Worker e a web Social em http://localhost:5174.

Para executar o aplicativo nativo, inicie o Expo a partir de `apps/social` com
`pnpm exec expo start`. Configure `EXPO_PUBLIC_API_URL` com o endereço da API
acessível pelo dispositivo. No emulador Android, o host da máquina costuma ser
`10.0.2.2`. OAuth e links de confirmação usam o esquema
`baudeberries-social`; é necessário um development build para testar esse
esquema em um dispositivo.

## Arquitetura

- `web/` contém a interface web e o transporte GraphQL.
- `native/` contém a interface React Native, o transporte GraphQL e a renderização
  segura de imagens, links e vídeos. `index.ts` registra a entrada Expo.
- `app.json`, `metro.config.cjs` e `babel.config.cjs` definem o aplicativo nativo.
- `packages/api-client/src/graphql/social/` é a fonte das operações GraphQL dos
  dois clientes. Execute `pnpm --filter @baudeberries/social native:generate` após
  alterar operações. O CI verifica o arquivo gerado.
- `packages/types` contém os tipos gerados do schema Rust. `packages/i18n`
  compartilha as mensagens em português e inglês pelo Paraglide.
- `public/banners/` contém os banners localizados. `api/render.mjs` e
  `api/sitemap.mjs` fornecem metadados e sitemap para a web.

A sessão usa a API central. O fluxo OAuth nativo recebe um código de uso único
e o troca por sessão e token CSRF. O registro exige confirmação de idade,
aceite dos termos e confirmação do e-mail. As operações autenticadas passam
pela autorização do backend.

## Verificações e distribuição

- `pnpm --filter @baudeberries/social typecheck` valida web e nativo.
- `pnpm --filter @baudeberries/social native:check` valida Expo, Metro, tipos e
  operações geradas. O hook de pre-commit executa essa verificação nas alterações
  relevantes.
- `pnpm --filter @baudeberries/social native:bundle` exporta os bundles JavaScript
  Android e iOS. A assinatura e a distribuição nas lojas exigem credenciais e
  builds nativos específicos de cada plataforma.
- `pnpm --filter @baudeberries/social build` produz a web e os artefatos de SEO.
- `pnpm --filter @baudeberries/social test:e2e` executa os testes locais com
  Firefox, Node com WebSocket global e `worker-build` instalados. O teste usa
  D1 e R2 locais isolados e encerra os processos ao terminar.

O GitHub Actions valida os bundles nativos e gera o artefato web. A integração
Git da Vercel publica o projeto Social com raiz `apps/social`, previews de PR e
produção na branch principal. A API dos previews é vinculada ao PR. O GA4 usa
`VITE_GA_MEASUREMENT_ID` e só é carregado após consentimento.

## Código de origem

A base importada e os avisos de terceiros permanecem disponíveis em `src/`,
`modules/` e nos arquivos `legacy-*`. Consulte [NOTICE.md](./NOTICE.md),
[ASSETS.md](./ASSETS.md) e [LICENSE](./LICENSE) para as licenças e atribuições.

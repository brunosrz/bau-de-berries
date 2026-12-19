# Baú de Berries Social

Rede social do Baú de Berries. A interface React Native/Expo está em
`src/`. O Metro gera a versão web e os bundles nativos. A identidade e a sessão
são compartilhadas com o site e a loja pela API Rust.

## Desenvolvimento

Na raiz, execute `pnpm install --frozen-lockfile` e `pnpm dev`. O Turbo inicia
a API local e os aplicativos web. Para o Social, abra
[http://localhost:5174](http://localhost:5174/).

Para executar o aplicativo nativo, use `pnpm --filter @baudeberries/social native:dev`.
Configure `EXPO_PUBLIC_API_URL` com o endereço da API acessível pelo dispositivo.
O emulador Android costuma acessar o host por `10.0.2.2`. A autenticação nativa
usa o esquema `baudeberries-social` e requer um development build para testar
os links de retorno.

## Arquitetura

- `src/` contém a interface original adaptada, os componentes e os fluxos.
- `src/lib/baudeberries.ts` concentra o transporte GraphQL e o envio de mídia.
  `src/lib/social-views.ts` converte respostas em modelos usados pela interface.
- `packages/api-client/src/graphql/social/` contém as operações. Execute
  `pnpm --filter @baudeberries/social native:generate` após alterá-las e
  `pnpm graphql:generate` após mudar o schema.
- `packages/i18n/lingui/locales/` reúne os catálogos da interface Social no
  pacote compartilhado. O Paraglide usa as mensagens de
  `packages/i18n/messages/` para os recursos comuns do ecossistema.
- `scripts/build-social-web.mjs` exporta a web com Metro e gera os artefatos
  de SEO. `api/` fornece os endpoints de sitemap e metadados.

A sessão usa a API central. O aplicativo nativo recebe um código de uso único
e o troca por uma sessão. Operações autenticadas exigem autorização e CSRF
na API. Imagens enviadas ficam privadas até serem associadas a conteúdo
publicado ou ao perfil.

## Verificações e distribuição

- `pnpm --filter @baudeberries/social typecheck` verifica os tipos para web,
  Android e iOS.
- `pnpm --filter @baudeberries/social native:check` valida Expo, Metro e as
  operações geradas.
- `pnpm --filter @baudeberries/social test` executa testes de contratos,
  traduções, mídia e sitemap.
- `pnpm --filter @baudeberries/social test:e2e` exige Firefox e
  `worker-build` instalados. O teste cria recursos locais isolados e encerra
  seus processos ao terminar.
- `pnpm --filter @baudeberries/social build` gera a web em `dist/`.
- `pnpm --filter @baudeberries/social native:bundle` exporta os bundles
  JavaScript Android e iOS. A distribuição nas lojas exige assinatura própria.

O projeto Vercel publica a web em [social.baudeberries.com](https://social.baudeberries.com/).
O build de preview seleciona a API correspondente ao PR. O GA4 opcional usa
`EXPO_PUBLIC_GA_MEASUREMENT_ID` ou `VITE_GA_MEASUREMENT_ID` no build e só é
carregado após consentimento.

## Licenças

Consulte [NOTICE.md](./NOTICE.md), [ASSETS.md](./ASSETS.md) e
[LICENSE](./LICENSE) para as licenças e atribuições do código e dos recursos.

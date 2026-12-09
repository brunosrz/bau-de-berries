# Monorepo web

O repositório usa pnpm workspaces para agrupar aplicações e pacotes compartilhados, com Turborepo para coordenar build, lint, typecheck, formatação e testes.

## Estrutura

- `apps/web`: site atual inteiro. O fórum continua dentro dele nesta etapa.
- `packages/types`: contratos TypeScript gerados usando o schema GraphQL publicado pela API Rust.
- `packages/ui`: componentes React reutilizáveis, com primitivas Radix e utilitários Tailwind.
- `packages/i18n`: projeto Paraglide e fontes de tradução pt/en compartilhados.
- `backend`: API Rust, schema GraphQL e migrations D1; segue como serviço comum.

## Comandos

Execute na raiz:

```bash
pnpm install
pnpm dev
pnpm check
pnpm lint
pnpm typecheck
pnpm test:frontend
pnpm build
```

Para executar uma tarefa diretamente em um pacote, use `pnpm --filter @baudeberries/web <comando>`, `pnpm --filter @baudeberries/types <comando>` ou o nome do workspace desejado. A geração de traduções acontece no app consumidor, enquanto a fonte comum permanece em `packages/i18n`.

O root mantém SCons, Wrangler, os workflows e as ferramentas da API. `scons preview`, `scons prod`, `scons env`, `scons lint` e `scons tests` continuam sendo os comandos de operação. A integração Git da Vercel executa o build configurado em `vercel.json`, com saída em `apps/web/.vercel/output`; o build usa as variáveis do ID do PR para selecionar a API correspondente.

## Migração em etapas

Este PR estabelece a estrutura sem extrair o fórum. A futura etapa do app social poderá mover `/forum` para `apps/forum` e compartilhar contratos, UI e traduções sem duplicar a API Rust ou o conteúdo de idioma.

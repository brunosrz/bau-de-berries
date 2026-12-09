# Monorepo web

O repositório usa pnpm workspaces para aplicações e pacotes compartilhados, com Turborepo coordenando build, lint, typecheck, formatação e testes.

## Estrutura

- `apps/web`: site institucional e painel da conta.
- `apps/forum`: rede social pública, publicada em `forum.baudeberries.com`.
- `apps/loja`: app reservado para a próxima etapa de extração da loja.
- `packages/api-client`: cliente GraphQL/REST comum aos apps web e fórum.
- `packages/types`: contratos TypeScript gerados a partir do schema GraphQL da API Rust.
- `packages/ui`: componentes React com Radix e Tailwind.
- `packages/i18n`: fontes Paraglide e traduções pt/en compartilhadas.
- `backend`: API Rust, schema GraphQL e migrations D1 compartilhados.

## Comandos

Na raiz, `pnpm dev` inicia o site e `pnpm dev:forum` inicia o fórum. `pnpm build`, `pnpm check`, `pnpm lint`, `pnpm typecheck` e `pnpm test:frontend` operam em todos os workspaces. Cada app gera localmente seus artefatos Paraglide a partir de `packages/i18n`; os arquivos gerados não são versionados.

## Vercel e preview

Configure dois projetos Vercel ligados ao mesmo repositório: o site usa Root Directory `/`, e o fórum usa `apps/forum` com o nome `bau-de-berries-forum`. O root `vercel.json` prepara o Build Output do site; `apps/forum/vercel.json` configura o Build Output independente do fórum. Configure no `.env` local o ID do projeto do site (`VERCEL_PROJECT_ID`) e do fórum (`VERCEL_FORUM_PROJECT_ID`).

`SCons` publica os dois apps e a API no mesmo comando. Em previews, ambos recebem o mesmo ID numérico e chamam `api-preview.baudeberries.com/pr-<id>`; commits seguintes reutilizam o Worker, o D1 e o R2 existentes. Em produção, o fórum usa `forum.baudeberries.com` e ambos os apps chamam `api.baudeberries.com`.

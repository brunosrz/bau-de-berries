# Monorepo web

O repositório usa pnpm workspaces para aplicações e pacotes compartilhados, com Turborepo coordenando build, lint, typecheck, formatação e testes.

## Estrutura

- `apps/web`: site institucional e painel da conta.
- `apps/social`: rede social pública, publicada em `social.baudeberries.com`.
- `apps/loja`: app independente publicado em `loja.baudeberries.com`.
- `apps/mobile`: app Android/iOS local com CapacitorJS, integrado à API compartilhada.
- `packages/api-client`: cliente GraphQL/REST comum aos apps web e rede social.
- `packages/types`: contratos TypeScript gerados a partir do schema GraphQL da API Rust.
- `packages/ui`: componentes React com Radix e Tailwind.
- `packages/i18n`: fontes Paraglide e traduções pt/en compartilhadas.
- `backend`: API Rust, schema GraphQL e migrations D1 compartilhados.

## Comandos

Na raiz, `pnpm dev` encerra primeiro os processos de desenvolvimento anteriores deste mesmo repositório e então usa o Turborepo para iniciar simultaneamente o site (`apps/web`), a rede social (`apps/social`), a loja (`apps/loja`), o app móvel (`apps/mobile`) e a API Rust local via Wrangler (`backend`, porta 8787). O encerramento é limitado a processos cujo diretório de trabalho está dentro deste repositório; outros projetos não são afetados. Os comandos `pnpm dev:api`, `pnpm dev:social`, `pnpm dev:store` e `pnpm dev:mobile` iniciam apenas o serviço correspondente e não fazem essa limpeza global. `pnpm build`, `pnpm check`, `pnpm lint`, `pnpm typecheck` e `pnpm test:frontend` operam em todos os workspaces. Cada app gera localmente seus artefatos Paraglide a partir de `packages/i18n`; os arquivos gerados não são versionados.

## Vercel e preview

Configure três projetos Vercel no mesmo time e conecte-os ao repositório: site (`apps/web`), rede social (`apps/social`) e loja (`apps/loja`). Configure no `.env` local os IDs `VERCEL_PROJECT_ID`, `VERCEL_SOCIAL_PROJECT_ID` e `VERCEL_LOJA_PROJECT_ID` para uso manual pelo SCons. A Vercel publica automaticamente os projetos conectados a cada push/PR; o site e a rede social usam `pnpm build` nas respectivas raízes, e o Nitro gera `.vercel/output` sem etapa extra de cópia. O projeto da rede social usa `main` como branch de produção e `social.baudeberries.com` como domínio. O preview pode ser criado da branch do PR antes de `apps/social` existir em `main`; a produção começa após o merge.

`SCons` publica os apps web e a API no mesmo comando. Em previews, site, rede social e loja usam o mesmo ID numérico; os builds da rede social usam `api-preview.baudeberries.com/pr-<id>`. Em produção, rede social e loja usam seus subdomínios e a API Rust compartilhada.

## CapacitorJS

`apps/mobile` contém os projetos nativos Android e iOS, gerados e sincronizados com Capacitor 9. Execute `pnpm mobile:sync` para compilar os assets locais e sincronizá-los com os dois projetos; `pnpm --filter @baudeberries/mobile cap:android` e `cap:ios` abrem os projetos nas ferramentas nativas. Node 24+ é necessário; Android requer Android Studio/SDK e iOS requer macOS com Xcode. O app carrega o bundle compilado localmente, não o site remoto de produção.

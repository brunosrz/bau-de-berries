# Monorepo web

O repositório usa pnpm workspaces para aplicações e pacotes compartilhados, com Turborepo coordenando build, lint, typecheck, formatação e testes.

## Estrutura

- `apps/web`: site institucional e painel da conta.
- `apps/social`: rede social pública, publicada em `social.baudeberries.com`; sem Capacitor.
- `apps/loja`: app independente publicado em `loja.baudeberries.com`.
- `apps/mobile`: app Android/iOS Capacitor que empacota o frontend responsivo de `apps/web`.
- `apps/loja-mobile`: app Android/iOS Capacitor que empacota o frontend de `apps/loja`.
- O app React Native da Social ficará em PR próprio.
- `packages/api-client`: cliente GraphQL/REST comum a todos os apps.
- `packages/types`: contratos TypeScript gerados a partir do schema GraphQL da API Rust.
- `packages/ui`: componentes React com Radix e Tailwind.
- `packages/i18n`: fontes Paraglide e traduções pt/en compartilhadas.
- `backend`: API Rust, schema GraphQL e migrations D1 compartilhados.

## Conta e autenticação compartilhadas

Existe uma única conta Baú de Berries para o site, a rede social, a loja e o app móvel. Credenciais, OAuth, confirmação de e-mail, identidade da conta e autorização usam a API Rust e o banco compartilhados; cada app pode manter sua própria tela de entrada, mas não cria uma conta independente. As rotas `/login` e `/register` da rede social encaminham para as páginas de conta do site principal e retornam ao app de origem após a autenticação. A loja pode apresentar seu próprio formulário de login, conectado às mesmas rotas de autenticação da API.

Todos os apps consultam a sessão na mesma API e usam o mesmo cookie seguro com domínio `.baudeberries.com`. O valor legado do cookie é `forum_session` para preservar sessões existentes; isso não representa uma sessão exclusiva do fórum/social. Os nomes de tabelas `forum_accounts` e `forum_sessions` também são identificadores históricos das migrations, não bancos ou contas isolados por app.

## Comandos

Na raiz, `pnpm dev` encerra primeiro os processos de desenvolvimento anteriores deste mesmo repositório e inicia os apps web (`apps/web`, `apps/social` e `apps/loja`) e a API Rust local via Wrangler (`backend`, porta 8787). Os apps Capacitor não abrem servidores próprios: `pnpm dev:mobile` inicia `apps/web` e `pnpm dev:loja-mobile` inicia `apps/loja` para desenvolvimento no navegador. O encerramento automático é limitado a processos cujo diretório de trabalho está dentro deste repositório; outros projetos não são afetados. `pnpm build`, `pnpm check`, `pnpm lint`, `pnpm typecheck` e `pnpm test:frontend` operam em todos os workspaces.

## Vercel e preview

Configure três projetos Vercel no mesmo time e conecte-os ao repositório: site (`apps/web`), rede social (`apps/social`) e loja (`apps/loja`). Configure no `.env` local os IDs `VERCEL_PROJECT_ID`, `VERCEL_SOCIAL_PROJECT_ID` e `VERCEL_LOJA_PROJECT_ID` para uso manual pelo SCons. A Vercel publica automaticamente os projetos conectados a cada push/PR; o site e a rede social usam `pnpm build` nas respectivas raízes, e o Nitro gera `.vercel/output` sem etapa extra de cópia. O projeto da rede social usa `main` como branch de produção e `social.baudeberries.com` como domínio. O preview pode ser criado da branch do PR antes de `apps/social` existir em `main`; a produção começa após o merge.

`SCons` publica os apps web e a API no mesmo comando. Em previews, site, rede social e loja usam o mesmo ID numérico; os builds da rede social usam `api-preview.baudeberries.com/pr-<id>`. Em produção, rede social e loja usam seus subdomínios e a API Rust compartilhada.

## CapacitorJS

`apps/mobile` e `apps/loja-mobile` são projetos Capacitor independentes. `pnpm mobile:sync` compila `apps/web` em SPA estática para `.output-capacitor/public` e sincroniza o bundle local com Android/iOS. `pnpm loja-mobile:sync` faz o mesmo usando `apps/loja`. Para abrir projetos nativos, use `pnpm --filter @baudeberries/mobile cap:android|cap:ios` ou `pnpm --filter @baudeberries/loja-mobile cap:android|cap:ios`. O build SSR usado pelos sites continua separado e inalterado. Social não tem Capacitor; seu app React Native será tratado em outro PR.

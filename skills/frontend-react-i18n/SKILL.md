---
name: frontend-react-i18n
description: Build or review React interfaces, forms, routes, client state, accessibility, and Portuguese-English UI messages in this repository.
metadata:
  short-description: Interface React e i18n
---

# Interface React e internacionalização

## Quando usar

Use ao alterar páginas, componentes, rotas, hooks, estado, formulários, navegação ou textos visíveis.

## Regras do projeto

- Siga os componentes e estilos próximos. Use Tailwind para layout e mantenha CSS global restrito a tokens, base e regras inadequadas para utilitários.
- Todo texto de interface deve existir em `packages/i18n/messages/pt.json` e `packages/i18n/messages/en.json`, ser ordenado com `pnpm i18n:sort` e ser consumido pelas mensagens geradas em `apps/web/src/paraglide/`. Não edite arquivos gerados.
- Preserve os padrões de TanStack Start e SSR. Não mova credenciais, autorização, preços confiáveis ou lógica de pagamentos para o cliente.
- Consulte `apps/web/src/store.ts` e componentes existentes antes de duplicar estado. Efeitos, subscriptions e listeners precisam de cleanup.
- Valide dados de API, URL e armazenamento na fronteira; tipos TypeScript sozinhos não validam dados de runtime.
- Para conteúdo comunitário, diferencie texto Markdown de HTML/CSS ativo. Não renderize HTML arbitrário sem sanitização, isolamento, CSP e decisões de segurança do backend.
- Cubra estados de carregamento, erro, vazio e falta de permissão quando forem relevantes. Mantenha a interface acessível por teclado e leitor de tela.

## Verificação

Rode `pnpm i18n:sort`, `pnpm i18n:check`, `pnpm typecheck`, `pnpm lint` e verificações visuais responsivas relevantes. Siga os checks do repositório e reporte os que não forem executados.

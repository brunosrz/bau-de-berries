---
name: frontend-react-i18n
description: Build or revise React interfaces in this repository while preserving Paraglide localization, TanStack routing, responsive behavior, and accessible interactions.
metadata:
  short-description: React UI and Paraglide i18n
---

# Interface React e internacionalização

## Quando usar

Use ao alterar rotas, componentes, hooks, estado de interface, interações responsivas ou qualquer texto visível.

## Regras

- Leia o componente e o padrão visual próximos antes de introduzir abstrações. Mantenha componentes com responsabilidades claras e reutilize-os quando variantes diferirem apenas por dados ou estado.
- Use TanStack Router para rotas, Zustand somente onde o estado compartilhado realmente exigir e Motion conforme os padrões instalados. Não presuma que TanStack Query ou um backend de produto exista.
- Todo texto de interface deve vir do Paraglide, com chaves equivalentes em `messages/pt.json` e `messages/en.json`; use o módulo gerado em `src/paraglide/` e nunca edite os arquivos gerados manualmente.
- Para alterar mensagens, mantenha as chaves ordenadas com `pnpm i18n:sort` e verifique com `pnpm i18n:check`. Rode `pnpm typecheck` para recompilar mensagens e conferir referências.
- Use Tailwind seguindo a área próxima, mantenha navegação por teclado, nomes acessíveis e estados de foco visíveis. Confira layouts estreitos e largos quando o componente for responsivo.
- Valide dados externos vindos de URL, armazenamento local ou APIs na fronteira; não confie em tipos estáticos como validação em runtime.
- Leia `src/routeTree.gen.ts` apenas como saída gerada; altere os arquivos de rota e deixe o gerador atualizar a árvore.

## Verificação

Use os checks existentes no `package.json`: `pnpm typecheck`, `pnpm lint`, `pnpm check` e, se tocar em mensagens, `pnpm i18n:check`. Este repositório atualmente não declara Vitest/Testing Library; confira dependências e scripts antes de recomendar ou executar uma suíte.

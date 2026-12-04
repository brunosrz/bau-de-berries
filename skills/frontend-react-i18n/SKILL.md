# Interface React e i18n da Vectora

## Quando usar

Use ao alterar páginas, componentes, rotas, hooks, stores, formulários, estados assíncronos ou textos visíveis na interface.

## Regras do projeto

- Siga os componentes, tokens e padrões visuais da área próxima. Prefira componentes menores com uma responsabilidade clara; não replique uma tela inteira para uma variante quando o mesmo componente puder receber estado ou propriedades explícitas.
- Consulte as stores e hooks existentes antes de introduzir estado duplicado. Mantenha efeitos, subscriptions e listeners com ciclo de vida explícito e cleanup garantido.
- Use os padrões atuais de TanStack Router, TanStack Query e Zustand na área afetada. Preserve invalidação/atualização de cache, cancelamento de requisições e tratamento de loading/error/empty.
- Todo texto visível ao usuário deve usar `m()` de `@/lib/paraglide/messages` e existir em `frontend/messages/en.json`, `es.json` e `pt.json`. Não coloque texto traduzível direto no JSX.
- Valide campos e dados vindos de API, IPC, `localStorage` ou URL na fronteira. Use contratos canônicos de `frontend/lib/contracts` para os payloads compartilhados.
- Cubra comportamento de interação com Vitest/Testing Library, incluindo carregamento, erro, vazio, permissões e cleanup quando forem relevantes.
- Para mudanças de layout responsivo, preserve os estados compacto e amplo e teste ambos quando a arquitetura permitir; evite implementar uma segunda variante de funcionalidade que omita controles da primeira.

## Verificação

Rode os testes próximos à mudança, `pnpm --dir frontend run typecheck` e `pnpm --dir frontend exec oxlint`. Se alterar mensagens, rode também `pnpm --dir frontend run lint:i18n`; o typecheck já compila as mensagens.

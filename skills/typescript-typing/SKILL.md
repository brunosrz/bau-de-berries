---
name: typescript-typing
description: Define and validate TypeScript contracts for the React and TanStack Start code in this repository, especially at external data boundaries.
metadata:
  short-description: TypeScript types and boundaries
---

# Tipagem TypeScript

## Quando usar

Use ao alterar TypeScript/TSX, rotas, componentes, estado, configuração, scripts ou testes. Este projeto tem TypeScript estrito, React e TanStack Start, sem código Electron.

## Regras

- Preserve `strict: true` conforme `tsconfig.json`; não presuma flags adicionais sem conferi-las.
- Prefira inferência quando o tipo já é claro e anote fronteiras públicas e estados cujo contrato não seja óbvio. Use unions discriminadas para estados mutuamente exclusivos.
- Prefira `unknown` a `any` para dados sem forma conhecida; valide e faça narrowing antes do uso. Evite assertions e non-null assertions; justifique adaptações inevitáveis no limite de uma integração.
- Valide dados de URL, JSON, `localStorage`, variáveis de ambiente e respostas remotas em runtime; interfaces TypeScript sozinhas não validam dados externos.
- Use `readonly` e `satisfies` quando ajudam a impedir mutação ou preservar inferência; evite tipos genéricos amplos quando existe um formato conhecido.
- Em unions, trate todos os casos e mantenha diferenças entre propriedade ausente, `null` e `undefined` conforme o contrato.
- Não use `@ts-ignore`, `@ts-expect-error` ou `@ts-nocheck` para calar erros. Não edite código gerado em `src/paraglide/` ou `src/routeTree.gen.ts`; altere as fontes e regenere.

## Verificação

Rode `pnpm typecheck` neste repositório. Para o escopo alterado, use também `pnpm lint`, `pnpm check` e `pnpm i18n:check` quando relevante. Não prescreva checks Electron/Python/backend sem que os arquivos e scripts correspondentes existam.

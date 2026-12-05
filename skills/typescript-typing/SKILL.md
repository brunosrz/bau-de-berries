---
name: typescript-typing
description: Implement or review TypeScript in the React and TanStack Start frontend, keeping external data validated and server-only behavior out of the browser.
metadata:
  short-description: Tipagem TypeScript do frontend
---

# Tipagem TypeScript

## Quando usar

Use ao alterar rotas, componentes, stores, integrações, schemas ou tipos do frontend.

## Regras

- Preserve `strict` e confira o `tsconfig.json` antes de presumir opções adicionais.
- Prefira inferência quando o contrato estiver claro; declare tipos em fronteiras públicas e estados ambíguos.
- Use `unknown` para dados externos e valide antes de converter para tipos internos. Uma interface TypeScript não valida JSON, URL ou `localStorage` em runtime.
- Modele estados assíncronos com unions discriminadas quando isso impedir combinações contraditórias.
- Evite `any`, assertions amplas, non-null assertions e supressões `@ts-ignore`; restrinja adaptadores a fronteiras justificadas.
- Não coloque segredo, autenticação de serviço, autorização, cálculo confiável de preço ou lógica financeira no bundle do navegador.
- Preserve o SSR e tipos/contratos de TanStack existentes; não invente um cliente API ou arquitetura não presente.

## Verificação

Rode `pnpm typecheck` e os testes de TypeScript relevantes que existirem. A compilação Paraglide faz parte do script `typecheck` atual.

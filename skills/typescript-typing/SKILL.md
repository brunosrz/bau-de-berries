# Tipagem TypeScript na Vectora

## Quando usar

Use estas regras em componentes, hooks, stores, APIs, testes e código Electron TypeScript.

## Regras do projeto

- Preserve `strict: true` nos tsconfig existentes. Não trate opções como `noUncheckedIndexedAccess` ou `exactOptionalPropertyTypes` como habilitadas sem conferir o arquivo de configuração aplicável.
- Prefira tipos inferidos quando a expressão já define o contrato com clareza; declare tipos explícitos nas fronteiras públicas, nos contratos compartilhados e quando ajudam a tornar um estado ambíguo impossível.
- Reutilize `frontend/lib/contracts/index.ts` para contratos canônicos exportados pelo backend. Esse arquivo é gerado: não o edite manualmente. Atualize a fonte em `backend/contracts/` e rode `uv run python -m backend.contracts export` quando o contrato mudar.
- Use `frontend/lib/types/` para tipos próprios da interface e das integrações do frontend. Não duplique tipos canônicos da API nessa pasta.
- Para respostas HTTP, JSON, IPC, armazenamento local e outras entradas externas, não confie apenas numa interface TypeScript. Valide na fronteira com os schemas e validadores já adotados (incluindo Zod quando fizer parte do fluxo) e só então converta para o tipo interno.
- Prefira `unknown` a `any` em dados sem forma conhecida; faça narrowing por validação, guards ou discriminadores antes de acessar propriedades. Evite assertions `as` e non-null assertions; quando uma integração tipada exigir uma assertion, restrinja-a ao adaptador de fronteira e explique a invariante verificável.
- Modele estados assíncronos e resultados com unions discriminadas, seguindo os tipos existentes em `frontend/lib/types/async-state.ts`. Evite combinações de booleanos e campos opcionais que permitam estados contraditórios.
- Use `readonly` quando a API deve impedir mutação e `satisfies` para conferir objetos de configuração sem perder inferência. Prefira tipos de domínio a `Record<string, unknown>` amplo quando o formato é conhecido.
- Em `switch` de union, trate todos os casos; preserve o comportamento explícito de `null`, `undefined` e propriedades opcionais.
- Não use `@ts-ignore`, `@ts-expect-error` ou `@ts-nocheck` para calar erros. Se houver incompatibilidade de dependência ou gerador, corrija a causa ou isole o adaptador com explicação.

## Verificação

Rode `pnpm --dir frontend run typecheck` para o app web e `pnpm --dir frontend run electron:typecheck` para código Electron. Rode também os testes Vitest relevantes. Mudanças em contratos canônicos precisam passar por `uv run python -m backend.contracts check` e pela checagem TypeScript.

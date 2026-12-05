---
name: tdd-testing
description: Design focused regression tests for observable behavior and use a test-first workflow when this repository has an appropriate test runner.
metadata:
  short-description: Focused testing and regressions
---

# Testes e regressões

## Quando usar

Use ao corrigir defeitos, adicionar comportamento, alterar contratos ou refatorar lógica observável. Antes de escolher uma ferramenta, confira `package.json` e os testes existentes: o site ainda não declara um runner JavaScript nem script de testes.

## Fluxo

1. Defina o comportamento observável, os casos válidos, inválidos e de borda.
2. Se houver um runner já configurado, escreva um teste que reproduza o defeito ou cubra o novo comportamento antes da implementação.
3. Confirme que o teste falha pela razão certa; implemente a menor mudança e valide o resultado.
4. Cubra regressões de transições e falhas relevantes sem acoplar o teste a detalhes internos dispensáveis.
5. Refatore com os testes verdes e execute os checks do escopo. Não reduza assertions nem marque falhas como skips para aparentar sucesso.

## Padrões

- TypeScript/React: confira se a dependência e os scripts do runner estão instalados antes de usar instruções de framework específico.
- Tipagem e checks atuais: `pnpm typecheck`, `pnpm lint`, `pnpm check` e `pnpm i18n:check` fazem parte da validação deste projeto, mas não substituem testes comportamentais quando eles forem adicionados.
- Use mocks nas fronteiras externas e cenários determinísticos. Prefira teste de integração quando o contrato depender da integração real e o ambiente permitir.
- Não assuma porcentagem universal de cobertura; meça cobertura apenas se a ferramenta estiver configurada.
- Não esconda falhas com `skip`/`xfail`. Se uma validação não puder rodar, explique a dependência ausente e não a conte como aprovada.

## Relato

Informe comandos realmente executados e resultados. Diferencie testes de checks de lint, tipos, formatação e CI; declare indisponibilidades do ambiente com clareza.

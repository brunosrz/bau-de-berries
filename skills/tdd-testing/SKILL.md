---
name: tdd-testing
description: Plan and implement regression tests for observable bugs, features, contracts, and security-sensitive flows in the web app or future Rust backend.
metadata:
  short-description: TDD e regressão
---

# TDD e tipagem forte

## Quando usar

Use sempre ao corrigir defeitos, adicionar comportamento, alterar contratos ou refatorar lógica observável. TDD e tipagem forte são padrões centrais do projeto.

## Ciclo

1. Defina o contrato observável e os casos felizes, inválidos e de borda.
2. Para bug, escreva primeiro um teste que reproduza a falha; para recurso, cubra caminho feliz e erro relevante.
3. Confirme a falha pelo motivo esperado antes de implementar e faça a menor mudança que resolva o caso.
4. Inclua regressões para autorização, falhas parciais, concorrência, retry, repetição de eventos e transições de estado quando forem relevantes.
5. Teste comportamento observável; use mocks apenas em fronteiras externas.
6. Não remova assertions nem use `skip`/`xfail` para esconder falhas. Diferencie testes descobertos de comandos que passaram sem executar casos.

## Tipagem como parte do contrato

- No frontend TypeScript, mantenha `strict`, valide dados externos em runtime e modele estados assíncronos sem combinações impossíveis. Consulte `skills/typescript-typing/SKILL.md`.
- No backend Rust, prefira tipos de domínio, enums e newtypes para estados, IDs, valores monetários e transições. Evite `unwrap()` em caminhos de produção, conversões permissivas e strings sem validação nas fronteiras. Consulte `skills/rust-backend/SKILL.md`.
- Não use tipagem estática como substituto de validação de input, autorização ou invariantes de banco.

## Stack deste repositório

- Frontend atual: React/TypeScript; consulte `package.json` e testes existentes antes de escolher runner. Não há runner de testes configurado no momento.
- Scripts Python: utilitários em `utils/`, sem suíte pytest estabelecida.
- Backend futuro: Rust para toda lógica de produto. Escolha ferramentas e organize testes quando o workspace Rust for criado; prefira testes unitários para regras de domínio e integração para persistência, autenticação, pagamentos e provedores.

## Relato

Informe exatamente os comandos executados, testes descobertos, resultados e limitações ambientais. Não declare cobertura sem medi-la.

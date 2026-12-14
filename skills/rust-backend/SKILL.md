---
name: rust-backend
description: Design, implement, test, or review the Rust backend for authentication, social, publishing dashboard, marketplace, payments, and external integrations.
metadata:
  short-description: Backend de produto em Rust
---

# Backend de produto em Rust

## Quando usar

Use em qualquer backend/API de produto, incluindo login, contas, rede social, moderação, dashboard, loja, pagamentos, uploads, webhooks e integrações. Rust é a linguagem planejada para todo o backend, não apenas para a loja.

## Antes de implementar

- Inspecione o workspace e decisões atuais. Hoje ainda não existe backend Rust no repositório; não invente crates, framework, banco, fila ou infraestrutura como se já estivessem aprovados.
- Para uma decisão nova, explique o problema, alternativas consideradas, custo operacional e como a escolha se integra ao frontend TanStack existente.
- Registre contratos HTTP de forma versionável e documente autenticação, erros, paginação, limites e compatibilidade.

## Segurança e tipos

- Valide todo dado externo na entrada. Tipos Rust não substituem validação semântica, autorização ou limites de recursos.
- Modele IDs, dinheiro, estados de pagamento, permissões e transições com tipos explícitos e enums; evite strings e inteiros sem unidade em lógica de domínio.
- Use `Result` com erros de domínio e de infraestrutura distinguíveis. Não use `unwrap`, `expect` ou `panic` para falhas previsíveis em caminhos de request.
- Faça autorização no servidor em cada operação protegida. Não aceite identidade, papel, preço final ou proprietário do recurso como autoridade vinda do frontend.
- Use consultas parametrizadas, transações e restrições persistentes. Defina o comportamento sob concorrência e repetição.
- Mantenha segredos fora do código, respostas HTTP, logs e erros. Use timeouts, limites de tamanho e menor privilégio em integrações.
- Use async para I/O; não bloqueie executores assíncronos com trabalho pesado. Considere cancelamento e falhas parciais.

## Testes

- Escreva primeiro testes para comportamento e falhas importantes; inclua autorização negada, input inválido, concorrência, idempotência e dependências indisponíveis conforme a fronteira.
- Separe testes de domínio determinísticos de testes de integração para banco, OAuth, armazenamento e pagamentos.
- Não afirme que Rust está verificado até haver toolchain/workspace e comandos reais configurados e executados.

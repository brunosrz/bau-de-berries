---
name: backend-security
description: Design or review server-side security boundaries, authentication, authorization, data validation, file handling, and external service integrations for this community platform.
metadata:
  short-description: Segurança das fronteiras backend
---

# Segurança das fronteiras do backend

## Quando usar

Use ao implementar ou revisar API, autenticação, autorização, sessão, rede social, publicação, moderação, arquivos, pagamentos, webhooks ou integração com provedores.

## Regras do projeto

- O backend de produto, incluindo loja e operações financeiras, será escrito em Rust. Não introduza backend Python ou Electron; Python permanece restrito às ferramentas existentes em `utils/`.
- Leia `AGENTS.md`, o código e os contratos da fronteira afetada. Não invente estrutura de serviço, framework, banco ou política que ainda não foi escolhida.
- Autentique e autorize cada operação no servidor. A UI, o ID de usuário enviado pelo cliente e o fato de conhecer um identificador de recurso não provam autorização.
- Separe autenticação de autorização. Valide sessão, emissor, audiência, expiração, estado OAuth e associação de conta conforme o fluxo real implementado.
- Trate requests, arquivos, Markdown/HTML/CSS, eventos de webhook, respostas de serviços e logs importados como dados não confiáveis.
- Valide entradas na fronteira com limites de tamanho, formato, enumeração e protocolo; use tipos de domínio após validação. Evite consultas, comandos e caminhos construídos por concatenação insegura.
- Aplique menor privilégio, proteção contra CSRF quando aplicável, limites de requisição, timeouts e tratamento explícito de cancelamento e falhas parciais.
- Não registre tokens, cookies de sessão, dados de pagamento, conteúdo privado ou credenciais. Registros operacionais devem preservar diagnóstico útil com redação de dados sensíveis.
- Para HTML/CSS enviado por usuários, não permita execução no domínio principal. Defina sanitização, isolamento de origem, CSP, políticas de recursos externos e limites antes de implementar renderização.
- Para uploads, valide autorização, tamanho, tipo real, nome, checksum e estado de varredura; não confie em extensão ou `Content-Type` declarado pelo cliente.
- Considere testes negativos para usuário não autorizado, payload inválido, replay, corrida, recurso de outro usuário, timeout e indisponibilidade de dependência.

## Verificação

Use os checks já definidos para Rust/backend quando essa estrutura existir. No estado atual, não há backend Rust ou scripts de teste backend no repositório; não invente comandos nem declare essas verificações executadas. Para mudanças web atuais, use `pnpm typecheck`, `pnpm lint` e os checks relevantes documentados em `AGENTS.md`.

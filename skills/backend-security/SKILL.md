---
name: backend-security
description: Review or implement security controls at server-side request, API, or server-function boundaries in web applications.
metadata:
  short-description: Server-side security boundaries
---

# Segurança no servidor

## Quando usar

Use ao adicionar ou alterar endpoints, server functions, sessões, autorização, upload/download, chamadas externas ou processamento de dados no servidor. Este projeto é hoje um site público TanStack Start sem autenticação ou API de produto; confirme a arquitetura existente antes de presumir que há backend, contas ou permissões.

## Regras

- Inspecione a rota/função, a configuração do servidor e as instruções de segurança presentes; não presuma que `SECURITY.md`, RBAC, sandbox ou ferramentas de agente existam neste repositório.
- Para operações privadas, faça autenticação e autorização no servidor em cada requisição. Controles na interface não autorizam ações por si só.
- Trate payloads, query strings, headers, uploads, conteúdo da comunidade e respostas de serviços externos como dados não confiáveis. Valide formato, tamanho, protocolo e destino com os validadores já adotados.
- Evite execução de shell e acesso arbitrário a caminhos. Use APIs assíncronas e limites de tempo quando processos externos forem realmente necessários.
- Limite segredos e dados pessoais em respostas de erro, analytics e logs. Não registre tokens, credenciais nem conteúdo privado.
- Se introduzir conteúdo criado por membros, avalie abuso, moderação, remoção, spam, XSS, rate limits e armazenamento antes de publicar a funcionalidade.

## Verificação

Inspecione os scripts disponíveis e rode verificações relevantes para a mudança; este repositório não configura atualmente os comandos Python/backend citados por projetos externos. Inclua cenários negativos para autorização, entrada inválida, abuso, falha e timeout quando houver uma fronteira de servidor testável.

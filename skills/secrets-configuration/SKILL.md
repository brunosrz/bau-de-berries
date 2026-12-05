---
name: secrets-configuration
description: Add or change environment configuration, OAuth credentials, storage keys, payment secrets, signing keys, or deployment settings without leaking secrets.
metadata:
  short-description: Segredos e configuração
---

# Segredos e configuração

## Quando usar

Use ao alterar `.env.example`, variáveis de ambiente, secrets de CI/deploy, credenciais OAuth, storage, pagamentos, cookies ou chaves de assinatura.

## Regras

- Inspecione `.gitignore`, `.env.example`, workflows e código que lê configuração. Não presuma um secret store ou provider antes da decisão de deploy.
- `.env.example` contém somente nomes e valores claramente fictícios; não copie credenciais válidas nem tokens de logs.
- Valide configuração no startup com nomes, formato e mensagens de erro seguras. Falhe claramente para segredo ausente/inválido sem imprimir o valor.
- Separe configuração pública do frontend (`VITE_*`) de segredo exclusivo do backend. Nunca coloque segredo OAuth, R2/S3 ou pagamento em variável incorporada no bundle.
- Use permissões mínimas, credenciais separadas por ambiente, rotação e revogação planejadas. Não reutilize chave de produção em dev/teste.
- Redija variáveis sensíveis em logs, diagnósticos, erros, dumps, screenshots e saídas de ferramentas.
- Atualize documentação e workflows sem adicionar infraestrutura ou provedor não solicitado.
- Antes de commitar, confira `git status`, diff staged e arquivos ignorados para não incluir `.env`, builds, tokens ou artefatos locais.

## Verificação

Teste configuração válida, ausente e malformada sem imprimir segredos. Execute os checks existentes do frontend/workflow. Não declare uma integração de secrets de produção testada sem acesso e evidência do ambiente correspondente.

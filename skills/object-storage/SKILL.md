---
name: object-storage
description: Plan or implement secure uploads and downloads for Cloudflare R2 with an S3-compatible abstraction and a possible future Amazon S3 migration.
metadata:
  short-description: Arquivos R2 e S3
---

# Armazenamento de arquivos

## Quando usar

Use para uploads/downloads de assets, jogos, capas, anexos de rede social, URLs assinadas, políticas de bucket ou migração entre provedores.

## Direção do produto

- Cloudflare R2 é o provedor inicialmente planejado; Amazon S3 é uma possibilidade futura. Nenhum bucket, conta, política ou credencial está configurado pelo roadmap.
- Prefira API compatível com S3 apenas quando os recursos necessários e limites de cada provedor forem verificados. Compatibilidade de protocolo não garante equivalência de comportamento, custo ou IAM.
- Mantenha acesso a storage no backend Rust; credenciais nunca devem chegar ao navegador. Upload direto, se adotado, deve usar URL pré-assinada curta, escopo por objeto e autorização antes da emissão.

## Segurança e consistência

- Gere chaves de objeto no servidor; não use caminho/nome do cliente como caminho confiável.
- Valide proprietário, finalidade, tamanho máximo, tipo real, checksum e estado de publicação. Trate arquivo e metadados como entradas não confiáveis.
- Separe objetos públicos de privados; use buckets e políticas mínimas, bloqueie listagem pública e evite ACL ampla.
- Para downloads privados, autorize no backend e emita URL temporária com escopo mínimo; considere hotlink, expiração e revogação.
- Planeje uploads incompletos, abortos, retries, checksum, quarentena/varredura e limpeza de objetos órfãos.
- Não confie em `Content-Type`, extensão ou nome informados pelo cliente. Proteja renderização de SVG, HTML, scripts e arquivos executáveis.
- Registre metadados necessários para propriedade, tamanho, hash, visibilidade e estado sem armazenar segredos.
- Escreva testes com storage falso/local e testes de contrato contra ambiente de integração separado; não apague bucket real em testes.

## Migração

Isole operações específicas do provedor atrás de adaptador pequeno e testável. Documente diferenças de multipart, URLs, headers, versionamento, lifecycle, consistência, CORS, criptografia e políticas. Migração exige cópia verificada por checksum, período de leitura dupla ou cutover explícito, rollback e plano de custos; não trate troca da URL do endpoint como migração suficiente.

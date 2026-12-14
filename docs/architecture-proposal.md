# Arquitetura da plataforma

Este documento registra decisões confirmadas e limites da fundação. A issue da rede social habilita leitura pública de posts; login, comentários, publicação autenticada e moderação automatizada ainda precisam de implementação própria.

## Decisões confirmadas

- Todo o backend de produto será Rust; TypeScript permanece no frontend React/TanStack.
- GraphQL é a API principal de produto. O feed público somente de leitura usa GET `/social/posts`: `async-graphql` exige futures `Send` nos resolvers, enquanto os futures D1 do `workers-rs` são `!Send` no target WASM. Não foi possível acessar D1 por um resolver assíncrono GraphQL sem violar esse contrato; a rota GET mantém paginação cursor-based e a fronteira segue tipada no Rust.
- A API é um serviço modular em Cloudflare Workers com `workers-rs` e WebAssembly. A prova local verifica execução GraphQL e bindings D1/R2 por meio do Wrangler.
- Cloudflare D1 é o banco relacional inicial, acessado pelo binding do Worker e por migrations versionadas. Não usar a API administrativa de D1 em consultas de produto.
- Cloudflare R2 é o storage inicial, acessado por um adaptador Rust. Chaves, autorização e validação ficam no backend; considerar diferenças de fornecedor caso haja uma migração futura para S3.
- TanStack Query gerencia estado remoto no frontend; operações `.graphql` e tipos TypeScript são gerados do schema Rust versionado.
- O serviço começa sem microserviços e sem subscriptions. Ambos só serão adicionados com necessidade concreta.

## API e controles

A implementação GraphQL atual é `async-graphql` no Worker. O schema configura profundidade máxima 8 e complexidade máxima 100; o transporte limita corpo a 64 KiB, aceita somente POST JSON (e OPTIONS para CORS), define origens explicitamente e usa rate limiter Cloudflare no ambiente de produção. O endpoint não habilita subscription. A mutation `echo` é uma operação de demonstração limitada a 256 bytes, não um recurso de produto. O GET `/social/posts` aceita 1–10 registros (5 por padrão), rejeita cursor malformado com erro estável, consulta somente posts `published` e usa ordenação/cursor por `published_at, id`; respostas públicas podem ser armazenadas por 30 segundos no navegador e 60 segundos na edge.

Queries e mutations protegidas devem autenticar e autorizar cada operação no servidor quando os fluxos correspondentes forem implementados. Tipos gerados não substituem validação semântica. A query técnica `backendModules` demonstra paginação cursor-based opaca e estável, com limite máximo de 25 itens. Operações caras precisam de limites de recursos e tratamento de duração apropriado ao limite de CPU do Worker; o Cloudflare D1 também limita a execução de cada `batch` a 30 segundos. O Worker HTTP não impõe timeout geral de parede; futuros resolvers que chamem serviços externos devem definir timeout e cancelamento explícitos. O payload e a complexidade são limites da fundação, não substitutos desses controles por resolver.

As respostas GraphQL públicas não devem expor SQL, stack traces, tokens ou dados internos. Logs devem redigir cookies, credenciais, conteúdo privado, e-mail e dados financeiros. Sessões em cookie exigirão proteção CSRF compatível com o transporte escolhido.

## Persistência D1 e operações idempotentes

Migrations vivem em `backend/migrations/`. Statements do adaptador usam parâmetros; constraints persistentes validam estados e hash de request. D1 executa cada banco em uma linha de execução, portanto throughput depende do tempo das queries; agrupar statements relacionados em `D1Database::batch` reduz chamadas e fornece execução atômica. O adaptador de operações demonstra claim idempotente, conflito quando uma chave reaparece com outro payload, replay do resultado concluído e transições condicionais somente a partir de `pending`.

O endpoint local `/__local/operations` prova rollback atômico de batch, repetição idempotente e transições condicionais no simulador D1 do Wrangler. Isso prepara padrões para operações futuras; não há checkout nem ledger financeiro implementado ou aprovado nesta issue.

## Storage R2

A interface `ObjectStore` é independente do fornecedor e possui validação de dono, assinatura real do arquivo, tamanho máximo de 25 MiB, allowlist de tipos, checksum SHA-256 e visibilidade privada/pública após revisão. Chaves são opacas e geradas no servidor. Leituras privadas e exclusões exigem identidade do dono; `public_after_review` só pode ser definida pelo backend após revisão. O fake em memória testa ownership, visibilidade, duplicação e remoção. A integração local do Worker demonstra escrita, leitura, checksum da resposta e exclusão de objeto de teste.

Não há publicação automática de arquivos nem URLs públicas no escopo atual. O fluxo futuro de upload grava primeiro em chave privada de quarentena, persiste metadados no D1 e remove o objeto R2 caso a gravação D1 falhe. Um sweeper agendado deve remover objetos sem referência que excedam uma janela de segurança; publicar só depois da revisão. Upload direto pelo navegador exigirá autorização curta vinculada ao objeto/operação e validação de conteúdo no servidor.

## Limites e custos operacionais

D1 mantém cada banco em uma única linha de execução. Os limites consultados em 7 de dezembro de 2026 indicam 500 MB por banco no Workers Free e 10 GB no Workers Paid; o Free inclui 5 milhões de linhas lidas por dia e 100 mil escritas, e o Paid inclui 25 bilhões de leituras e 50 milhões de escritas por mês antes da cobrança excedente. Consultas lentas reduzem o throughput e batch tem limite total de execução de 30 segundos. R2 cobra armazenamento e operações de classes A/B, com cobrança de recuperação para Infrequent Access; a transferência de saída é gratuita. Verifique os limites e preços vigentes antes de produção, pois planos e preços mudam.

Fontes oficiais: [limites de D1](https://developers.cloudflare.com/d1/platform/limits/), [preços do D1](https://developers.cloudflare.com/d1/platform/pricing/), [batch e transações D1](https://developers.cloudflare.com/d1/worker-api/d1-database/), [preços do R2](https://developers.cloudflare.com/r2/pricing/).

## Alternativas avaliadas

- **REST de recursos:** rejeitado porque o cliente principal precisa compor seleções e mutations sobre os mesmos domínios e a issue exige um contrato tipado único. REST fica restrito a fluxos de protocolo e transferência binária.
- **gRPC:** não escolhido para o navegador; gRPC-Web exigiria proxy e não há necessidade de RPC entre serviços ou streaming bidirecional.
- **Axum/Tokio:** não escolhido após validar Worker Rust com bindings D1/R2 e GraphQL localmente; manter outro runtime adicionaria infraestrutura.
- **PostgreSQL/SQLx:** não escolhido para a fundação porque D1 está decidido como banco Cloudflare inicial; adotar portabilidade somente quando uma necessidade concreta compensar sua operação.
- **Microserviços:** adiados; as fronteiras de domínio são crates de um serviço modular.

## Desenvolvimento e verificação

Consulte [docs/cloudflare-workers.md](cloudflare-workers.md) para setup sem credenciais de produção, ambientes, migrações e testes locais. O CI verifica Rust (`fmt`, Clippy, testes), build WebAssembly, integração local com Wrangler, schema gerado, client GraphQL, frontend, traduções e build do site.

# Proposta de arquitetura da plataforma

Este documento separa decisões já informadas pelo produto de sugestões técnicas ainda sujeitas a avaliação. O backend Rust e o frontend TypeScript são direções definidas pelo projeto; crates e fornecedores abaixo são propostas, não dependências instaladas ou compromissos de infraestrutura.

## Direções confirmadas

- O backend inteiro será Rust: autenticação Google/GitHub, contas, fórum, moderação, dashboard, loja, pagamentos, armazenamento e integrações.
- TypeScript será usado no frontend React existente.
- O frontend usará TanStack para rotas e comunicação com a API Rust.
- Cloudflare R2 é o armazenamento de objetos inicialmente planejado; uma possível migração futura para Amazon S3 deve ser considerada.
- TDD e tipagem forte são requisitos de trabalho, especialmente em autenticação, permissões e fluxo financeiro.

## O que é TanStack aqui

TanStack não é o backend Rust. É uma família de bibliotecas TypeScript para interface web. O projeto já usa TanStack Start e TanStack Router para aplicação, SSR e rotas.

Para conversar com a API Rust, a sugestão é usar **TanStack Query**: uma biblioteca de estado remoto que faz chamadas HTTP, cacheia respostas, evita requisições duplicadas, invalida dados após mutações e oferece estados de carregamento/erro. Ela não substitui validação de segurança no servidor. Se os contratos HTTP forem descritos em OpenAPI, o frontend pode gerar tipos/clientes a partir desse contrato; isso reduz divergência, mas validação runtime e autorização continuam no backend.

**TanStack Table** só faria sentido se dashboard/catalogo precisarem de tabelas ricas com ordenação, paginação e filtros. **TanStack Form** pode ser avaliado para formulários complexos. Não há razão para adicionar ambos antecipadamente; começar com bibliotecas que resolvem necessidades concretas evita dependência sem uso.

## Proposta para o backend Rust

| Área              | Sugestão                                                                    | O que é e por que considerar                                                                                                                                         | Cuidado                                                                                                    |
| ----------------- | --------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| HTTP/API          | Axum + Tokio                                                                | Axum é um framework HTTP assíncrono integrado ao ecossistema Tokio e Tower; fornece roteamento e middleware componível para uma API JSON.                            | Confirmar compatibilidade, manutenção e necessidades SSR/API antes de fixar.                               |
| Persistência SQL  | PostgreSQL + SQLx                                                           | PostgreSQL é banco relacional transacional; SQLx oferece acesso async com queries verificáveis e sem ORM obrigatório. Adequado a contas, catálogo, pedidos e ledger. | Migrations, transações, constraints e índices precisam ser revisados como código.                          |
| Serialização      | Serde                                                                       | Ecossistema comum para serializar/deserializar JSON e outros formatos em Rust.                                                                                       | Desserializar não substitui validação semântica nem autorização.                                           |
| Erros             | `thiserror` na biblioteca de domínio; `anyhow` limitado à inicialização/CLI | `thiserror` ajuda a modelar erros tipados; `anyhow` agrega contexto em fronteiras sem expor detalhes ao cliente.                                                     | Resposta HTTP deve mapear erros para códigos seguros e estáveis.                                           |
| OAuth/OIDC        | Avaliar `openidconnect` e crates mantidas compatíveis                       | Implementam partes dos protocolos de identidade, reduzindo lógica criptográfica escrita à mão.                                                                       | Verificar suporte atual aos provedores, manutenção, advisories e validar issuer/audience/nonce/state/PKCE. |
| Contrato API      | OpenAPI, potencialmente gerado/testado a partir de Rust                     | Descreve endpoints, payloads e erros para docs e geração de tipos/clientes no frontend.                                                                              | Deve refletir o runtime; não confiar em tipos gerados para input não validado.                             |
| Observabilidade   | `tracing` + exportadores compatíveis quando escolhidos                      | Logs estruturados e spans para rastrear requests e jobs.                                                                                                             | Redigir tokens, conteúdo privado, e-mail e dados financeiros; definir retenção e acesso.                   |
| Limites/segurança | Middleware explícito de timeout, body limit, rate limit e CORS              | Reduz abuso e recursos ilimitados na borda.                                                                                                                          | Configurar por rota e deployment; CORS não é autenticação.                                                 |

Estas opções devem ser verificadas contra versões e documentação oficiais no momento de criar o workspace Rust. Não instalar ou fixar crates apenas por aparecerem nesta proposta.

## Fronteiras de domínio sugeridas

- **Identity:** OAuth, contas, sessões e vinculação de provedor.
- **Community:** perfis públicos, fórum, posts, denúncias e moderação.
- **Catalog:** jogos/assets, páginas, versões e arquivos.
- **Commerce:** carrinho/checkout, pedidos, pagamentos, contribuições, refunds e ledger.
- **Editorial:** compilado semanal com autoria exclusiva do Bruno; podcast e episódios.
- **Storage adapter:** operações de objetos independentes de R2/S3, com diferenças de provedor documentadas.

Essas são fronteiras conceituais, não exigência de microserviços. Começar com um serviço Rust modular pode reduzir custos operacionais até haver necessidade comprovada de separação.

## Requisitos de robustez para a loja

- Dinheiro em unidades inteiras e moeda explícita; nunca ponto flutuante.
- Estado de pedido/pagamento com transições explícitas e persistidas por transação.
- Ledger append-only e lançamentos compensatórios para ajustes.
- Webhooks autenticados e idempotentes; retries e reconciliação de estados incertos.
- Preço recalculado no servidor e autorização de vendedor por recurso.
- Segredos de gateway e storage somente no backend.
- Testes de concorrência, replay, refund, falha parcial e indisponibilidade antes de abrir pagamentos reais.

## Situação atual

O repositório ainda é apenas o site React/TanStack Start e não tem workspace Rust, API, banco, OAuth, gateway de pagamento, TanStack Query ou integração R2. A criação dessas peças exige decisões específicas e não deve ser inferida como trabalho já concluído.

# Auditoria e API Rust da loja

Este documento registra a análise do backend original [`Robotbino/gameStore-backend`](https://github.com/Robotbino/gameStore-backend) e como seu comportamento foi adaptado ao backend Rust do Baú de Berries.

## Backend de referência

O projeto de referência é uma API Spring Boot 3 / Java 17 com MySQL 8, migrações Flyway e testes de integração com H2. Sua API declara 26 rotas em cinco áreas: autenticação, jogos, usuários, lista de desejos, pedidos/compras e recompensas. O repositório contém cerca de 63 testes de integração, mas documentação/código não significam que cada comportamento esteja pronto para produção: a sincronização RAWG é explicitamente `501`, e o checkout simula pagamento marcando pedidos como pagos.

## Mapeamento de rotas

| API original                                                                    | Decisão no Baú de Berries                                                                                                                                       |
| ------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `POST /api/v2/auth/register`, `POST /api/v2/auth/authenticate`                  | Não duplicadas. A loja usa a sessão/cookie compartilhado do site e o mesmo cadastro e login dos outros apps.                                                    |
| `GET /api/v2/games/all`                                                         | `GET /games/all`: catálogo público paginado, busca, filtro de gêneros e ordenação validada. Aceita `genre` como texto separado por vírgulas ou lista.           |
| `GET /api/v2/games/find/{id}`                                                   | `GET /games/find/{id}`: detalhe público de jogo publicado; itens arquivados não vazam.                                                                          |
| `POST /api/v2/games/add`                                                        | `POST /games/add`: criação protegida por sessão, CSRF e role global de administrador do site.                                                                   |
| `PUT /api/v2/games/{id}`                                                        | `PUT /games/{id}`: atualização protegida; valida campos e evita duplicidade de título sem diferenciar caixa.                                                    |
| `DELETE /api/v2/games/{id}`                                                     | `DELETE /games/{id}`: arquivamento lógico para manter referências de pedidos e biblioteca.                                                                      |
| `POST /api/v2/games/sync/rawg`                                                  | `POST /games/sync/rawg`: role e CSRF são exigidos; retorna `501 RAWG_SYNC_NOT_CONFIGURED` até uma integração real ser configurada.                              |
| `GET /api/v2/users/me`, `PUT /api/v2/users/me`, `PUT /api/v2/users/me/password` | Não duplicadas. Perfil, senha, avatar e conta pertencem à identidade compartilhada e suas rotas comuns.                                                         |
| `GET/POST/PUT/DELETE /api/v2/users`                                             | Não duplicadas. Administração de contas e roles usa o painel global e RBAC/ABAC existente; a loja não cria um segundo painel de usuários.                       |
| `GET /api/v2/wishlist/me`, `POST/DELETE /api/v2/wishlist/{gameId}`              | `GET /wishlist/me`, `POST/DELETE /wishlist/{id}`: vinculado à conta autenticada; restrições e chaves impedem duplicidade.                                       |
| `POST /api/v2/orders/checkout`                                                  | `POST /orders/checkout`: pedido, itens históricos, propriedade e lançamentos de pontos são gravados em batch D1. Requer `Idempotency-Key` para retries seguros. |
| `GET /api/v2/orders/me`, `GET /api/v2/orders/{id}`                              | `GET /orders/me`, `GET /orders/{id}`: usuário só consulta pedidos da própria conta. IDs opacos não substituem a checagem de propriedade.                        |
| `POST /api/v2/purchases`                                                        | Intencionalmente removida: concederia jogo fora de um pedido, sem recibo ou trilha financeira. A propriedade nasce do checkout.                                 |
| `GET /api/v2/purchases/me`                                                      | `GET /purchases/me`: biblioteca da conta, derivada das compras concluídas.                                                                                      |
| `GET /api/v2/rewards/me`                                                        | `GET /rewards/me`: saldo e lançamentos da loja; não usa `points` do perfil global.                                                                              |

## Regras de domínio preservadas

- Gêneros do catálogo, preço, avaliação, descrição, imagem e hero image.
- Lista de desejos por conta, pedidos com linhas de produto imutáveis, biblioteca e histórico de recompensas.
- Conversão monetária em centavos inteiros. O frontend recebe valores em unidades monetárias, mas cálculos e persistência não usam ponto flutuante.
- Regra de referência do projeto original: 10 pontos por unidade monetária paga e 100 pontos por 1 unidade de desconto, arredondados em centavos. A API recalcula preço, elegibilidade, saldo, desconto e pontos; nunca confia nos totais do navegador.
- Checkout inclui apenas itens publicados ainda não pertencentes à conta e devolve esses itens no resultado para a interface explicar o que já estava na biblioteca.
- Pedidos e recompensas são isolados pela conta autenticada. Escrita administrativa usa autorização do servidor, verificação CSRF e role global, não uma role que o cliente possa escolher.

## Melhorias em relação à referência

1. **Conta única:** remove autenticação própria/JWT, tabela duplicada de usuários, alteração de senha duplicada e atribuição administrativa por e-mail.
2. **Checkout idempotente:** chave por conta impede criar pedidos duplicados durante retries. Reutilizar a chave com payload diferente retorna conflito.
3. **Concorrência do saldo:** a migração adiciona uma guarda de integridade ao ledger para recusar saldo desatualizado/negativo no mesmo batch que cria o pedido.
4. **RBAC compartilhado:** as operações de catálogo verificam a role administrativa global existente; usuários não ganham acesso administrativo ao se registrarem com determinado endereço.
5. **Validação de ordenação e filtros:** a API restringe campos e direção de ordenação e normaliza gêneros, em vez de aceitar fragmentos arbitrários de ordenação ou comparar strings sem normalização.
6. **Conflitos previsíveis:** títulos publicados duplicados geram `409`, em vez de erro SQL genérico.
7. **Arquivamento:** excluir catálogo não destrói jogos referenciados por pedidos e biblioteca.
8. **Sem falsa cobrança:** o endpoint mantém comportamento de demonstração, mas o contrato e a documentação deixam claro que não existe adquirente ou cobrança real.

## Limites e trabalho posterior

- **Pagamento real:** não há integração/adquirência. A interface de cartões/provedores é demonstrativa. Não aceitar dados reais de cartão nem anunciar transação financeira real até integrar um provedor e definir webhooks, antifraude, reconciliação e idempotência de pagamento.
- **RAWG:** o endpoint é somente um contrato protegido e retorna `501`; ainda precisa de chave secreta, limites de importação, validação da licença/uso das imagens e tratamento de indisponibilidade do provedor.
- **Operação de catálogo:** a administração global pode gerenciar jogos; relatórios financeiros e moderação comercial ainda requerem endpoints/políticas específicas se forem necessários.
- **Migração de dados:** o schema Rust é novo e não importa as tabelas MySQL do projeto de referência.
- **Imagens:** imagens do catálogo devem ser HTTPS; usar R2 para gestão/entrega de mídia pode ser uma etapa separada, com validação de conteúdo e propriedade.

## Verificação

Os testes do Worker exercitam migrações D1, autorização, validação, catálogo, checkout, replays e conflitos de idempotência, saldo de pontos concorrente, biblioteca, wishlist, e resposta explícita da rota RAWG. A verificação de tipos e build do monorepo deve ser registrada no PR após rodar os comandos de CI correspondentes.

# Auditoria de cobertura — backend Baú de Berries × Bluesky

## Resultado executivo

**A paridade integral ainda não está demonstrada.** O Baú já possui uma implementação extensa de PDS, projeções sociais, moderação e parte da federação em Rust. O maior risco é confundir a existência de uma rota XRPC com equivalência semântica, operacional e de segurança. Há contratos sem despacho identificável, recursos com comportamento local limitado e integrações externas cuja execução real não foi comprovada.

A auditoria inicial foi seguida de correções descritas ao final deste documento. A decisão sobre quais capacidades são aplicáveis ao produto deve ser registrada explicitamente. O plano da issue #44 excluía DMs e federação integral, enquanto o escopo declarado no PR #46 ampliou essas decisões. A matriz abaixo inclui essas capacidades para que nenhuma seja omitida silenciosamente.

## Base e limites da comparação

- Baú: `bau-de-berries`, branch `feat/backend-social-bluesky-rust`, commit `0332e32`.
- Referência local: `atproto`, commit `a0c2f47a5`. O README desse clone informa que os Lexicons `app.bsky.*` e `chat.bsky.*` passaram a ser mantidos no repositório separado `bluesky-social/bsky`; as cópias locais podem estar defasadas.
- O clone contém PDS, AppView de referência, Ozone, bsync, bibliotecas de sincronização e repositório. O cliente `social-app` não contém todo o backend. O relay de produção/Indigo e o dataplane de produção do Bluesky não estão integralmente representados por este clone. O serviço de chat de produção também não pode ser deduzido apenas dos schemas.
- Evidências do Baú estão em `backend/crates/api/src/`, `backend/migrations/`, `backend/scripts/` e `wrangler.toml`. O código de referência está em `atproto/packages/{pds,bsky,bsync,ozone,sync,repo,identity,oauth,tap}/` e `atproto/lexicons/`. Consulte os arquivos indicados em cada seção.
- Não houve benchmark de produção, acesso a métricas privadas, teste de provedores reais, nem ensaio de interoperabilidade com a rede pública nesta auditoria.

### Inventário de contratos

O arquivo [inventário XRPC](backend-bluesky-contracts.csv) relaciona cada NSID de query, procedure ou subscription encontrado nas duas árvores de Lexicons locais com a evidência de despacho no Worker. São **391 contratos** e **38 definições de registro** inventariadas separadamente na leitura, fora da contagem de métodos.

| Evidência estática        | Quantidade | Significado                                                                                                                          |
| ------------------------- | ---------: | ------------------------------------------------------------------------------------------------------------------------------------ |
| literal                   |        108 | Caminho literal encontrado no Worker.                                                                                                |
| dispatch                  |        203 | Método encontrado em uma lista/condição de despacho.                                                                                 |
| generic-handler-reference |         38 | Prefixo genérico de chat e referência ao nome no handler. Exige inspeção de cada ramificação.                                        |
| no-static-evidence        |         42 | Nenhuma correspondência no levantamento estático. Pode ser serviço externo, API interna, método ausente ou despacho não reconhecido. |

A contagem é de **evidência de roteamento**, não porcentagem de paridade. O CSV traz arquivo Lexicon, linha do Worker quando encontrada e evidência do HEAD. O método de extração procura literais, listas `method @`, `matches!`, alguns despachos dinâmicos e referências dos handlers de chat. Não valida schemas de saída, autenticação, efeitos ou testes. As linhas podem mudar após refatoração. A lista abrange schemas internos e experimentais, que exigem classificação individual antes de virar requisito.

## Arquitetura e fluxo

| Área         | Bluesky de referência                                                                               | Baú atual                                                                          | Avaliação                                                                         |
| ------------ | --------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| Runtime      | Serviços TypeScript/Node, Express e bibliotecas compartilhadas                                      | Rust compilado para WASM em Cloudflare Workers                                     | Adaptado. Limites de execução e memória precisam ser medidos.                     |
| Dados        | PDS com SQLite por repositório na referência, AppView/Ozone com PostgreSQL e componentes Redis/etcd | D1 compartilhado, R2 e tabelas/projeções sociais; migrações SQL                    | Adaptado. Escala e isolamento têm características diferentes.                     |
| Identidade   | DID, handle, PDS, PLC, OAuth e sessões de protocolo                                                 | Conta global do Baú, sessões próprias, DID e operações PLC acopladas à mesma conta | Parcialmente interoperável; ciclo de vida externo precisa de ensaio.              |
| Escrita      | Registro assinado no PDS, commit/MST/CAR, eventos de sequência                                      | Escritas D1 e estruturas assinadas, blocos e eventos persistidos                   | Implementação relevante. Verificar invariantes em falhas e concorrência.          |
| Leitura      | AppView hidrata registros e relações a partir do dataplane; bsync sincroniza serviços               | Consultas SQL, vistas e projeções sobre dados locais e remotos verificados         | Parcial. Hidração, busca, ordenação e frescor não são equivalentes por definição. |
| Distribuição | Stream de repositórios, relay, indexadores, serviços separados                                      | Durable Objects, WebSockets, filas D1 e cron, snapshots de repositórios            | Parcial. Descoberta e indexação não reproduzem um relay/BGS completo.             |
| Moderação    | Ozone separado com banco, API de equipe, eventos, inbox e integrações                               | Módulos Ozone no Worker e tabelas D1, RBAC/ABAC compartilhado                      | Parcial. Faltam contratos e validação operacional de integrações.                 |

O fluxo de referência é PDS → evento assinado → relay/stream → consumidor/indexador → AppView. O consumidor deve tolerar repetição, interrupções e reindexação. O Baú mantém dados nativos e representações de protocolo ligados à conta compartilhada. Para dados externos, resolve identidade, verifica CAR/assinatura e projeta registros. O replay atual usa eventos como **indícios de DID** e agenda snapshots, em vez de aplicar cada operação do stream como indexador incremental completo. A diferença afeta latência, custo, históricos e recuperação.

Referências locais de comparação: `packages/pds/src/{repo,sequencer,account-manager,actor-store}`, `packages/bsky/src/{pipeline.ts,hydration,data-plane,views}`, `packages/bsync/src`, `packages/sync/src`, `packages/ozone/src` e `services/README.md` no clone upstream.

## Cobertura por domínio

### Identidade, conta e autorização

**Presente** — conta global, verificação de e-mail, recuperação, sessões, senhas de aplicativo, revogação, estado de conta e endpoints XRPC. `account_auth.rs`, `atproto_auth.rs`, `pds_signup.rs`, `account_lifecycle.rs`, `account_deletion.rs`, `password_reset.rs`, `worker_entry.rs`.

**Parcial** — OAuth implementa PAR, PKCE, DPoP, consentimento e rotação; `atproto_oauth.rs` e `atproto_oauth_worker.rs` contêm resolução de conjuntos de permissões e validação de scopes. É necessário testar a autorização **por endpoint**, audiência e recurso. O middleware `resource` contém uma lista explícita de famílias permitidas. `permits_rpc` é usado em emissão de service auth, e isso não prova que todo endpoint social honre cada concessão RPC específica. Um token aceito pelo middleware ainda precisa passar pelas regras de domínio. Validar também downgrade, replay DPoP, revogação e scopes de conjuntos alterados.

**Lacunas/riscos** — o fluxo de exclusão por e-mail em `account_deletion.rs` exige provedor email e senha; verificar cobertura equivalente para contas de login social e eliminação de blobs quando R2 falha. A exclusão tenta apagar objetos após a transação e ignora o erro do bucket. Incluir reconciliação e política de retenção. O inventário não encontrou rota para `com.atproto.server.getAccountInviteCodes` nem `com.atproto.admin.updateAccountSigningKey`. Avaliar se a referência expõe ou delega esses contratos e testar rotação com histórico antes de ativá-los.

### DID, handles, PLC e migração

**Presente** — provisionamento PLC, operações assinadas, resolução de DID/handle, verificação de domínio, atualização de handle e fila de publicação. `atproto_plc.rs`, `plc_provisioning.rs`, `social_handles.rs`, `atproto_migration.rs`, migrações 0051 e 0097.

**Parcial** — operação local não comprova publicação no diretório PLC, recuperação após rotação de chave, migração entre PDS reais, rollback ou continuidade do DID sob falha de rede. Testar com diretório de ensaio e PDS independente. Confirmar que segredos de rotação e derivação são persistentes e separados por ambiente, com recuperação operacional documentada.

### Repositórios e XRPC

**Presente** — DAG-CBOR, CID, assinatura, MST, leitura/escrita CAR, provas, transações de registros, blobs, consulta e inventário de blocos. `atproto_repo.rs`, `atproto_data.rs`, `atproto_records_worker.rs`, `atproto_blobs.rs`, `atproto_missing_blobs.rs`.

**Parcial** — `validate_known_record` valida uma lista enumerada de tipos conhecidos via Atrium; registros desconhecidos passam sem validação por schema dinâmico. Resolver Lexicon por DNS (`atproto_lexicons.rs`) não equivale a aplicá-lo em toda escrita. Verificar schemas customizados, `swapCommit`/`swapRecord`, atomicidade de `applyWrites`, chaves duplicadas, `validate`, CID inválido, CAR malformado, limites e equivalência byte a byte com vetores upstream. Testar repositórios grandes e limites do D1/Worker.

**Contrato ausente no inventário** — `com.atproto.temp.dereferenceScope`. É experimental e requer decisão explícita de interoperabilidade.

### Feed, perfis e grafo social

**Presente** — perfis, seguimentos, bloqueios, listas, starter packs, likes, reposts, citações, threads, gates, busca e preferências. As projeções estão em `social_views.rs`, `social_lists.rs`, `social_domain.rs`, `social_suggestions.rs` e `social_feeds.rs`.

**Parcial** — timeline usa ordenação e consultas próprias sobre relações; não comprova equivalência ao pipeline de hidratação do AppView. Threads têm limites locais e ordenação própria. Verificar respostas ocultas, gates, autores bloqueados, referências ausentes, embeds, contagens e cursores sob alterações concorrentes. A consulta `posts_by_uris` observada projeta registros locais; testes devem provar o comportamento com autores remotos em cada variante.

**Feeds externos** — `social_feeds.rs` aceita apenas geradores considerados locais em `getFeed`/`getFeedSkeleton` e retorna `UnknownFeed` para os demais. Falta integração comprovada com geradores remotos, autenticação de serviço, timeout, validação de skeleton e tratamento de indisponibilidade.

**Busca e descoberta** — busca V2, filtros, tendências por tags e sugestões existem. `social_views.rs`, `social_topic_search.rs`, `social_trends.rs`. O ranking e as janelas locais são heurísticas próprias. `app.bsky.unspecced.getAtmosphere*`, `getTaggedSuggestions`, `getConfig` e `searchStarterPacksSkeleton` não têm rota identificada. Muitos são internos/experimentais, portanto precisam de decisão de produto e testes de contrato. `app.bsky.embed.getEmbedExternalView` e `app.bsky.contact.sendNotification` também não foram localizados.

**Grafo** — `app.bsky.graph.muteActor` e `unmuteActor` não aparecem no despacho XRPC, embora haja muting nativo e consultas de mutes. Implementar ou justificar o adaptador, preservando uma única fonte de relações. Bloqueio, mute de lista, mute de thread e silenciamento nativo precisam de testes cruzados.

### Notificações e mídia

**Presente** — notificações agrupadas, preferências, contagem, leitura, registro de dispositivos e outbox FCM. `social_notifications.rs`, `push_notifications.rs`, migrações 0041 e posteriores.

**Parcial** — FCM depende de credencial e dispositivo reais. O consumidor agenda lotes limitados e remove itens após o limite de tentativas; verificar registro durável da falha terminal, alertas, limpeza de tokens inválidos e reprocessamento. O smoke local não prova entrega externa.

**Mídia** — blobs R2, referências por CID e vídeo integrado ao Cloudflare Stream em `social_video.rs`. `uploadVideo`, `getJobStatus` e limites têm despacho; `startUpload`, `uploadPart`, `finishUpload`, `abortUpload`, `getUploadStatus` não aparecem no inventário. Validar upload interrompido, limites, quotas concorrentes, callback/consulta de processamento, expiração e limpeza de objetos órfãos. Integração real requer credenciais Stream.

### Chat e mensagens

**Presente** — conversas diretas e grupos, convites, solicitações, leitura, reações, exclusão para si, paginação e logs por conta, com tabelas e triggers em 0036/0040. `social_chat.rs`, `social_chat_groups.rs`. O despacho genérico cobre 22 nomes de conversa e 16 de grupo no inventário.

**Parcial** — logs e mensagens dependem de SQL e autorização por membro; testar isolamento, bloqueios, concorrência, idempotência de envio e comportamento de clientes externos. A presença de `sendMessageBatch` não demonstra entrega exatamente uma vez. Verificar política de acesso de clientes OAuth e preferências de recebimento.

**Ausente no despacho identificado** — `chat.bsky.notification.getPreferences` e `putPreferences`; `chat.bsky.moderation.getActorMetadata`, `getConvo`, `getConvoMembers`, `getConvos`, `getMessageContext`, `subscribeModEvents`, `updateActorAccess`; `chat.bsky.actor.deleteAccount` e `exportAccountData`. Os endpoints de moderação precisam de autorização própria, auditoria e proteção de conteúdo privado. Exportação e exclusão precisam integrar o ciclo de vida da conta global. O clone consultado fornece Lexicons de chat, mas não prova a implementação de produção do serviço.

### Moderação e Ozone

**Presente** — relatórios compartilhados, fila e atribuições, equipe, eventos, labels, subject status, ações agendadas, verificação, sets, configurações, templates, inbox, apelação e métricas. `ozone_events.rs`, `ozone_reports.rs`, `ozone_queues.rs`, `ozone_team.rs`, `ozone_scheduled.rs`, `ozone_safelink.rs`, `ozone_inbox*.rs`. O Baú guarda estados em D1 e usa a política de autorização existente.

**Parcial** — `tools.ozone.moderation.getRecord`, `tools.ozone.queue.getAssignments` e `tools.ozone.safelink.queryEvents` não têm despacho identificado. Há `getRecords`, listagem de filas e gravação de eventos safelink, respectivamente, que não substituem os contratos singulares/consulta. `ozone_inbox_push.rs` entrega lotes a um consumidor externo quando habilitado; retorna 501 quando desabilitado. Testar leases, confirmação, expiração e duplicação no consumidor real. Ações agendadas dependem do cron e da recuperação de ações pendentes.

**Correlação de sinais** — `ozone_fingerprint.rs`, `ozone_signatures.rs` e migração 0098 implementam HMAC de IP normalizado, busca restrita e retenção de 30 dias. A coleta é best effort após login por senha e depende de segredo configurado. IP compartilhado não prova identidade nem abuso. Avaliar base legal, necessidade, acesso, auditoria, retenção e rotação da chave antes de habilitar. Não há evidência de cobertura equivalente para todos os métodos de login ou de teste operacional com dados reais.

**Validação pendente** — conferir cada tipo de evento contra `tools.ozone.moderation.defs`, transições, reversão, idempotência, concorrência, labels assinados, propagação a consumidores e acesso negado por papel. Comparar com `atproto/packages/ozone/src/{mod-service,report,queue,team,safelink,inbox,scheduled-action,sequencer}`.

### Federação, sincronização e pub/sub

**Presente** — `atproto_firehose.rs` expõe stream WebSocket com cursor de eventos persistidos; `atproto_relay.rs` mantém cursor e fila de DIDs; `atproto_federation.rs` verifica identidade e snapshots antes de indexar. `wrangler.toml` configura Durable Objects e cron. `atproto_space_sync.rs` contém notificações e retentativas para espaços.

**Diferenças importantes**

1. O stream de saída consulta eventos D1 e os envia aos sockets ativos em lotes. O alarm reativa enquanto há sockets. É pub/sub de protocolo, com replay por cursor, não um barramento genérico de eventos de domínio.
2. O consumidor limita cada janela a 45 segundos ou 2.000 mensagens e persiste cursor com DIDs em lotes. A fila deduplica DIDs. O importador usa leases e backoff. Eventos repetidos podem ser agrupados, portanto o histórico intermediário não é garantido como sequência de projeções.
3. A ingestão descarta DIDs locais na fila e verifica estado remoto antes de remover dados. O snapshot é limitado a 8 MiB, 5.000 registros e registros individuais de 64 KiB. Repositórios maiores exigem estratégia explícita. Falhas de resolução ou PDS indisponível podem atrasar atualização e remoção.
4. O pump de saída seleciona commits com blocos e contas ativas. Verificar emissão e replay de eventos de identidade, conta, desativação, resync e lacunas de sequência, inclusive clientes desconectados. Labels usam um pump separado.
5. `com.atproto.space.confirmRegistration`, `notifySpaceUpdate` e `managedspace.checkAccess` não aparecem como rotas de entrada. Os dois primeiros participam de chamadas a serviços externos no código de espaços. Determinar a autoridade responsável antes de classificar cada ausência como defeito.

### Mensageria e consistência operacional

| Mecanismo           | Implementação observada                                         | Lacuna/risco                                                                                                                    |
| ------------------- | --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Evento local        | Triggers D1 para notificações, moderação e alterações de estado | Triggers não substituem consumidor distribuído. Verificar atomicidade sob rollback.                                             |
| Outbox              | Tabelas para push, PLC, espaços e descoberta                    | Formatos e políticas distintos. Não foi identificado um outbox geral com fila de falhas comum.                                  |
| Pub/sub             | WebSocket de repositório/labels via Durable Objects             | Sem prova de fanout e replay sob carga ou múltiplas regiões.                                                                    |
| Fila de tarefas     | Leases e tentativas em D1, alarm e cron de 10 minutos           | Não foi identificado binding Cloudflare Queues em `wrangler.toml`. Verificar saturação, justiça entre filas e falhas terminais. |
| Notificação externa | FCM, e-mail, Twilio, Stream, PLC e callbacks de espaços         | Dependência de credenciais, limites, timeouts e resposta do provedor. Testes reais pendentes.                                   |
| Cache               | D1 e respostas com regras de cache; consultas com filtros       | Redis/etcd do stack de referência não são dependências necessárias do Baú. Medir antes de adicionar infraestrutura.             |

No upstream, `packages/sync` e `packages/tap` oferecem consumo/indexação; `packages/bsync` oferece sincronização interna. Redis/etcd e PostgreSQL são usados por serviços de referência. Não há evidência neste clone de que reproduzir essa topologia seja obrigatório. Para o Baú, definir por evento a chave idempotente, ordenação por entidade, retenção, tentativas, fila de falhas e recuperação manual.

### Espaços privados e autorização delegada

**Presente** — CRUD de espaços, membros, escritores, registros, exportação/importação STAR, credenciais e notificações. `atproto_spaces.rs`, `atproto_space_{records,sync,archive,kem}.rs`, migrações 0087–0095.

**Parcial** — testar revogação e expiração contra caches e tokens já emitidos, replay de credenciais, políticas privadas, remoção concorrente e falhas dos callbacks. O acesso pode depender de consulta ao serviço remoto. A existência de criptografia KEM e framing não comprova interoperabilidade com implementações independentes. Os contratos de espaço são recentes e devem ser comparados com a versão exata do Lexicon.

### Segurança, privacidade e operação

- **Autorização** — a política RBAC/ABAC em `authorization.rs` e os guardas Ozone restringem operações administrativas e senhas de aplicativo. Verificar cada caminho de escrita, leitura de dados privados, escopos OAuth, conta suspensa e alteração de papel durante requisição. Testar tanto endpoints nativos quanto XRPC sobre os mesmos dados.
- **Proteção de rede** — resolução externa e URLs públicas têm validações e limites. Auditar redirecionamentos, DNS rebinding, IPs privados, limites de resposta e abuso de fetch. A validação estática não comprova proteção completa contra SSRF.
- **Proteção de dados** — fingerprints HMAC continuam dados pseudonimizados. Revisar consentimento/informação, minimização, retenção, acesso administrativo, exportação e exclusão. Não registrar tokens ou payloads privados em logs.
- **Limites e capacidade** — rate limiter configurado em `wrangler.toml`; cobertura varia por handler. Testar bypass por múltiplos endpoints e custo de consultas com contagens/subconsultas, limites D1 e CPU WASM.
- **Observabilidade** — Cloudflare observability e traces têm amostragem de 10%. Logs de erro aparecem no scheduled. Não foi demonstrado um SLO ou painel de idade de filas, atraso de cursor, erros de entrega e divergência de projeção. O upstream tem instrumentação e serviços separados; a equivalência exige métricas e alertas por fluxo.
- **Deploy e operação** — migrações D1, R2, Worker e bindings separados por ambiente. Verificar restauração de backup, reindexação, rotação de segredo, migração reversível e isolamento de preview. Sem acesso a métricas/credenciais reais, não é possível certificar capacidade nem recuperação de desastre.

## Matriz de verificação recomendada

| Prioridade | Trabalho de verificação                                 | Evidência de aceite                                                                                                |
| ---------- | ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| P0         | Autorização e privacidade em toda rota                  | Testes positivos e negativos por método, escopo, audiência, papel, proprietário e status de conta.                 |
| P0         | Contratos ausentes e classificação de serviços externos | Matriz NSID com decisão, handler, schema e testes de entrada/saída; sem lacunas não justificadas.                  |
| P0         | Exclusão e segurança de dados                           | Falha de R2, revogação, último administrador, provedores sociais e retomada testados.                              |
| P1         | Repositório e federação                                 | Vetores upstream, PDS independente, replay, reordenação, queda, reindexação e repositório grande.                  |
| P1         | Mensageria e filas                                      | Teste de duplicata, lease expirado, falha terminal, backoff, reprocessamento e alerta.                             |
| P1         | Ozone                                                   | Fluxo denúncia → triagem → ação → reversão → label/inbox com autorização e auditoria.                              |
| P1         | Social e chat                                           | Comparação de respostas com schemas, filtros de bloqueio, paginação sob mutação, eventos e clientes independentes. |
| P1         | OAuth/PLC/mídia                                         | Integração com serviços de teste reais, renovação, revogação, falhas e rotação de chaves.                          |
| P2         | Busca e ranking                                         | Conjunto fixo de relevância, métricas de latência, paginação e custo sob carga.                                    |
| P2         | Operação                                                | Exercício de recuperação, monitoramento de backlog, orçamento de Worker/D1 e documentação.                         |

## Verificações executadas

- `cargo test --manifest-path backend/Cargo.toml --workspace` passou. O crate API executou 88 testes e ignorou 1. Os demais crates também passaram.
- O inventário de rotas foi recalculado a partir do clone local e do dispatcher atual.
- A suíte de integração do Worker, provedores externos, benchmarks e testes de interoperabilidade não foram executados nesta auditoria. Existem cenários em `backend/scripts/test-worker-local.mjs`, mas a presença de assertions nesse arquivo não demonstra cobertura completa de cada contrato.
- Não há porcentagem de cobertura de código medida nesta auditoria. Recomenda-se associar cada contrato do CSV aos testes de comportamento, autorização e falhas antes de declarar paridade.

## Conclusão

O Baú já possui uma base substancial e compartilha conta e dados entre os aplicativos. A conclusão de paridade depende de fechar ou justificar as lacunas de contratos, demonstrar equivalência de comportamento e validar o ciclo distribuído sob falhas. A prioridade é segurança e consistência dos dados, seguida de interoperabilidade e capacidade operacional. O inventário estático serve como ponto de partida para a validação, sem representar certificação.

## Verificação executada após a auditoria

Em 16/12/2026, o Worker foi reconstruído a partir do Rust atual com `pnpm cf:build` e a suíte `pnpm cf:test:local` terminou com código 0. Ela usa D1 e R2 locais isolados, cobre fluxos de conta, social, Ozone, loja e guardas HTTP. O teste usa as expectativas do próprio Baú em grande parte dos cenários.

| Verificação                                                 | Resultado                | O que demonstra                                                                                                                  |
| ----------------------------------------------------------- | ------------------------ | -------------------------------------------------------------------------------------------------------------------------------- |
| `cargo test --manifest-path backend/Cargo.toml --workspace` | 104 passaram, 1 ignorado | Testes Rust existentes, incluindo segurança, dados e protocolo.                                                                  |
| `python3 backend/scripts/test_social_protocol_sql.py`       | 3 passaram               | Contratos SQL selecionados.                                                                                                      |
| `pnpm cf:build`                                             | Passou                   | Compilação do Worker WASM.                                                                                                       |
| `pnpm cf:test:local`                                        | Passou                   | Integração local do Worker com os recursos simulados.                                                                            |
| MST contra referência upstream                              | 4 raízes iguais          | `roots_match_bluesky_reference_implementation` passou. Conferimos entradas e CIDs com `atproto/packages/repo/tests/mst.test.ts`. |

### Limites da comprovação

Os quatro vetores MST demonstram igualdade para as entradas enumeradas, incluindo árvore vazia, folha e árvore com múltiplas camadas. Os testes de assinatura e CAR existentes verificam também adulteração e identidade, com dados gerados pelo próprio Baú. Eles não demonstram interoperabilidade universal.

O teste integrado local não substitui testes cruzados com PDS/AppView/Ozone externos, nem demonstra entrega real por push, recuperação de filas sob falha ou comportamento de todos os 391 contratos. As lacunas de despacho e os riscos descritos acima permanecem. Portanto, a hipótese de paridade integral segue sem comprovação.

## Correções implementadas após a auditoria

- Consultas Ozone de registro, atribuições de filas e eventos de safelink, com guardas de autorização e paginação.
- Mutes por DID e escopo de repost/citação, migração de mutes existentes e hidratação da relação do solicitante em perfis autenticados. Respostas privadas não são armazenadas em cache público.
- Replay de labels inclui eventos anteriores e negações.
- Busca de starter packs em formato skeleton e persistência das preferências de notificações do chat.
- Cenários de integração adicionados à suíte local do Worker.

## Trabalho ainda não comprovado

O inventário atualizado contém 42 contratos sem evidência estática de despacho. A lista no CSV inclui operações de serviços externos, contratos experimentais e funcionalidades de produto. Ainda é necessário classificar cada uma por autoridade e testar sua implementação quando aplicável. A presença de um handler não comprova paridade de schema ou comportamento.

Continuam pendentes a validação cruzada com PDS/AppView/Ozone independentes, testes de falha e carga para filas e replay, métricas de atraso e recuperação, e verificação por contrato de escopos e efeitos. Não há comprovação de paridade integral.

## Evolução da cobertura

- Upload multipart de vídeo com reserva de quota, partes em R2, finalização idempotente, expiração e limpeza (migração 0103).
- Entrega de push de chat filtrada pelas preferências e relações; retenção de falhas terminais para diagnóstico (0101 e 0102).
- Consulta de convites da própria conta, estatísticas agregadas de chat e consulta de conversas e membros para moderação, com autorização.
- A migração 0104 registra a criação de conversas. Para conversas antigas, a data é estimada pela primeira mensagem disponível ou pela última atualização.
- O CSV atualizado contém 391 contratos, dos quais 32 continuam sem evidência estática. O levantamento inclui contratos experimentais, internos e de serviços externos. A contagem de despachos não mede equivalência funcional.
- A entrega real por FCM e Cloudflare Stream e o comportamento sob falhas de infraestrutura dependem de testes com provedores configurados. A suíte local não certifica esses serviços.

## Validação do Worker e lacunas restantes

Em 16/12/2026, a referência local `atproto` estava no commit
`a0c2f47a56d4fb335e5f93a60a6cab85a19a0b7d`. O inventário
`backend-bluesky-contracts.csv` contém os métodos encontrados nos Lexicons.
`backend-bluesky-runtime.csv` registra a sondagem no Worker local após as
correções desta rodada. O comando para repetir é

```bash
BACKEND_CONTRACT_PROBE=/caminho/saida.json pnpm cf:test:local
```

A sondagem faz GET anônimo ou POST inválido sem credenciais. Ela mede
despacho e resposta dos guardas, com 32 respostas 200, 72 respostas 400,
260 respostas 401, 21 respostas 404 e três respostas 503. Três subscriptions
exigem WebSocket e não entram nessa sondagem. Os testes de integração
abrem os streams de repositórios e labels e verificam os frames. Uma resposta
401 ou 400 não demonstra que a operação autenticada funciona. Os três 503
são operações PLC que dependem da configuração de provisionamento.

Foram acrescentados leitura de estado de idade sem declarar verificação
inexistente, sugestões curadas com escrita administrativa, hidratação de
documentos/publicações e de livestreams, seleção por CID e validação de
URLs de embeds Standard.site. A leitura histórica de labels agora inclui
a coluna exigida pelo tipo Rust. O provedor de verificação de idade ainda
não está configurado. A hidratação externa não cobre toda a apresentação
upstream, incluindo galerias, imagens, perfis relacionados, contagens e
estados de interação. A validação de embeds de galerias e transmissões
exige política de domínios confiáveis ainda não implementada.

### Classificação dos 404

| Contratos                                                                                                                                                                            | Responsabilidade e situação                                                                                                                                                                                                                         |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `app.bsky.contact.sendNotification`                                                                                                                                                  | O AppView upstream recebe chamadas internas e grava no Stash/Rolodex. Falta o fluxo equivalente de notificação interna de contatos no Baú.                                                                                                          |
| `getAtmosphereActivityRecommendations`, `getAtmosphereExploreArticleRecommendations`, `getAtmosphereExploreGalleryRecommendations`, `getAtmosphereExplorePublicationRecommendations` | Contratos de origem de recomendações chamados pelo AppView através do Iris. Não há serviço Iris equivalente configurado.                                                                                                                            |
| `getAtmosphereRecommendations`, `getAtmosphereRecommendedActivity`                                                                                                                   | Endpoints do AppView dependentes do Iris e de suas regras de feedback. A integração e o ranking equivalente ainda faltam.                                                                                                                           |
| `getAtmosphereApps`, `getAtmosphereExploreTab`                                                                                                                                       | AppView condicionado a feature gate e configuração externa do Explore. Curadoria e configuração equivalente não foram implementadas.                                                                                                                |
| `getAtmosphereTimelineV2`                                                                                                                                                            | Timeline autenticada com hidratação, agrupamento e cursor vinculado ao usuário. Falta implementação equivalente.                                                                                                                                    |
| `chat.bsky.actor.deleteAccount`, `chat.bsky.actor.exportAccountData`                                                                                                                 | A implementação local exporta dados por conta e apaga conteúdo de chat preservando a identidade compartilhada. Testes verificam isolamento, idempotência e tombstones. A interoperabilidade do formato de exportação ainda exige validação externa. |
| `chat.bsky.moderation.getMessageContext`, `updateActorAccess`, `subscribeModEvents`                                                                                                  | Moderação de chat. Faltam contexto condicionado a denúncia, controle de acesso e stream autorizado de eventos.                                                                                                                                      |
| `com.atproto.admin.updateAccountSigningKey`                                                                                                                                          | Rotação administrativa da chave de assinatura. A derivação atual não demonstra rotação por conta com atualização do DID.                                                                                                                            |
| `com.atproto.managedspace.checkAccess`, `com.atproto.space.confirmRegistration`, `com.atproto.space.notifySpaceUpdate`                                                               | Contratos de autoridade remota de espaços. Há clientes de sincronização no Baú; a interoperabilidade com autoridades independentes ainda precisa ser validada.                                                                                      |
| `com.atproto.temp.dereferenceScope`                                                                                                                                                  | Resolução de referência OAuth. A expansão de permission sets existe no fluxo de autorização, mas a consulta pública específica não está implementada.                                                                                               |
| `internal.bsky.actor.getProfiles`, `internal.bsky.feed.getPosts`                                                                                                                     | Contratos internos do upstream. O Baú tem consultas públicas de perfis e posts; a interface interna e seus controles não foram reproduzidos.                                                                                                        |

### Critério de conclusão

Ainda não há comprovação de paridade integral. Para cada operação aplicável,
é necessário comparar entradas, saídas, efeitos persistidos e autorização com
o upstream, incluindo erros, paginação e concorrência. Para os serviços externos,
é necessário testar autenticação entre serviços, indisponibilidade, retomada,
ordenação, duplicatas e interoperabilidade. A sondagem de despacho e os testes
locais existentes não substituem essas evidências.

### Testes e correções adicionais

A [matriz de testes](backend-bluesky-test-matrix.md) associa os cenários
portados e seus testes locais. Foram usados vetores upstream de assinatura e
TID, incluindo entradas inválidas e adulteradas. O agrupamento de notificações
agora usa Gravity, com testes de intercalação, limites, divisão e paginação.
O contexto de mensagens denunciadas e o controle de acesso ao chat têm testes
de autorização, entradas inválidas e auditoria persistida na migração 0106.

O inventário estático atualizado contém 20 contratos sem evidência de despacho.
A sondagem de runtime registrada acima é uma fotografia anterior a essas
alterações. A cobertura de casos upstream segue parcial, especialmente
interoperabilidade entre serviços, recuperação distribuída e provedores reais.

### Exportação de chat

`chat.bsky.actor.exportAccountData` agora entrega JSONL em páginas, limitado
à conta autenticada. A exportação inclui conversas visíveis, mensagens,
reações próprias e preferências. Mensagens ocultas e conversas abandonadas
ficam fora da exportação. O Worker e os testes SQL verificam isolamento e
paginação. A exportação continua acessível quando o chat é bloqueado.
O inventário passa a ter 19 contratos sem evidência de despacho.

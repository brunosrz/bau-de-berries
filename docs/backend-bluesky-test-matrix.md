# Testes de paridade com o Bluesky

Referência local `atproto` em `a0c2f47a56d4fb335e5f93a60a6cab85a19a0b7d`.
Os vetores copiados conservam a licença e a origem em
`backend/crates/api/tests/fixtures/NOTICE.md`.

| Capacidade                    | Referência upstream                                                               | Evidência no Baú                                                                                                                                                                                                                                                                                                                        |
| ----------------------------- | --------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Assinaturas P-256 e secp256k1 | `packages/crypto/tests/signatures.test.ts` e seus vetores                         | `atproto_crypto::tests::verifies_upstream_signature_vectors_and_rejects_tampering` verifica assinaturas válidas, high-S, DER e mensagens adulteradas. O contrato exige assinatura compacta low-S.                                                                                                                                       |
| TID                           | `packages/syntax/tests/tid.test.ts`, `interop-test-files/syntax/tid_syntax_*.txt` | `atproto_repo::tests::tid_syntax_matches_bluesky_interop_fixtures` executa os vetores válidos e inválidos.                                                                                                                                                                                                                              |
| Identidade PLC                | Histórico público de `atproto.com` no diretório PLC                               | `atproto_plc::tests::public_audit_fixture` verifica o histórico real capturado, sem acesso à rede. Há testes adicionais de recuperação, tombstone e históricos inválidos.                                                                                                                                                               |
| Criptografia de espaços       | RFC 9180 e formato de MAC de espaços                                              | `atproto_space_kem::tests` cobre vetor independente, chaves inválidas e alteração de repositório, espaço, revisão e digest.                                                                                                                                                                                                             |
| MST e commits                 | `packages/repo/tests/{mst,proofs,commit-data,repo,sync}.test.ts`                  | Testes Rust de raízes, determinismo, provas de inclusão/ausência, CAR, identidade e adulteração. Seis vetores upstream com múltiplas operações verificam raízes antes e depois; a inversão por provas parciais ainda exige testes próprios. Os testes upstream de sincronização entre serviços ainda exigem interoperabilidade externa. |
| Notificações                  | `packages/bsky/src/api/app/bsky/notification/grouping/grouping.test.ts`           | `notification_grouping::tests` cobre grupos intercalados, limite, cursor, separação por feed, corte por gravidade e empate. O Worker usa o algoritmo Gravity.                                                                                                                                                                           |
| Chat e moderação              | `packages/ozone/src/api/chat/getMessageContext.ts` e contratos chat               | `test-worker-local.mjs` cobre membros, consulta anônima, denúncia forjada, janela inválida, acesso a contexto denunciado, bloqueio e reativação. SQL cobre auditoria e idempotência.                                                                                                                                                    |
| Dados do chat                 | `chat.bsky.actor.exportAccountData` e `deleteAccount`                             | Exportação JSONL com paginação e isolamento, exclusão de conteúdo com tombstones, eventos e preservação da conta compartilhada são exercitados no Worker e em SQL. O formato de exportação ainda requer comparação externa.                                                                                                             |
| OAuth e permissões            | `packages/oauth`, `packages/pds/src/auth/`                                        | Testes Rust de escopos, audiência, permissões de registros, DPoP e sessões; testes locais do Worker. Falta certificação cruzada com clientes OAuth externos.                                                                                                                                                                            |
| Persistência e eventos        | `packages/pds/src/sequencer/`, `packages/bsky/src/data-plane/`                    | `test_social_protocol_sql.py` e `test-worker-local.mjs` exercitam migrações, transações, filas e replay local. Ensaios de carga e falhas distribuídas seguem pendentes.                                                                                                                                                                 |

## Execução

```bash
cargo test --manifest-path backend/Cargo.toml --workspace
python3 -m unittest discover -s backend/scripts -p 'test_*.py'
pnpm cf:test:local
```

O inventário de contratos está em `backend-bluesky-contracts.csv`. O inventário
e a matriz são rastreabilidade parcial. Ainda faltam testes comportamentais
equivalentes para todos os casos upstream e para cada contrato aplicável.
A sondagem anônima de rotas não comprova operações autenticadas.

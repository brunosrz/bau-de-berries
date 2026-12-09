# API em Cloudflare Workers

A API é compilada de Rust para WebAssembly com `worker-build` e publicada pelo Wrangler. O Worker usa bindings nativos para D1 e R2; assim, o runtime não recebe chaves S3 nem precisa chamar a API REST da Cloudflare para acessar esses serviços.

## Configuração inicial

1. Copie `.env.example` para `.env` e preencha `CLOUDFLARE_ACCOUNT_ID` e `CLOUDFLARE_API_TOKEN`. Para provisionar os recursos pela primeira vez, use um token de escopo da conta com Workers Admin, D1 Admin e R2 Admin; depois da criação inicial do Worker, reduza a permissão de Workers para Editor. Mantenha o arquivo `.env` fora do Git.
2. Instale as dependências do projeto com `pnpm install`.
3. Instale o target Rust e o builder Wasm uma vez por máquina:

   ```bash
   rustup target add wasm32-unknown-unknown
   cargo install worker-build --version 0.9.0 --locked
   ```

4. Crie o D1 de produção. O Wrangler atualiza o `database_id` no `wrangler.toml`:

   ```bash
   pnpm cf:d1:create
   ```

5. Crie o bucket R2 de produção e o bucket separado para previews:

   ```bash
   pnpm cf:r2:create
   pnpm exec wrangler r2 bucket create bau-de-berries-preview
   ```

   O ambiente local usa recursos simulados com os nomes `bau-de-berries-local`; ele não grava no D1 nem no R2 de produção.

## Desenvolvimento e publicação

```bash
pnpm cf:d1:migrate:local
pnpm cf:dev
```

O endpoint GraphQL local fica em `http://localhost:8787/graphql`. `pnpm cf:test:local` inicia o Worker local e verifica bindings D1/R2, rollback de batch, idempotência, transições e operações GraphQL automaticamente.

Depois do deploy, execute o smoke test remoto sem gravar dados de produto:

```bash
CLOUDFLARE_WORKER_URL=https://bau-de-berries-api.bruno-soarxz.workers.dev pnpm cf:test:remote
```

O teste remoto verifica resposta GraphQL, paginação e cursor inválido, mutation e limite de entrada, CORS/preflight, método e content type, JSON inválido, payload acima de 64 KiB, complexidade, headers de segurança e round trip remoto no bucket R2 usando um objeto temporário que é apagado ao final. Ele não tenta simular upload de produto: esse fluxo ainda não existe nesta fundação. O teste local cobre a política do contrato `ObjectStore` com fake e valida o binding R2 por round trip no Worker.

Para conferir as migrations no D1 remoto e publicar o Worker:

```bash
pnpm cf:d1:migrate:remote
pnpm cf:deploy
```

O deploy usa o ambiente base de produção. `pnpm cf:dev` seleciona o ambiente local explicitamente. O Worker local carrega a migration automaticamente; `pnpm cf:d1:migrate:local` também pode ser usado para aplicar ou conferir migrations antes do teste. O ID `1001` do rate limiter em `wrangler.toml` precisa ser único na conta Cloudflare; escolha outro inteiro se ele já estiver em uso.

## CI

O workflow `Quality and deploy` publica a API depois dos checks quando a variável de repositório `CLOUDFLARE_WORKER_DEPLOY` estiver definida como `true`. Configure também os secrets de repositório `CLOUDFLARE_ACCOUNT_ID` e `CLOUDFLARE_API_TOKEN`. O job aplica as migrations remotas antes do deploy e executa o smoke remoto do Worker e R2 depois da publicação. Crie os buckets e o banco uma vez, e mantenha o `database_id` válido no `wrangler.toml`.

`R2_ACCESS_KEY_ID` e `R2_SECRET_ACCESS_KEY` são credenciais opcionais para clientes externos que usam a API S3 do R2. A API Rust usa o binding `OBJECTS`; não coloque essas chaves nos secrets do Worker ou do GitHub Actions.

Wrangler usa `CLOUDFLARE_ACCOUNT_ID` e `CLOUDFLARE_API_TOKEN` para autenticar operações locais. A configuração declara uma allowlist vazia de secrets requeridos no Worker; assim, os valores locais do `.env` não viram bindings da aplicação. Só declare um secret se uma funcionalidade Rust realmente precisar dele em runtime.

## Recursos Cloudflare habilitados

- Workers em Rust/WebAssembly, com publicação em `workers.dev`.
- D1 com migrations versionadas em `backend/migrations/`.
- R2 para objetos privados, acessado pelo binding `OBJECTS`.
- Rate limiting do Worker: até 60 chamadas por chave a cada 60 segundos em cada localização Cloudflare. Esse limite é aproximado e distribuído por localização.
- Logs e traces de observabilidade com amostragem de 10%, além da detecção de falhas do Worker.

Traces persistidos podem contar para o uso de observabilidade da conta; a Cloudflare começou a contabilizar esse armazenamento em 1º de dezembro de 2026. A amostragem de 10% limita o volume coletado.

Outros bindings Cloudflare devem ser adicionados quando uma funcionalidade do produto realmente os usar, com configuração separada por ambiente e testes de integração correspondentes.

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
   pnpm exec wrangler d1 create bau-de-berries-preview
   ```

   O D1 `bau-de-berries-preview` é compartilhado por todos os Workers de preview; crie-o uma vez. O deploy automático o reutiliza.

5. Crie o bucket R2 de produção e o bucket separado para previews:

   ```bash
   pnpm cf:r2:create
   pnpm exec wrangler r2 bucket create bau-de-berries-preview
   ```

   O ambiente local usa recursos simulados com os nomes `bau-de-berries-local`; ele não grava no D1 nem no R2 de produção.

## Desenvolvimento e publicação

`pnpm dev` inicia a API junto com todos os apps web pelo Turborepo. Antes de iniciar o Worker, o script aplica as migrations pendentes no D1 local simulado. Para iniciar somente o Worker, use `pnpm dev:api` ou `pnpm cf:dev`. `pnpm cf:d1:migrate:local` também continua disponível para aplicar migrations manualmente.

O endpoint GraphQL local fica em `http://localhost:8787/graphql`. `pnpm cf:test:local` inicia o Worker local e verifica bindings D1/R2, rollback de batch, idempotência, transições e operações GraphQL automaticamente.

### OAuth da rede social

O `.env.example` lista `GOOGLE_OAUTH_CLIENT_ID`, `GOOGLE_OAUTH_CLIENT_SECRET`, `GITHUB_OAUTH_CLIENT_ID` e `GITHUB_OAUTH_CLIENT_SECRET`. Copie `backend/.dev.vars.example` para `.dev.vars` na raiz para que Wrangler passe as credenciais locais ao Worker; não as coloque em `VITE_*` nem faça commit desse arquivo. Use client IDs OAuth distintos entre desenvolvimento e produção.

No [projeto Google Cloud do Baú](https://console.cloud.google.com/auth/overview?project=bau-de-berries-auth), configure a identidade do app e o público externo. Crie um cliente OAuth do tipo **Aplicativo da Web** com o callback de produção `https://api.baudeberries.com/auth/google/callback`. Para desenvolvimento, prefira outro cliente com `http://localhost:8787/auth/google/callback`. O Worker solicita apenas `openid profile` e mantém o segredo no servidor. Grave `GOOGLE_OAUTH_CLIENT_ID` e `GOOGLE_OAUTH_CLIENT_SECRET` como secrets do Worker. O callback deve corresponder exatamente ao `PUBLIC_API_URL` do ambiente. Consulte [OAuth para aplicações web server](https://developers.google.com/identity/protocols/oauth2/web-server) e [configuração de consentimento](https://developers.google.com/workspace/guides/configure-oauth-consent).

O aplicativo [Baú de Berries no GitHub](https://github.com/settings/applications/4126836) usa `https://api.baudeberries.com/auth/github/callback` como callback de produção, sem correspondência por curinga. Cadastre um OAuth App separado para desenvolvimento com `http://localhost:8787/auth/github/callback`. Para gerar o segredo, o GitHub pode solicitar confirmação de acesso. Guarde o ID e o segredo juntos em `.env` local ignorado e sincronize com `scons env` ou grave-os diretamente como secrets do Worker. Nunca publique o segredo no código ou em variáveis `VITE_*`. O GitHub permite até dez URIs de retorno, conforme [Creating an OAuth app](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/creating-an-oauth-app) e [a documentação de callbacks](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps#redirect-urls).

### Login por e-mail

O login usa e-mail e senha; o cadastro exige confirmação do endereço por e-mail antes de liberar o acesso. As senhas são armazenadas com PBKDF2-HMAC-SHA256 (210 mil iterações e salt aleatório), e os tokens de confirmação são de uso único, armazenados como hash e expiram em 15 minutos. O Worker envia pelo Resend usando o secret runtime `RESEND_API_KEY` (alimentado localmente por `RESEND_SENDING_API_KEY`) e o remetente `Baú de Berries <contato@baudeberries.com>`. O domínio remetente `baudeberries.com` deve estar verificado no Resend, com SPF/DKIM publicados. O pedido usa a API HTTPS do Resend com Bearer token e chave de idempotência derivada do link de confirmação.

O domínio remetente `baudeberries.com` está verificado no Resend, e os registros SPF, DKIM e de retorno foram publicados no DNS Cloudflare. A chave usada pelo Worker é limitada ao envio e ao domínio do projeto. Localmente, o Worker retorna um link de confirmação de teste e não envia e-mail.

Para produção, grave cada valor em Cloudflare Workers Secrets (`wrangler secret put GOOGLE_OAUTH_CLIENT_ID`, `GOOGLE_OAUTH_CLIENT_SECRET`, `GITHUB_OAUTH_CLIENT_ID`, `GITHUB_OAUTH_CLIENT_SECRET`). Configure os callbacks com o domínio real do Worker, sem curingas, e `PUBLIC_API_URL`/`PUBLIC_SITE_URL` como variables públicas do Worker. O arquivo `.env` local não configura secrets do runtime Wrangler.

Depois do deploy, execute o smoke test remoto sem gravar dados de produto:

```bash
CLOUDFLARE_WORKER_URL=https://bau-de-berries-api.bruno-soarxz.workers.dev pnpm cf:test:remote
```

O teste remoto verifica resposta GraphQL, paginação e cursor inválido, mutation e limite de entrada, CORS/preflight, método e content type, JSON inválido, payload acima de 64 KiB, complexidade, headers de segurança e round trip remoto no bucket R2 usando um objeto temporário que é apagado ao final. A rede social também envia imagens via Worker para R2: PNG, JPEG, WebP e AVIF até 5 MiB; nomes de arquivo não são usados como chaves, a assinatura binária é validada e a biblioteca é privada por conta até a imagem ser anexada a uma publicação pública. O smoke local verifica upload válido, MIME falsificado, limite de tamanho, acesso entre contas e leitura pública após publicar. O upload de jogos/arquivos de produto ainda não existe nesta fundação.

Para conferir as migrations no D1 remoto e publicar o Worker:

```bash
pnpm cf:d1:migrate:remote
pnpm cf:deploy
```

O deploy usa o ambiente base de produção. `pnpm cf:dev` seleciona o ambiente local explicitamente e aplica as migrations pendentes antes de iniciar. O ID `1001` do rate limiter em `wrangler.toml` precisa ser único na conta Cloudflare; escolha outro inteiro se ele já estiver em uso.

## CI e deploy pelo SCons

O GitHub Actions valida pull requests para qualquer branch e publica/atualiza um Worker Rust isolado para cada PR interno, em `https://api-preview.baudeberries.com/pr-<n>`. Os Workers de todos os PRs compartilham o D1 `bau-de-berries-preview`, o bucket R2 `bau-de-berries-preview` e o namespace de rate limit `2001`; apenas o Worker, a rota e os secrets de runtime são separados pelo número do PR. Novos commits atualizam o mesmo Worker. Recursos antigos com nomes por PR permanecem intactos e não são usados por novos deploys. A integração Git nativa da Vercel cria os previews do site e da rede social; `VERCEL_GIT_PULL_REQUEST_ID` faz ambos apontarem para a mesma rota. PRs de forks não recebem credenciais.

Os comandos manuais são `scons preview` (site + API no ID local fixo 1212), `scons prod` (site + API de produção), `scons env` (sincroniza configurações sem compilar/publicar código), `scons lint` e `scons tests`. O deploy automático precisa dos GitHub Actions Secrets `CLOUDFLARE_ACCOUNT_ID`, `CLOUDFLARE_API_TOKEN` e `SITE_ADMIN_EMAIL`, com permissões mínimas para Worker, D1, R2, DNS e rotas; não sincroniza secrets OAuth nem envs da Vercel.

`R2_ACCESS_KEY_ID` e `R2_SECRET_ACCESS_KEY` são credenciais opcionais para clientes externos que usam a API S3 do R2. A API Rust usa o binding `OBJECTS`; não coloque essas chaves nos secrets do Worker ou do GitHub Actions.

Wrangler usa `CLOUDFLARE_ACCOUNT_ID` e `CLOUDFLARE_API_TOKEN` para autenticar operações locais. A configuração declara uma allowlist vazia de secrets requeridos no Worker; assim, os valores locais do `.env` não viram bindings da aplicação. Só declare um secret se uma funcionalidade Rust realmente precisar dele em runtime.

## Recursos Cloudflare habilitados

- Workers em Rust/WebAssembly, com publicação em `workers.dev`.
- D1 com migrations versionadas em `backend/migrations/`.
- R2 para objetos privados, acessado pelo binding `OBJECTS`; imagens da rede social ficam privadas até serem anexadas a uma publicação pública.
- Rate limiting do Worker: até 60 chamadas por chave a cada 60 segundos em cada localização Cloudflare. Esse limite é aproximado e distribuído por localização.
- Logs e traces de observabilidade com amostragem de 10%, além da detecção de falhas do Worker.

Traces persistidos podem contar para o uso de observabilidade da conta; a Cloudflare começou a contabilizar esse armazenamento em 1º de dezembro de 2026. A amostragem de 10% limita o volume coletado.

Outros bindings Cloudflare devem ser adicionados quando uma funcionalidade do produto realmente os usar, com configuração separada por ambiente e testes de integração correspondentes.

# Processamento de vídeo AT Protocol

Os endpoints `app.bsky.video` usam Cloudflare Stream para codificação e
armazenam o MP4 resultante no R2 como blob endereçado por conteúdo. O Worker
valida o JWT de serviço emitido por `com.atproto.server.getServiceAuth`, com
audiência `did:web:api.baudeberries.com#video` e `lxm` igual ao método chamado.

Para habilitar, configure no `.env` os valores `ATPROTO_STREAM_ACCOUNT_ID` e
`ATPROTO_STREAM_API_TOKEN`, além de `ATPROTO_PREVIEW_STREAM_ACCOUNT_ID` e
`ATPROTO_PREVIEW_STREAM_API_TOKEN` para previews. O token precisa de acesso
Stream Write à conta correspondente. Execute `scons env` para sincronizar os
segredos. O serviço Stream tem cobrança própria e precisa estar habilitado na
conta. Sem configuração, `getUploadLimits` informa que uploads estão
indisponíveis.

O limite local é de 20 MiB por entrada, 180 segundos e 10 vídeos por conta por
dia UTC. O Worker remove os vídeos temporários do Stream após copiar o MP4.
A tarefa agendada tenta recuperar jobs e limpar recursos abandonados.

### Notificações push

O Worker registra dispositivos em `app.bsky.notification.registerPush` e remove
registros em `unregisterPush`. Eventos visíveis são enfileirados no D1 e a tarefa
agendada entrega notificações genéricas pelo FCM HTTP v1, com novas tentativas
limitadas. O token do dispositivo fica restrito ao backend.

Configure uma conta de serviço com acesso ao Firebase Cloud Messaging no projeto
correspondente. Informe o JSON completo em uma linha em
`FCM_SERVICE_ACCOUNT_JSON` e use `FCM_PREVIEW_SERVICE_ACCOUNT_JSON` para previews.
Execute `scons env` para sincronizar os segredos. Os clientes precisam registrar
tokens FCM do projeto correspondente. O envio real requer validação com um
dispositivo e credenciais válidos.

### Descoberta de repositórios públicos

Configure `ATPROTO_DISCOVERY_RELAY_URL` e
`ATPROTO_PREVIEW_DISCOVERY_RELAY_URL` com a origem HTTPS de um relay confiável
que ofereça `com.atproto.sync.listReposByCollection`. Execute `scons env`.
A tarefa agendada consulta páginas de 25 DIDs com a coleção de perfil e
persiste o cursor. Um Durable Object mantém a conexão com
`com.atproto.sync.subscribeRepos` em janelas de até 45 segundos e 2.000 eventos,
reconectando com o cursor persistido. Outro objeto processa até quatro
importações simultâneas com leases no D1. O cron restaura os alarmes após
interrupções. A remoção do secret encerra os consumidores na próxima execução.

Os eventos são sinais para buscar snapshots assinados e verificados. Falhas
recebem novas tentativas com espera crescente. A remoção exige confirmação de
inatividade pelo PDS. A atualização de repositórios já indexados continua pela
rotação agendada. A capacidade e os custos dependem do volume do relay e dos
limites de Workers e D1. Monitore o atraso da fila antes de habilitar em produção.

### Handles sociais

O endpoint autenticado `com.atproto.identity.updateHandle` aceita nomes no
espaço `<nome>.social.baudeberries.com`. A troca mantém o DID e a conta
compartilhada. A resolução HTTP ocorre em
`https://<nome>.social.baudeberries.com/.well-known/atproto-did`.
Para disponibilizar essa resolução publicamente, configure DNS wildcard com
proxy e certificado TLS que cubra `*.social.baudeberries.com` na Cloudflare.
A rota do Worker está declarada em `wrangler.toml`. Verifique a cobertura
do certificado antes de habilitar o serviço.

### Identidades PLC

O provisionamento explícito está disponível apenas em produção. Configure
`ATPROTO_PLC_ROTATION_SECRET` via `scons env` com uma chave distinta de
`ATPROTO_REPO_SIGNING_SECRET`. Guarde um backup seguro das duas chaves.
A rota `POST /internal/atproto/plc/provision` exige uma sessão AT privilegiada
do próprio usuário. Só contas sem histórico de repositório podem trocar o DID
web pelo DID PLC. O cron publica as operações assinadas em ordem e revoga
sessões AT e OAuth após a troca. A fila retenta falhas sem armazenar chaves
privadas no D1. A publicação externa é permanente. Valide o processo em ambiente
de integração antes de usar com contas reais.

Para identidades PLC provisionadas, os contratos XRPC
`requestPlcOperationSignature`, `signPlcOperation` e `submitPlcOperation`
permitem adicionar chaves de recuperação mediante código enviado ao e-mail
verificado. O serviço mantém sua chave de rotação, o handle e a chave de
assinatura enquanto hospeda a conta. A publicação valida a cadeia e a autorização
da operação. A migração para outro PDS exige um fluxo separado.

### Cadastro pelo PDS

`com.atproto.server.createAccount` cria uma conta compartilhada do Baú. O
cliente deve enviar `ageConfirmed`, `termsAccepted` e `termsVersion` com o
aceite explícito dos termos vigentes. A primeira resposta solicita confirmação
de e-mail. Após confirmar pelo link, o cliente repete a solicitação com as
mesmas credenciais e recebe a sessão AT. O handle deve pertencer a
`social.baudeberries.com`. Importação de um DID existente exige um fluxo de
migração separado.

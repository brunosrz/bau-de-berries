# 2. Feed, publicações e conversa pública

## Referências

`src/state/queries/post-feed.ts`, `src/lib/api/feed`, `src/view/com/posts`, `src/components/Post`, `PostControls` e `Composer` do Bluesky.

## Trabalho

- Implementar cartões reutilizáveis, feed recente, seguindo e popular conforme contratos disponíveis, paginação por cursor, atualização e preservação da posição.
- Adaptar composição, rascunhos, respostas, citações, curtidas, republicações e exclusão autorizada. Fazer atualizações otimistas com reversão em erro.
- Integrar upload Rust/R2, progresso, descrição alternativa, remoção de mídia e limpeza do formulário após sucesso. Reconhecer links de vídeo permitidos com embeds seguros.
- Criar página de publicação e árvore de respostas com carregamento incremental. Tratar posts removidos, bloqueados e conteúdo sensível.
- Renderizar conteúdo sanitizado e manter leitura pública sem login. Solicitar autenticação apenas para ações protegidas.

## Aceite

Testes de paginação, ações concorrentes, falhas de upload, permissão, links maliciosos, estados vazios e navegação direta. Validar com API local e telas responsivas.

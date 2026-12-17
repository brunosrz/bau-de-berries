# 4. Notificações, preferências e moderação

## Referências

`src/screens/Notifications`, `Moderation`, `ModerationInbox`, `Settings` e `src/state/queries/notifications`.

## Trabalho

- Implementar notificações agrupadas, não lidas, preferências e marcação idempotente. Definir atualização com base nos mecanismos disponíveis na API.
- Integrar denúncias, avisos e controles de conteúdo com os contratos Ozone existentes.
- Exibir ferramentas de moderação apenas para sessões autorizadas. Revalidar permissões no servidor em cada operação e nunca confiar em flags do cliente.
- Reutilizar painel de conta compartilhado para identidade e segurança; manter preferências sociais no app social.
- Excluir mensagens privadas da interface social conforme a decisão de produto. Registrar diferenças de escopo em relação ao Bluesky.

## Aceite

Testar visitante, membro e moderador, sessão expirada, ação negada, denúncia duplicada, notificações repetidas e falha de rede. Confirmar que rotas protegidas não expõem dados em SSR.

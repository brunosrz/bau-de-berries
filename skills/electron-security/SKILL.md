---
name: electron-security
description: Apply security practices to Electron windows, preload bridges, IPC, permissions, packaging, and desktop-app updates.
metadata:
  short-description: Electron and IPC security
---

# Segurança de aplicações Electron

## Quando usar

Use somente se este repositório passar a incluir um aplicativo Electron ou alterações de desktop relacionadas. O projeto atual é um site React/TanStack Start e não contém Electron; não aplique caminhos ou pressupostos de outro produto.

## Regras

- Antes de mudar uma integração, encontre a configuração e os handlers reais de Electron e confirme as versões instaladas; não invente arquivos, bridges ou contratos.
- Mantenha `contextIsolation` e sandbox ativos e `nodeIntegration` desativado, salvo se uma análise documentada demonstrar outra necessidade. Nunca exponha uma API Node genérica ao renderer.
- Exponha operações IPC pequenas, com autorização e validação de argumentos no processo principal. A tipagem no renderer não valida dados em runtime.
- Trate navegação externa, protocolos, caminhos, permissões, mensagens IPC e atualizações como fronteiras de confiança. Valide integridade de atualizações com o mecanismo efetivamente configurado.
- Associe processos e listeners ao ciclo de vida da janela; encerre ou remova recursos em falhas e fechamento.

## Verificação

Use os comandos configurados no aplicativo Electron quando existir. Verifique tipos, lint, testes IPC/preload e build de distribuição disponíveis; não reutilize comandos ou caminhos específicos de outro projeto.

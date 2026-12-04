# Electron, IPC e atualizações

## Quando usar

Use ao alterar `frontend/electron/`, IPC, preload, inicialização do backend, permissões da janela ou atualização automática.

## Regras do projeto

- Confira `frontend/electron/electron-builder.yml`, o `electron/tsconfig.json` e os handlers existentes antes de mudar o ciclo de vida ou a política de segurança.
- Mantenha `contextIsolation` e sandbox da janela conforme a configuração atual. Não habilite `nodeIntegration` nem exponha APIs Node genéricas ao renderer.
- Exponha pelo preload operações pequenas e específicas. Valide argumentos no processo principal; tipagem TypeScript do renderer não é validação de segurança.
- Preserve os contratos IPC existentes e atualize os tipos em `frontend/lib/types/vectora-bridge.d.ts` e seus consumidores de forma consistente.
- Considere navegação externa, protocolos, caminhos de arquivo, permissões, ciclo de vida de processos e mensagens recebidas como fronteiras de confiança.
- Atualizações devem validar integridade usando o formato de digest e o comportamento já definidos no projeto, manter compatibilidade necessária e falhar com segurança. Não publique binários fora do fluxo oficial de releases.
- Evite processos ou listeners órfãos: associe criação e encerramento ao ciclo de vida do app/janela e teste falhas de inicialização e encerramento repetido.

## Verificação

Rode `pnpm --dir frontend run electron:typecheck`, testes do preload/IPC e `pnpm --dir frontend exec oxlint` nos arquivos alterados. Para alterações de empacotamento/atualização, valide também os checks de build e os testes existentes do fluxo de release.

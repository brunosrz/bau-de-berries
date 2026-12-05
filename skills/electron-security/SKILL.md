---
name: electron-security
description: Reference only if this repository later adds an Electron desktop application, IPC, preload scripts, or desktop updates.
metadata:
  short-description: Referência futura para Electron
---

# Referência: segurança Electron

Esta tecnologia não faz parte do produto atual nem do backend planejado. Use esta referência somente se o escopo passar a incluir Electron.

- Mantenha `contextIsolation` e sandbox habilitados; não habilite `nodeIntegration` nem exponha APIs Node genéricas ao renderer.
- Exponha operações pequenas e específicas pelo preload e valide argumentos no processo principal.
- Considere navegação externa, protocolos, caminhos, permissões e mensagens como fronteiras não confiáveis.
- Vincule processos e listeners ao ciclo de vida da janela e teste falhas de inicialização e encerramento repetido.
- Siga os comandos e a configuração Electron que forem realmente adicionados ao repositório; não presuma scripts de outro projeto.

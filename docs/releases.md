# Distribuição por pull request

Cada PR destinado a main ou master gera candidatos em **Build release candidates**. Os arquivos ficam nos artefatos do run por 30 dias. Nenhuma credencial de publicação é disponibilizada ao build do PR.

Após o merge, **Publish approved release** aguarda o sucesso de Quality checks e dos candidatos do mesmo commit. O publicador verifica a árvore Git do commit integrado, a origem do run, os arquivos esperados e seus SHA-256. Se a árvore mudou durante o merge, a publicação é interrompida. Atualize o PR com a base e execute os checks antes de integrá-lo. O publicador cria a tag pr-N e a release com os arquivos já construídos. Reexecuções não sobrescrevem uma release publicada.

## Arquivos

- Site e loja para web incluem os servidores Nitro e arquivos públicos. Extraia o arquivo e execute `node server/index.mjs` na pasta extraída. Configure PORT e HOST conforme o ambiente.
- Social web contém a exportação estática do Expo. Sirva os arquivos por HTTP com fallback para index.html.
- Site e loja para Android usam Capacitor. O Social usa React Native e Expo. Cada alvo gera APK e AAB.
- Os três apps iOS geram IPA sem assinatura de distribuição. Android também é publicado sem assinatura. Para instalar ou enviar às lojas, assine com as credenciais da sua organização. O pipeline ainda não realiza assinatura nem envio às lojas.
- O desktop é um aplicativo Electron que abre os sites publicados do ecossistema. Os pacotes são AppImage, instalador Windows e DMG. O fluxo não inclui assinatura ou notarização. Alguns provedores OAuth podem bloquear navegadores incorporados.

SHA256SUMS.txt permite conferir os arquivos. provenance.json registra o run, a árvore e o commit do PR.

## Operação

A publicação requer permissão de escrita de conteúdo para o GITHUB_TOKEN e permissão de leitura de Actions. O evento de publicação executa somente código da branch padrão e nunca executa arquivos baixados do PR.

Para recuperar uma publicação interrompida, execute **Publish approved release** manualmente com o número do PR integrado. Na primeira instalação deste fluxo, execute-o manualmente caso o evento do próprio merge não esteja disponível. Os artefatos precisam continuar disponíveis no run original.

Os deploys existentes de Vercel e Cloudflare continuam independentes. A release oferece arquivos para distribuição, e o deploy da API em produção continua seguindo as verificações de segurança do backend.

O build iOS do Social usa Xcode 26.4.1 e o SDK iOS 26.4. O patch fixado de expo-modules-jsi 58.0.24 corrige uma captura de ponteiro rejeitada pelo Swift 6. Ao atualizar Expo, confira se a correção já está na dependência e remova o patch quando possível.

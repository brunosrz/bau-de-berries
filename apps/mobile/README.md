# Aplicativo móvel

O aplicativo usa CapacitorJS e empacota os arquivos web locais em Android e iOS. Ele não abre o site de produção dentro de uma WebView remota. A API e os dados continuam compartilhados com os apps web.

## Requisitos

- Node.js 26 e pnpm 11, conforme o workspace.
- Android: Android Studio e Android SDK instalados, com licenças do SDK aceitas.
- iOS: macOS, Xcode e ferramentas de linha de comando do Xcode.

## Comandos

Na raiz do monorepo:

```sh
pnpm --filter @baudeberries/mobile dev
pnpm --filter @baudeberries/mobile typecheck
pnpm --filter @baudeberries/mobile test
pnpm mobile:sync
pnpm --filter @baudeberries/mobile cap:android
pnpm --filter @baudeberries/mobile cap:ios
```

`mobile:sync` compila a interface e sincroniza os assets locais com os projetos nativos. Os assets copiados, configurações geradas e diretórios de build ficam ignorados pelo Git; os projetos nativos Android e iOS permanecem versionados.

## Autenticação e mídia

E-mail, Google e GitHub usam a API Rust compartilhada. OAuth e a confirmação de e-mail retornam ao esquema `baudeberries://auth/callback` com um código de uso único, válido por dois minutos; o app troca esse código por uma sessão HttpOnly emitida pela API. O segredo não é gravado em `localStorage`. Os domínios e origens permitidos precisam manter `capacitor://localhost` e `https://localhost` na configuração da API.

O seletor nativo de imagem usa o plugin oficial Camera e envia a imagem pela rota de mídia do fórum, que valida e armazena o arquivo no R2. Links externos abrem no navegador do sistema. O CI compila Android e valida o build de simulador iOS em runner macOS; assinatura e publicação nas lojas ficam fora desta entrega.

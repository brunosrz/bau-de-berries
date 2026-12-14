# Baú de Berries Loja para Android e iOS

Este app Capacitor empacota localmente o frontend responsivo de `apps/loja`. A loja mantém identidade, rotas e conta compartilhada com os apps web; não carrega o subdomínio de produção como página remota.

## Desenvolvimento e builds

Para desenvolver a interface no navegador, use `pnpm dev:store`. Para compilar o bundle local e sincronizar os projetos nativos:

```sh
pnpm --filter @baudeberries/loja-mobile capacitor:build
pnpm --filter @baudeberries/loja-mobile cap:android
pnpm --filter @baudeberries/loja-mobile cap:ios
```

Android requer Android Studio e Android SDK. iOS requer macOS e Xcode. Não há publicação automática nas lojas.

## Identidade e dados

- ID Android/iOS: `com.baudeberries.store`.
- Nome: Baú de Berries Loja / Berries Bounty Store.
- Conta e autenticação são compartilhadas pelo backend Rust.
- Termos: https://www.baudeberries.com/terms.
- Privacidade: https://www.baudeberries.com/privacy.
- Os arquivos nativos ficam versionados; bundles web e arquivos gerados ficam fora do Git.

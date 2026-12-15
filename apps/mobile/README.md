# Baú de Berries para Android e iOS

Este app Capacitor empacota localmente o frontend responsivo de `apps/web`. Ele não incorpora telas nem funcionalidades nativas próprias da rede Social. A Social continua disponível como app web separado; uma versão React Native será tratada em outro PR.

## Desenvolvimento e builds

O modo de desenvolvimento é o próprio site principal:

```sh
pnpm dev:mobile
```

Para gerar o bundle local e sincronizá-lo com os projetos nativos:

```sh
pnpm --filter @baudeberries/mobile capacitor:build
pnpm --filter @baudeberries/mobile cap:android
pnpm --filter @baudeberries/mobile cap:ios
```

O comando de build executa `apps/web` em modo SPA estático para Capacitor e sincroniza `apps/mobile/android` e `apps/mobile/ios`. O build web de produção segue em SSR e mantém seu SEO. O app usa a API Rust compartilhada; os projetos nativos não incluem lógica social exclusiva.

Android requer Android Studio e Android SDK. iOS requer macOS e Xcode. Não há publicação automática nas lojas.

## Identidade e dados

- ID Android/iOS: `com.baudeberries.mobile`.
- Nome: Baú de Berries / Berries Bounty.
- Login, conta e dados são os mesmos usados pelo site.
- Termos: https://www.baudeberries.com/terms.
- Privacidade: https://www.baudeberries.com/privacy.
- Os arquivos nativos ficam versionados; bundles web e arquivos gerados ficam fora do Git.

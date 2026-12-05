---
name: authentication
description: Design or implement Google and GitHub OAuth sign-in, account linking, sessions, authorization, and account lifecycle for the Rust backend.
metadata:
  short-description: Login OAuth e sessões
---

# Autenticação, OAuth e contas

## Quando usar

Use ao implementar login Google/GitHub, vinculação de identidade, sessão, logout, recuperação/remoção de conta ou autorização de ações.

## Regras

- O login será tratado no backend Rust. O frontend TanStack inicia o fluxo e apresenta estado; ele não valida tokens como autoridade nem decide permissões.
- Use Authorization Code Flow com PKCE quando aplicável, `state` imprevisível e validado, redirect URIs exatas, nonce quando necessário, e validação de issuer, audience, assinatura e expiração conforme protocolo.
- Proteja contra CSRF, login CSRF, open redirect, replay e confusão de identidade. Não aceite URL de callback fornecida pelo usuário.
- Guarde tokens de provedor apenas se houver finalidade necessária e documentada; solicite scopes mínimos. Prefira usar o provedor apenas para autenticar quando não houver necessidade de API adicional.
- Identifique conta por par estável issuer + subject; e-mail pode mudar ou não ser verificado. Vinculação de contas exige prova de controle das duas identidades e proteção contra takeover.
- Crie sessão com rotação/expiração e proteção adequada ao transporte escolhido. Cookies devem ser `HttpOnly`, `Secure` e política `SameSite` adequada; proteja mutações contra CSRF.
- Autorização para publicar, moderar, administrar produto ou acessar dados privados é verificada no backend por recurso e operação.
- Planeje desconexão do provedor, exclusão de conta, conteúdo publicado, pedidos legais, retenção de registros e tratamento de menores.
- Nunca registre authorization codes, tokens, cookies ou dados completos de perfil. Não inclua segredos OAuth no bundle do browser.

## Testes

Cubra `state` ausente/incorreto, callback com issuer/audience divergente, token expirado, redirect inválido, identidade duplicada, e-mail não confiável, vinculação indevida, sessão expirada, CSRF e autorização negada. Testes devem usar credenciais fictícias e callbacks locais.

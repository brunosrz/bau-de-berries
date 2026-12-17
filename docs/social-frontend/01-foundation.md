# 1. Fundação da interface social

## Objetivo

Adaptar a experiência web do Bluesky em `apps/social`, mantendo React DOM, TanStack Start/Router, SSR, Tailwind, Radix e Paraglide. O clone local `social-app` é referência de código e comportamento. Não incorporar React Native, Expo ou o cliente AT Protocol ao bundle web.

## Trabalho

- Mapear `src/alf`, `src/components/Layout`, `src/view/shell` e `src/screens` para o shell responsivo do Baú. Usar tokens e componentes de `packages/ui`, com temas claro e escuro.
- Criar composição de navegação lateral, área central e painel contextual; oferecer navegação móvel acessível, foco visível, teclado e estados ativos.
- Consolidar adaptadores tipados em `packages/api-client` para a API Rust, com TanStack Query e invalidação consistente. Inventariar operações existentes antes de propor contratos novos.
- Reutilizar sessão e cookies da conta Baú, rotas próprias de entrada e cadastro e retorno seguro. Não criar identidade social paralela.
- Configurar mensagens pt/en no pacote compartilhado e preservar metadados SSR, canonical e prévias sociais.

## Aceite

- Navegação e sessão funcionam em desktop e celular, inclusive acesso direto e expiração.
- Sem dependências nativas ou credenciais Bluesky em produção.
- Testes do adaptador, navegação, sessão e renderização SSR, typecheck, lint e build passam.

## Dependência

PR #46 para contratos do backend. Validar cada contrato no código Rust antes de implementar.

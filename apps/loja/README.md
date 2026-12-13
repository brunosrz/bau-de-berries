# Loja Baú de Berries

Aplicação web da loja do ecossistema Baú de Berries. A interface tem como base o frontend MIT do [Robotbino/gameStore](https://github.com/Robotbino/gameStore), importado sem alterações no primeiro commit deste PR e adaptado no segundo.

## Stack

- React e TypeScript
- Vite, TanStack Start e TanStack Router com rotas por arquivo
- Tailwind CSS e Radix UI para primitivos acessíveis
- Paraglide com catálogo de traduções compartilhado em `packages/i18n`
- Componentes, API client e tipos compartilhados nos pacotes do monorepo

## Desenvolvimento

Na raiz do monorepo:

```sh
pnpm install
pnpm dev:store
```

A loja abre em `http://localhost:5176`. Os comandos de `build`, `typecheck`, `lint`, `check` e `test` são executados pelo Turborepo e filtram a aplicação pelo pacote `@baudeberries/store`.

## Conta compartilhada

Login, criação de conta, perfil, preferências e administração de contas pertencem ao site principal. A loja consulta a sessão compartilhada pelo cookie seguro do domínio `baudeberries.com` e encaminha visitantes para `www.baudeberries.com/login` ou `/register`, preservando o retorno ao endereço atual. A API continua sendo a API Rust compartilhada configurada pelo monorepo.

## Limite da integração comercial

Este PR migra e adapta o frontend. O backend Rust atual ainda não oferece catálogo de jogos, lista de desejos, biblioteca, pedidos ou checkout; esses serviços precisam de schema e autorização próprios antes de as operações comerciais poderem funcionar em produção. Não há cobrança real nesta aplicação e o checkout de demonstração do projeto de origem não é um provedor de pagamento.

## Atribuição

O primeiro commit contém o snapshot original do frontend de `Robotbino/gameStore` no SHA `5f3b8d799804e418db898ae6528ebadbbb7ac6d9`, junto com sua licença MIT. As alterações de integração e remoção de funcionalidades fora do escopo aparecem no commit seguinte.

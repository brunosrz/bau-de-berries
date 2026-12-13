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

Login, criação de conta, perfil, preferências e administração de contas pertencem ao site principal. A loja usa sua própria rota e tela de login, mas consulta a sessão compartilhada pelo cookie seguro do domínio `baudeberries.com`; a autenticação ocorre sem sair da loja. O backend da loja usa o identificador da conta compartilhada e as roles globais existentes. Não cria tabela de usuários, senha, JWT nem cópia do sistema de RBAC.

## Backend Rust da loja

Catálogo, lista de desejos, biblioteca, pedidos e saldo de recompensas têm tabelas próprias no D1 e rotas implementadas no Worker Rust. A sessão e a autorização são compartilhadas com o restante do ecossistema. O mapeamento da API Spring original, as diferenças de comportamento e a auditoria crítica estão em [`docs/store-backend.md`](../../docs/store-backend.md).

O checkout continua sendo uma simulação, como no frontend de origem: ele não cobra cartões, Stripe ou Payflex. A sincronização RAWG também retorna `501` até que uma integração real, com chave configurada como segredo e regras de importação, seja implementada. Esses limites são explícitos na API para não sugerir que pagamentos ou importações externas já funcionam.

## Atribuição

O primeiro commit contém o snapshot original do frontend de `Robotbino/gameStore` no SHA `5f3b8d799804e418db898ae6528ebadbbb7ac6d9`, junto com sua licença MIT. As alterações de integração e remoção de funcionalidades fora do escopo aparecem no commit seguinte.

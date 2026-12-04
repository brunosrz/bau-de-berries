# Zueira Never Ends

Uma landing page para apresentar os cinco admins de uma comunidade de 350 membros ligada ao desenvolvimento de jogos. O grupo troca tutoriais, ajuda e divulgação enquanto cada pessoa trabalha nos próprios projetos. A apresentação mantém o tom de zueira e não usa fotos.

## Stack

- React 19 com TanStack Start e Vite
- Tailwind CSS 4
- Paraglide JS para português e inglês
- Zustand para estado local de interface
- Motion para animações de entrada

## Requisitos

- Node.js `v26.13.1`
- pnpm `11.5.0`
- Python 3 para ordenar as mensagens de tradução

## Desenvolvimento

```sh
pnpm install
pnpm dev
```

O servidor local fica disponível em `http://localhost:3000`.

## Verificações

```sh
pnpm i18n:sort
pnpm i18n:check
pnpm lint
pnpm typecheck
pnpm build
```

`pnpm i18n:sort` ordena alfabeticamente as chaves de todas as mensagens em `messages/`, preservando metadados no início. `pnpm i18n:check` verifica a ordem sem alterar arquivos.

## SEO e compartilhamento

O HTML da home é renderizado no servidor com metadados localizados em português e inglês, canonical, alternates `hreflang`, Open Graph, Twitter Cards e dados estruturados `WebSite`/`WebPage`. O domínio canônico é `https://zueira.brunosrz.com`. O sitemap contém as duas versões de idioma; `robots.txt` permite rastreamento e aponta para ele.

Os cards sociais são imagens PNG de 1200 × 630 para compatibilidade com as plataformas, acompanhadas pelos SVGs editáveis. O ícone do site também tem SVG, ICO e variantes PNG para favicon, Apple Touch Icon e manifest. Para regenerar esses arquivos, instale o `rsvg-convert` (librsvg) e execute:

```sh
pnpm seo:assets
```

O gerador em `utils/generate_seo_assets.py` atualiza os cards em português/inglês e todos os ícones a partir das fontes SVG. Depois de publicar, confira o HTML e os endpoints `/robots.txt`, `/sitemap.xml`, `/social-card-pt.png`, `/social-card-en.png` e `/site-pt.webmanifest`/`/site-en.webmanifest`. As plataformas podem manter previews em cache depois de uma atualização.

Depois de instalar o executável Python `pre-commit`, ative os hooks do Git com `pre-commit install`. O pre-commit verifica whitespace, JSON/YAML, chaves de tradução, formatação, lint e tipos. A instalação de dependências da aplicação não tenta instalar hooks de desenvolvimento, então também funciona nos ambientes de build da Vercel.

## Deploy

O workflow em `.github/workflows/ci.yml` executa as verificações em pull requests e pushes para `main`/`master`. Pushes em `main` que passam pela qualidade fazem deploy de produção na Vercel. Configure estes secrets do repositório nas GitHub Actions:

- `VERCEL_TOKEN`: token de acesso de uma conta que tenha acesso ao projeto.
- `VERCEL_ORG_ID`: ID do time Vercel que possui o projeto.
- `VERCEL_PROJECT_ID`: ID do projeto `the-zueira-never-ends`.

O workflow usa os IDs do time e do projeto, `vercel pull`, `vercel build --prod` e publica o artefato com `vercel deploy --prebuilt`.

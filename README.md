# Baú de Berries

O site e a rede social pública de uma comunidade de pessoas que criam jogos — cada uma no seu próprio projeto, com espaço para trocar ideias, pedir ajuda e compartilhar o que está fazendo. O roadmap registra a expansão planejada para publicações e loja.

**[Acesse o site](https://www.baudeberries.com)** · **[Entre no grupo](https://chat.whatsapp.com/LPFWnrQjzFSB3eMxXvBCYN?s=cl&p=a&iam=2)**

## A comunidade

Baú de Berries é uma comunidade independente que reúne criadores em diferentes etapas e áreas do desenvolvimento de jogos. No grupo, a conversa passa por tutoriais, dúvidas técnicas, consultoria entre membros e divulgação de projetos próprios — com a resenha de sempre. O site institucional é bilíngue e inclui uma rede social pública.

Cada pessoa toca o próprio jogo. A comunidade ajuda esses projetos a avançarem.

## O site e os planos

Hoje, o site apresenta a equipe e a história da comunidade em português e inglês, além da rede social pública para leitura e participação. A direção futura é ampliar esse espaço e criar uma loja de jogos e assets com publicação sem custo, preço definido por cada desenvolvedor e contribuições voluntárias.

Também estão nos planos um dashboard para gerenciar publicações, páginas de produtos e posts personalizáveis em Markdown e, se houver limites seguros, HTML/CSS embutido. O compilado semanal de notícias e lançamentos será editado somente pelo Bruno. O podcast acompanhará o compilado e poderá incluir gameplays e entrevistas com desenvolvedores. O armazenamento de arquivos poderá começar com Cloudflare R2, com possibilidade de migração para Amazon S3.

Parte da expansão ainda está em desenvolvimento. A publicação na loja deverá ser gratuita para o desenvolvedor, que poderá definir o preço ou oferecer o produto de graça; usuários também poderão contribuir voluntariamente. O fluxo de cobrança, pagamentos e repasses, eventuais taxas de processamento, moderação, limites de personalização e operação da loja ainda precisam ser definidos. A referência ao itch.io é apenas sobre a agilidade desejada para publicar, sem indicar parceria ou equivalência de serviços. Consulte o [roadmap](ROADMAP.md) para o escopo e as questões em aberto.

## Código aberto e sustentabilidade

O software deste repositório é open source e está licenciado sob a [GNU AGPL versão 3](LICENSE). Como a AGPL cobre software usado pela rede, quem operar uma versão modificada acessível pela internet deve oferecer aos usuários dessa versão o código-fonte correspondente, conforme a seção 13 da licença. A licença do software não concede automaticamente direitos sobre jogos, assets, marcas ou conteúdo enviados por membros e vendedores.

A futura loja terá atividade com fins lucrativos. A receita líquida será reinvestida na comunidade: game jams do grupo, manutenção do site e pagamento dos custos necessários para operar, como impostos, domínio, servidores e armazenamento (inicialmente planejado com Cloudflare R2, com possível migração para Amazon S3). A política de taxas, prestação de contas e custos ainda será detalhada antes do lançamento da loja.

No momento, também buscamos doações via Pix para comprar o domínio definitivo do projeto. **Chave Pix (e-mail): bruno.soarxz@gmail.com. Banco: Nubank. Recebedor: Bruno Soares da Silva.**

## Acompanhe

- [Roadmap e histórico de atualizações](https://www.baudeberries.com/roadmap)
- [Roadmap em texto para compartilhar no WhatsApp](ROADMAP-WHATSAPP.txt)
- [Comunidade no WhatsApp](https://chat.whatsapp.com/LPFWnrQjzFSB3eMxXvBCYN?s=cl&p=a&iam=2)

O roadmap registra a direção anunciada pela comunidade, não funcionalidades disponíveis nem prazos garantidos. Os planos podem mudar conforme as ideias e necessidades dos membros.

## Estrutura e desenvolvimento

O repositório usa pnpm workspaces e Turborepo. O site institucional e o painel ficam em `apps/web`; a rede social fica em `apps/social` e será publicado em `social.baudeberries.com`. Os apps compartilham cliente de API, tipos, componentes e traduções nos pacotes `packages/api-client`, `packages/types`, `packages/ui` e `packages/i18n`. A API Rust, as migrations e a configuração Cloudflare permanecem no root.

```bash
pnpm install
pnpm dev
pnpm typecheck
pnpm lint
pnpm test:frontend
pnpm build
```

Veja [docs/monorepo.md](docs/monorepo.md) para comandos por workspace, geração do contrato GraphQL e deploys.

## SEO e publicação

Consulte [docs/seo.md](docs/seo.md) para configurar Google Analytics, verificar o domínio no Search Console e enviar o sitemap.

# SEO, Google Analytics e Search Console

O Baú de Berries oferece conteúdo em português e inglês nas rotas `/` e `/en`, além do roadmap em `/roadmap` e `/en/roadmap`. Cada página define título, descrição, URL canônica, versões de idioma, prévia social e dados estruturados próprios. O sitemap e o `robots.txt` ficam em `public/`.

O nome público mudou para Baú de Berries. O domínio canônico continua `desenvolvedores-jogos.brunosrz.com` até que um domínio definitivo seja comprado, configurado e redirecionado. Não troque canonical, sitemap ou propriedade do Search Console por um domínio ainda indisponível: prepare o redirecionamento permanente e a verificação da propriedade antes da migração. A estratégia de posicionamento, as consultas prioritárias e as regras de uso da marca estão em [docs/brand-positioning.md](brand-positioning.md).

## Assets de SEO e ilustrações

Execute `pnpm seo:assets` para gerar prévias sociais próprias para cada rota pública e idioma (`public/social-card-{rota}-{pt|en}`) em SVG, PNG e WebP, os ícones PNG e as versões WebP das ilustrações PNG em `public/images/platform/`. Os metadados Open Graph e Twitter apontam para os PNGs correspondentes, compatíveis com leitores de prévias sociais. O PNG é mantido como fonte sem perda; a conversão WebP usa `ffmpeg` com `libwebp` em qualidade 95. A ferramenta de vetores necessária para renderizar os SVGs é `rsvg-convert`.

As ilustrações da interface carregam WebP primeiro e trocam para o PNG correspondente quando a imagem falha, inclusive quando o navegador não suporta WebP. Cada rota pública tem uma arte social localizada; cards incluem a ilustração própria da página ou uma composição vetorial e não reutilizam o hero de outra rota.

## Google Analytics 4

1. Crie uma propriedade GA4 e um fluxo da Web para `https://desenvolvedores-jogos.brunosrz.com`.
2. Copie o ID de medição no formato `G-XXXXXXXXXX`.
3. Configure `VITE_GA_MEASUREMENT_ID` nas variáveis de ambiente de produção e preview da Vercel, e também no ambiente local quando necessário.
4. Faça um novo deploy. Sem um ID válido, o site não carrega Analytics nem mostra o aviso de consentimento.
5. No site, aceite a medição e confirme uma visita em **Relatórios → Tempo real** no GA4. A navegação entre rotas é enviada como `page_view` pelo roteador, sem duplicar a medição automática de carregamento.

A tag e os eventos só são carregados após consentimento afirmativo. A escolha é salva no navegador; o atalho **Privacidade** permite reabri-la. A implementação não habilita armazenamento para anúncios. Antes de ativar Analytics para visitantes, publique também um aviso de privacidade adequado à operação da comunidade e aos serviços efetivamente usados.

## Google Search Console

1. Crie uma propriedade de **domínio** para `desenvolvedores-jogos.brunosrz.com` no Search Console.
2. O Google fornecerá um registro DNS TXT exclusivo. Adicione esse valor no provedor DNS do domínio e conclua a verificação no Search Console. Não invente nem reutilize tokens de exemplo.
3. Se não tiver acesso ao DNS, crie uma propriedade de prefixo de URL e configure o token de meta tag fornecido pelo Google como `VITE_GOOGLE_SITE_VERIFICATION` na Vercel. Essa variável é pública no HTML gerado e serve apenas para verificação.
4. Depois que a propriedade estiver verificada e o deploy estiver no domínio de produção, envie `https://desenvolvedores-jogos.brunosrz.com/sitemap.xml` em **Sitemaps**.
5. Use **Inspeção de URL** para testar a home e cada idioma do roadmap. Solicite indexação quando a URL estiver publicada e acessível.

## Checklist antes de publicar

- Confirme que a rota `/roadmap` responde com sucesso em produção; uma URL de preview não substitui o domínio canônico.
- Confirme que títulos, descrições, canonical, `hreflang`, Open Graph e Twitter variam por página e idioma no HTML renderizado no servidor.
- Abra `https://desenvolvedores-jogos.brunosrz.com/robots.txt` e `https://desenvolvedores-jogos.brunosrz.com/sitemap.xml` após o deploy.
- Valide os dados estruturados com o teste de resultados avançados e os previews sociais nas ferramentas das respectivas plataformas.
- Acompanhe cobertura, consultas, cliques e páginas indexadas no Search Console; revise conteúdo e links internos à medida que o site evoluir.

## O que não pode ser garantido por configuração

Metadados e sitemap ajudam os mecanismos de busca a entender e descobrir as páginas, mas não garantem indexação, posição, snippet ou resultado avançado. O Google escolhe títulos e snippets e pode levar tempo para rastrear alterações. Conteúdo útil, páginas acessíveis, desempenho e referências externas continuam influenciando a descoberta e a classificação.

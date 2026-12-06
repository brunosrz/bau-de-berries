# Materiais da marca

Os SVGs mantêm textos, fundos e composição editáveis; uma ilustração raster transparente do baú é encaixada neles para gerar os PNGs finais. Os banners divulgam a comunidade atual; nenhum anuncia fórum, loja ou publicadora já disponíveis.

O baú contém apenas moedas Berries. A frase “O tesouro somos nós” fala dos devs e da comunidade; ela não representa pessoas guardadas dentro do baú.

## Marca

![Marca quadrada do Baú de Berries](../public/brand/bau-de-berries-marca.png)

![Assinatura horizontal do Baú de Berries](../public/brand/bau-de-berries-logo.png)

Fontes vetoriais: [marca quadrada](../public/brand/bau-de-berries-marca.svg) · [assinatura horizontal](../public/brand/bau-de-berries-logo.svg).

Avatar quadrado para o grupo do WhatsApp: [PNG 512 × 512](../public/brand/whatsapp-grupo.png) · [SVG](../public/brand/whatsapp-grupo.svg).

Ilustração raster original do baú com moedas, incorporada pelas composições SVG: [PNG transparente](../public/brand/banners/assets/bau-de-berries-bau.png).

## Banners de campanha

Arquivos em SVG e PNG, todos com 1200 × 630 px:

### Feira de Mundos

![Feira de Mundos](../public/brand/banners/01-feira-de-mundos.png)

### Pixelaria

![Pixelaria](../public/brand/banners/02-pixelaria.png)

### Oficina de Jogos

![Oficina de Jogos](../public/brand/banners/03-oficina-de-jogos.png)

### Mapa de Aventuras

![Mapa de Aventuras](../public/brand/banners/04-mapa-de-aventuras.png)

### Arcade Noturno

![Arcade Noturno](../public/brand/banners/05-arcade-noturno.png)

### Colheita Cósmica

![Colheita Cósmica](../public/brand/banners/06-colheita-cosmica.png)

### Impressão Independente

![Impressão Independente](../public/brand/banners/07-impressao-independente.png)

### Mundos em Construção

![Mundos em Construção](../public/brand/banners/08-mundos-em-construcao.png)

### Bazar de Criadores

![Bazar de Criadores](../public/brand/banners/09-bazar-de-criadores.png)

### Festival de Jogos

![Festival de Jogos](../public/brand/banners/10-festival-de-jogos.png)

Os arquivos-fonte ficam em `public/brand/`. Para editar textos, paletas ou estilos, ajuste `utils/generate_seo_assets.py` e rode `pnpm seo:assets`; SVGO aplica formatação aos SVGs no pre-commit. Cada SVG de banner referencia a ilustração transparente em `public/brand/banners/assets/`; o PNG ao lado é a arte composta pronta para publicação.

# Materiais da marca

Os SVGs mantêm textos, fundos e composição editáveis; ilustrações raster transparentes são encaixadas neles para gerar os PNGs finais. Os banners divulgam a comunidade atual; nenhum anuncia fórum, loja ou publicadora já disponíveis.

Os SVGs da logo e do favicon incluem a ilustração do baú dentro do próprio arquivo para funcionar também quando o navegador os carrega como imagem. A versão otimizada de 384 px está em `public/brand/banners/assets/bau-de-berries-bau-mark.png`; o PNG original em tamanho maior continua preservado.

Cada um dos dez banners tem um PNG transparente próprio, incorporado ao SVG que define texto, cores e composição. Os arquivos finais em SVG e PNG estão listados abaixo; os briefings e textos estão no [plano de arte dos banners](banner-art-direction.md).

O baú contém apenas moedas Berries. A frase “O tesouro somos nós” fala dos devs e da comunidade; ela não representa pessoas guardadas dentro do baú.

## Marca

![Marca quadrada do Baú de Berries](../public/brand/bau-de-berries-marca.png)

![Assinatura horizontal do Baú de Berries](../public/brand/bau-de-berries-logo.png)

Fontes vetoriais: [marca quadrada](../public/brand/bau-de-berries-marca.svg) · [assinatura horizontal](../public/brand/bau-de-berries-logo.svg).

Avatar quadrado para o grupo do WhatsApp: [PNG 512 × 512](../public/brand/whatsapp-grupo.png) · [SVG](../public/brand/whatsapp-grupo.svg).

Ilustração raster original do baú com moedas Berries, usada somente na marca, no avatar e nos favicons: [PNG transparente](../public/brand/banners/assets/bau-de-berries-bau.png).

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

Os SVGs e PNGs transparentes ficam em `public/brand/`. Os dez assets próprios são `01-feira-de-mundos.png`, `02-controle-pixel.png`, `03-dev-gato-cafe.png`, `04-mapa-de-prototipo.png`, `05-arcade-gameplay.png`, `06-pet-jogo-cozy.png`, `07-impressao-independente.png`, `08-build-low-poly.png`, `09-mesa-de-criacao.png` e `10-comunidade-festival.png`, dentro de `public/brand/banners/assets/`. Para editar textos, paletas ou estilos, ajuste `utils/generate_seo_assets.py` e rode `pnpm seo:assets`; SVGO aplica formatação aos SVGs no pre-commit.

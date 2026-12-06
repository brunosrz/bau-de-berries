# Plano de rebrand do Baú de Berries

**Status:** proposta para alinhamento; ainda não é especificação visual aprovada.

## Por que o rebrand atual parece fraco

O PR atual estabelece o nome, o baú como símbolo e uma coleção de peças de divulgação. A experiência do site, porém, ainda parece a mesma marca anterior com uma nova assinatura:

- A home mantém o mesmo fundo quase preto, tipografia, composição do hero e linguagem de gradiente que já existiam.
- A marca aparece principalmente no texto do cabeçalho, no favicon e em nomes de arquivos. O baú ainda não organiza a linguagem visual das páginas.
- As dez ilustrações novas estão reunidas como banners de campanha; elas não criam, por si só, uma experiência de marca consistente dentro da home e das páginas de produto.
- Home, loja, fórum, Compilado e podcast reaproveitam padrões genéricos de landing page. A loja, que deve ser o produto de maior destaque, ainda não tem uma linguagem de vitrine.
- As páginas não contam a jornada completa que diferencia o projeto: dev cria, encontra apoio, publica, é descoberto por jogadores e pode crescer com a comunidade.

Isso explica a sensação de que o rebrand trocou nome e ícone sem mudar a identidade do site.

## O que já está decidido

- O nome do grupo, do site e da loja é **Baú de Berries**.
- “Berries” remete às moedas Beli de _One Piece_. A referência inspira o conceito, mas o desenho da marca deve ser original, sem reproduzir personagens, logos ou a moeda oficial.
- O baú contém somente moedas. **As pessoas e os devs são o tesouro**; não devem aparecer dentro do baú.
- A loja é a estrela do produto: publicar não terá custo; cada dev poderá escolher o preço ou disponibilizar de graça, e usuários poderão contribuir com o valor que quiserem.
- O projeto é open source e tem objetivo comercial. A receita da loja será reinvestida na comunidade, em game jams e na operação do serviço.
- A ambição inclui apoiar, financiar, divulgar e futuramente publicar jogos brasileiros em outras lojas e plataformas. Isso é uma visão futura, não uma capacidade que o site deve anunciar como já ativa.
- A marca deve contar histórias por meio de artes próprias e variadas. O baú não precisa aparecer em cada banner.
- Dashboard e publicação são áreas internas da loja ou do fórum; não são páginas públicas independentes.
- As seções de membros permanecem textuais, sem fotos de perfil. Os perfis atuais são exemplos até o Bruno substituir o conteúdo.

## Direção estratégica proposta

### Posicionamento

**Baú de Berries é a casa onde jogos independentes brasileiros encontram jogadores, apoio e espaço para crescer — e onde quem cria encontra outras pessoas que também estão criando.**

Essa proposta põe a loja no centro da ambição, sem apagar a comunidade que dá sentido ao projeto. O fórum cria convivência e troca; a loja transforma descoberta em apoio direto; o Compilado e o podcast ajudam a dar contexto e alcance; a futura atuação como publisher amplia esse caminho.

### História que o site deve contar

1. Alguém tem uma ideia e começa a criar um jogo.
2. Encontra outras pessoas desenvolvedoras, troca conhecimento e mostra o processo.
3. Publica o jogo ou asset sem custo e escolhe como quer cobrar.
4. Jogadores descobrem o trabalho, compram ou contribuem com o criador.
5. Projetos com potencial podem receber apoio e divulgação maiores no futuro.

O usuário deve entender esse percurso ao navegar pela home; cada página deve representar uma etapa real dele, não apenas repetir um hero e um botão.

### Mensagem central

Manter **“O tesouro somos nós”** como assinatura emocional. Usar uma mensagem funcional complementar para explicar a proposta da loja, por exemplo **“Jogos brasileiros, feitos por quem cria.”** A redação final precisa ser validada antes de atualizar os textos públicos.

## Sistema de identidade proposto

### Símbolo e assinatura

- Manter o baú aberto com moedas como símbolo da marca, refinando sua leitura em tamanhos pequenos sem criar outra ilustração para o favicon.
- Criar versões horizontal, empilhada, quadrada, monocromática e reduzida da assinatura, todas derivadas do mesmo desenho mestre.
- Separar o símbolo institucional dos assets narrativos. Usar o baú quando a mensagem tratar de marca, apoio ou coleção; usar cenas de devs, jogos e ferramentas quando a página tratar do trabalho e das pessoas.
- Tratar “O tesouro somos nós” como frase de campanha, não como texto obrigatório junto de todo logo.

### Gramática visual

Usar o imaginário de tesouro como linguagem editorial, não como fantasia pirata em toda a interface. Elementos possíveis: moedas autorais como marcadores, etiquetas de coleção, mapas de descoberta, carimbos de curadoria, trilhas entre projeto e jogador, molduras inspiradas em caixas e detalhes de madeira ou papel. Cada elemento deve ajudar a localizar, descobrir ou apoiar um jogo.

Evitar caveiras, mapas genéricos de pirata, excesso de brilho dourado, moedas repetidas em toda seção, estética de cassino e ilustrações cheias de objetos sem uma história clara.

### Cor

O conjunto atual é dominado por preto, gradientes roxo/rosa e dourado. A proposta é evoluí-lo para tokens com função clara, e não apenas trocar os valores dos gradientes:

| Papel              | Referência inicial           | Uso proposto                                     |
| ------------------ | ---------------------------- | ------------------------------------------------ |
| Fundo de navegação | Ameixa quase preta `#151116` | Estrutura principal e áreas de leitura           |
| Tesouro            | Dourado `#F1BD5B`            | Preço, apoio, descoberta e destaques da loja     |
| Berries            | Coral/rosa `#D95C85`         | Identidade, chamadas editoriais e estados ativos |
| Comunidade         | Ciano/verde-água             | Conversa, ajuda e participação                   |
| Papel              | Marfim quente                | Superfícies editoriais, fichas e conteúdo longo  |
| Criação            | Violeta                      | Ferramentas, processo e imaginação               |

Esses valores são pontos de partida. Antes de aplicar, conferir contraste, hierarquia e aparência em celular e desktop. A cor do hero deve ser um campo de luz ligado à página, como já funciona no Sobre nós; não deve virar um gradiente idêntico repetido sem intenção.

### Tipografia e forma

- Manter Space Grotesk como candidata para títulos e interface enquanto os layouts são redesenhados; avaliar uma fonte editorial complementar para Compilado e conteúdo longo.
- Reservar DM Mono a códigos de seção, metadados e pequenos rótulos. Não transformar parágrafos em texto técnico ou caixa alta.
- Definir escalas de título, largura de leitura, raio de cards, bordas e estados interativos em tokens reutilizáveis.
- Manter o tilt de 6° como detalhe de arte nos assets em que reforça profundidade. Não inclinar textos, preços, botões ou controles que prejudiquem leitura e precisão.

## Expressão por produto e página

| Área      | Papel na marca                                    | Direção de experiência                                                                                | Arte principal                                                                              |
| --------- | ------------------------------------------------- | ----------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------- |
| Home      | Apresentar a jornada e levar à loja               | Hero próprio; vitrine em destaque; depois comunidade, Compilado, podcast e Sobre nós                  | Dev no computador com jogo próprio, café ou pet em cena íntima                              |
| Loja      | Produto principal: descoberta e apoio a criadores | Vitrine editorial, coleções, filtros e fichas que deixam preço, gratuidade e apoio fáceis de entender | Jogador descobrindo ou apoiando um jogo independente; sem simular catálogo real inexistente |
| Fórum     | Troca de conhecimento e processo                  | Conversas, projetos em andamento e ajuda organizados como oficina comunitária                         | Devs conversando diante de um protótipo ou caderno                                          |
| Compilado | Curadoria semanal de Bruno                        | Ritmo de revista: destaques, lançamentos, notícias e recomendação                                     | Caderno editorial, recortes e capa semanal                                                  |
| Podcast   | Vozes, gameplay e entrevistas                     | Tratamento de programa autoral ligado ao Compilado                                                    | Microfone, controles e tela de gameplay original                                            |
| Sobre nós | Pessoas e propósito                               | Preservar a página atual como história da equipe e manifesto, alinhada à nova identidade              | Ilustração de comunidade; perfis individuais seguem textuais                                |
| Roadmap   | Transparência sobre planos e entregas             | Cabeçalho e conteúdo textual, sem hero, conforme definido                                             | Sem asset decorativo obrigatório                                                            |

Dashboard e publicação aparecem dentro dos fluxos autenticados de cada produto, não nesta lista de páginas públicas.

## Papel das artes existentes

Os dez assets e banners do PR devem ser preservados como biblioteca de campanha. A integração do site deve selecionar uma arte para a mensagem de cada página, em vez de colocar todos os banners em sequência ou repetir a mesma composição. Antes da seleção, conferir cada arte em tamanho real, mobile e card social; se uma imagem não sustentar a história proposta, produzir uma substituta própria para aquela rota.

Inventário atual:

| Tema                      | Asset                       |
| ------------------------- | --------------------------- |
| Feira de mundos e gêneros | `01-feira-de-mundos`        |
| Controle em pixel art     | `02-controle-pixel`         |
| Dev, café e gato          | `03-dev-gato-cafe`          |
| Planejamento no papel     | `04-mapa-de-prototipo`      |
| Arcade e gameplay         | `05-arcade-gameplay`        |
| Pet e jogo aconchegante   | `06-pet-jogo-cozy`          |
| Arte de jogo independente | `07-impressao-independente` |
| Mundo em construção       | `08-build-low-poly`         |
| Mesa multidisciplinar     | `09-mesa-de-criacao`        |
| Comunidade reunida        | `10-comunidade-festival`    |

## Linguagem e conteúdo

- Falar de jogos, pessoas criadoras e descoberta. Evitar descrever infraestrutura em mensagens de marketing: R2, S3, Markdown, HTML e CSS pertencem à documentação de produto ou técnica.
- Dar à loja chamadas concretas: descobrir jogos, encontrar assets, publicar sem custo, escolher o preço e apoiar quem criou.
- Não prometer vendas, público, financiamento ou publicação em plataformas externas como resultados garantidos.
- Nas páginas ainda sem produto funcional, seguir a regra de lançamento definida pelo projeto: a apresentação pública oficial só ocorre quando o conjunto anunciado estiver pronto. Previews privados podem ser tratados como protótipos; não alterar roadmap ou aviso de privacidade para fingir que recursos já estão operacionais.
- Manter textos em português e inglês com a mesma intenção e evitar tradução literal de expressões brasileiras.

## Etapas de trabalho

### 1. Alinhar a plataforma de marca

Confirmar posicionamento, público prioritário, promessa da loja, papel da comunidade e intensidade da referência de tesouro/aventura. Entrega: decisões aprovadas neste documento e revisão de `docs/brand-positioning.md`.

### 2. Fechar a identidade visual

Criar moodboard e estudos da assinatura, paleta, tipografia, texturas, ícones, fundos de hero e tratamento de ilustração. Testar a marca em favicon, avatar do WhatsApp, cabeçalho, card de produto, banner social e tela de celular antes de escolher uma direção.

### 3. Desenhar a experiência da home

Fazer wireframe e protótipo de alta fidelidade com loja em primeiro plano. Definir ordem das seções, CTA de cada etapa, conteúdo das fichas de produto e como fórum, Compilado e podcast se conectam à jornada.

### 4. Desenhar cada página de produto

Preparar uma página por vez com hero, fundo colorido próprio, arte específica, conteúdo abaixo do hero e estados mobile. Roadmap continua textual. Dashboard permanece dentro dos produtos.

### 5. Aplicar, localizar e revisar

Implementar tokens e componentes compartilhados, integrar assets próprios e atualizar textos Paraglide, SEO e cards sociais. Revisar em português e inglês, desktop e celular, com foco em leitura, contraste, tempo de carregamento e coerência da narrativa.

### 6. Preparar a publicação da marca

Revisar favicon, manifestos, logo social, imagens OG/Twitter, nome de perfil e avatar do WhatsApp. Migrar o domínio e canonical somente quando o domínio definitivo estiver comprado e configurado.

## Critérios para considerar o rebrand concluído

- A identidade é reconhecível sem depender do nome escrito ou do favicon.
- A home deixa claro que a loja é o produto principal e mostra como devs e jogadores se beneficiam.
- Cada página tem uma história visual própria, mas compartilha o mesmo sistema de marca.
- O baú é uma assinatura usada com intenção; as artes não são variações do mesmo baú.
- Nenhum texto de marketing expõe decisões de infraestrutura ou formatos de conteúdo.
- Nenhuma página sugere que dashboard, pagamentos, fórum ou loja estejam disponíveis antes da hora.
- O sistema funciona em português e inglês, com layouts testados em celular e desktop.
- Banners, favicons, logos e assets têm fonte e resolução adequadas para os destinos em que aparecem.

## Decisões para fechar antes do próximo desenho

1. A proposta de posicionamento acima representa a ambição do Baú de Berries ou deve enfatizar ainda mais a futura publisher?
2. O imaginário de tesouro deve aparecer só em detalhes de interface e marca, ou também orientar cenários e ilustrações?
3. A paleta deve continuar escura como padrão do site, ou devemos explorar uma identidade mais clara/editorial para loja e Compilado?
4. A assinatura “O tesouro somos nós” continua como frase principal, com uma segunda frase funcional dedicada à loja?

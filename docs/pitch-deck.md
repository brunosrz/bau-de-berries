# Pitch do ecossistema Baú de Berries

O arquivo [pitch-ecossistema-bau-de-berries.pptx](pitch-ecossistema-bau-de-berries.pptx) é uma apresentação PowerPoint editável com 19 slides. Os textos, diagramas, formas e cores são elementos nativos do PowerPoint; as ilustrações são imagens do próprio site.

O conteúdo apresenta a visão do ecossistema, público, problema a validar, site, rede social/rede social, identidade compartilhada, loja, arquitetura, segurança, sustentabilidade, estado atual, estratégia de validação e roadmap. Recursos em construção ou planejados aparecem identificados como tais. O material não presume métricas, metas ou datas de lançamento.

## Regenerar

Na raiz do repositório, com `uv` instalado:

```bash
scons pitch
```

O comando instala as dependências isoladas listadas em `utils/requirements-pitch.txt`, lê as ilustrações de `apps/web/public/` e grava o PPTX em `docs/pitch-ecossistema-bau-de-berries.pptx`. Para escolher outro arquivo:

```bash
uv run --no-project --with-requirements utils/requirements-pitch.txt \
  python utils/generate_pitch_deck.py --output /caminho/saida.pptx
```

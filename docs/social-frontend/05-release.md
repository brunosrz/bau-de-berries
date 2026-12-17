# 5. Integração e validação final

## Trabalho

- Revisar a matriz de capacidades e rastrear cada fluxo até operações e testes da API Rust. Diferenciar recurso disponível, parcial e fora do produto.
- Validar SSR, hidratação, acessibilidade, navegação móvel, pt/en, contraste, performance e SEO por rota.
- Auditar licenças em `social-app/LICENSE` e `ASSETS.md`. Preservar avisos MIT quando reutilizar código e substituir marcas, ícones e ilustrações sem licença de redistribuição por recursos próprios.
- Executar testes de integração e regressão com API local, inclusive sessão compartilhada entre site, loja e social.
- Verificar build Nitro/Vercel, previews ligados à API correspondente e deploy independente do social. Manter domínio público `social.baudeberries.com`.
- Registrar resultados e limitações antes de retirar componentes antigos.

## Aceite

`pnpm check`, `pnpm i18n:check`, `pnpm typecheck`, `pnpm lint`, testes pertinentes e build do social aprovados. Validar preview com visitante e usuário autenticado.

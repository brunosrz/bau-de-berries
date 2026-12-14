---
name: lgpd
description: Assess or implement privacy notices, personal-data handling, cookie consent, data-subject requests, and privacy controls under Brazilian LGPD and relevant international privacy laws.
metadata:
  short-description: LGPD and privacy implementation
---

# LGPD e privacidade em produtos digitais

Use esta skill ao criar ou revisar aviso de privacidade, cookies, consentimento, analytics, formulários, contas, comunidades, marketplaces ou fluxos para exercer direitos de titulares.

## Princípios de trabalho

- Pesquise a redação vigente da lei e orientações oficiais da jurisdição relevante antes de afirmar obrigações. Comece pelos materiais oficiais em [referências e checklist](references/privacy-law-and-product-checklist.md); confira datas, alterações e regulamentações recentes.
- Mapeie finalidades, dados, titulares, agentes, destinatários, armazenamento, retenção, transferências, base legal e canal de direitos. Não invente práticas, fornecedores, prazos ou controles técnicos; inspecione o produto e confirme dados que não estejam no código.
- Não trate “consentimento geral” como uma autorização legal única para finalidades distintas. Pode existir um centro único de preferências, mas mantenha escolhas granulares quando consentimento for a base aplicável, rejeição tão fácil quanto aceitação, revogação simples e funções necessárias separadas. Não use consentimento para tratamentos que precisam de outra base legal.
- Diferencie aviso de privacidade, escolha de cookies, termos, consentimento para uma finalidade, aviso de risco, autorização para conteúdo e preferências de marketing. Uma confirmação de leitura não deve ser apresentada como consentimento para finalidades alheias.
- Considere interfaces, textos e direitos em cada idioma e região efetivamente atendida. Para os EUA, verifique leis estaduais e sinais de opt-out aplicáveis; não afirme que há uma lei federal abrangente única nem que GPC tem o mesmo efeito em todas as jurisdições.
- Não declare “100% compliant”, certificação ou garantia de conformidade. Explique pressupostos, lacunas e mudanças futuras; encaminhe decisões jurídicas de alto impacto ou fatos incertos para revisão profissional.
- Minimize coleta, retenção e compartilhamento. Não coloque segredos ou dados pessoais em logs, commits, exemplos, analytics ou conteúdo público. Dê um caminho privado e acessível para pedidos de titulares e evite coletar prova de identidade excessiva.

## Fluxo de implementação

1. Inspecione código, configuração, provedores, conteúdo enviado a terceiros, scripts e roadmap. Separe o que existe do que é apenas planejado.
2. Faça inventário por finalidade e categoria. Identifique base legal e direitos associados em vez de presumir consentimento para tudo.
3. Escreva um aviso claro com controlador/responsável e contato, dados, propósitos, destinatários, transferências, retenção, direitos, cookies e mudanças previstas.
4. Implemente controles no ponto da coleta: scripts não essenciais só após a escolha exigida; escolhas acessíveis, não pré-marcadas, persistência/versionamento, revogação e registro proporcional. Reconheça sinais legais de opt-out aplicáveis sem sobrescrever preferência mais protetiva.
5. Se produto futuro incluir rede social ou marketplace, planeje separadamente perfis, conteúdo público, mensagens, moderação, denúncias, remoção, idade, vendedores, pagamentos, repasses, tributos, fraude, propriedade intelectual, provedores, retenção e transferências; publique os detalhes antes do lançamento.
6. Verifique idioma, contraste, teclado/leitor de tela, comportamento sem scripts/armazenamento e o bloqueio real de requisições opcionais antes da escolha. Atualize documentação e política de privacidade quando os fluxos ou fornecedores mudarem.

## Referências

Consulte [referências legais e checklist para comunidade e marketplace](references/privacy-law-and-product-checklist.md) quando precisar de artigos, orientação de cookies, opt-out dos EUA ou cuidados para recursos planejados.

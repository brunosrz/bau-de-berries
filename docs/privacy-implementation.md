# Implementação de privacidade

O aviso público está em `/privacy` e `/en/privacy`. O centro persistente é `src/components/PrivacyConsent.tsx`; mantenha a preferência `analytics` isolada, carregue GA4 só depois da autorização e envie apenas um page view por rota. A escolha é salva como `desenvolvedores-privacy-preferences-v1` no `localStorage`.

O controle atual contempla somente armazenamento necessário para lembrar a escolha e analytics opcional. Não há categorias de publicidade, personalização ou venda/compartilhamento no produto atual. Uma nova categoria exige inventário, texto por idioma, escolha própria quando necessária, controle técnico que realmente a bloqueie e atualização do aviso.

O convite do WhatsApp é precedido por uma confirmação independente de visibilidade do telefone e perfil. Isso não altera preferências de cookies e não afirma controlar o tratamento da Meta.

O site hoje não oferece contas, fórum ou marketplace. Antes de publicar qualquer um deles, refaça o inventário de dados e atualize o aviso, os controles, contratos com fornecedores, retenção, exercício de direitos, segurança, transferências, moderação e regras para menores/vendedores/pagamentos. A lista de requisitos está em `skills/lgpd/references/privacy-law-and-product-checklist.md`.

O texto e a implementação são uma base de transparência e privacidade desde a concepção; não representam certificação ou garantia de conformidade em todas as jurisdições. Reveja a lei e o fluxo atual antes de cada lançamento.

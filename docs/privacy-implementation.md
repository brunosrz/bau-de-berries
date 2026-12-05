# Implementação de privacidade

O aviso público está em `/privacy` e `/en/privacy`. O centro persistente é `src/components/PrivacyConsent.tsx`; mantenha a preferência `analytics` isolada, carregue GA4 só depois da autorização e envie apenas um page view por rota. A escolha é salva como `desenvolvedores-privacy-preferences-v1` no `localStorage`.

O controle atual contempla somente armazenamento necessário para lembrar a escolha e analytics opcional. Não há categorias de publicidade, personalização ou venda/compartilhamento no produto atual. Uma nova categoria exige inventário, texto por idioma, escolha própria quando necessária, controle técnico que realmente a bloqueie e atualização do aviso.

O convite do WhatsApp é precedido por uma confirmação independente de visibilidade do telefone e perfil. Isso não altera preferências de cookies e não afirma controlar o tratamento da Meta.

O roadmap prevê login com Google ou GitHub, fórum público para leitura, dashboard, publicação de posts e produtos, loja de jogos e assets, armazenamento de arquivos, compilado semanal e podcast. Nenhum desses recursos está ativo no produto atual. Antes de lançar autenticação, refaça o inventário para cobrir dados de perfil, escopos dos provedores OAuth, segurança de conta, retenção e transferências. Antes do fórum, defina visibilidade de posts e perfis, moderação, denúncia, edição e remoção. Antes da loja, mapeie dados de compradores e vendedores, direitos/licenças dos arquivos, pagamentos, doações, repasses, tributos, fraude, disputas, taxas e provedores de armazenamento. Para conteúdo em HTML/CSS, defina limites e proteções contra execução de conteúdo inseguro. Reveja o aviso, os controles, contratos com fornecedores, exercício de direitos, segurança e regras para menores antes de cada lançamento. A lista de requisitos está em `skills/lgpd/references/privacy-law-and-product-checklist.md`.

O texto e a implementação são uma base de transparência e privacidade desde a concepção; não representam certificação ou garantia de conformidade em todas as jurisdições. Reveja a lei e o fluxo atual antes de cada lançamento.

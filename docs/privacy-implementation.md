# Implementação de privacidade

O aviso público está em `/privacy` e `/en/privacy`. O centro persistente é `apps/web/src/components/PrivacyConsent.tsx`; mantenha a preferência `analytics` isolada, carregue GA4 só depois da autorização e envie apenas um page view por rota. A escolha é salva como `desenvolvedores-privacy-preferences-v1` no `localStorage`.

O controle atual contempla somente armazenamento necessário para lembrar a escolha e analytics opcional. Não há categorias de publicidade, personalização ou venda/compartilhamento no produto atual. Uma nova categoria exige inventário, texto por idioma, escolha própria quando necessária, controle técnico que realmente a bloqueie e atualização do aviso.

O convite do WhatsApp é precedido por uma confirmação independente de visibilidade do telefone e perfil. Isso não altera preferências de cookies e não afirma controlar o tratamento da Meta.

A rede social oferece leitura pública sem conta, publicação imediata e comentários em Markdown, denúncias para moderação, envio de imagens, e cadastro/login por e-mail e senha com confirmação de endereço, Google e GitHub. O Rust Worker armazena contas, hashes de senha, sessões, tokens de confirmação temporários, publicações, comentários, metadados de imagens e denúncias em D1; imagens são armazenadas no R2 pelo binding `OBJECTS`. Tokens de confirmação são armazenados como hashes, expiram em 15 minutos e são consumidos uma vez. Para entregar a confirmação, o Worker envia ao Resend o endereço de e-mail e a mensagem com o link de uso único. Sessões duram 30 dias e usam cookie HttpOnly/Secure/SameSite=Lax e token CSRF para mutações. OAuth solicita perfil básico; a rede social não pede e-mail ao Google/GitHub. O endereço de e-mail confirmado é usado para autenticação e não aparece publicamente. Publicações e comentários exibem publicamente nome e texto, além de avatar opcional. Imagens enviadas ficam privadas e acessíveis apenas à conta até serem anexadas a uma publicação pública; então o endpoint da API as serve para qualquer visitante. Ao solicitar uma imagem publicada, o navegador compartilha o endereço IP com a Cloudflare. O seletor aceita PNG, JPEG, WebP e AVIF de até 5 MiB por arquivo; o Worker valida a assinatura real do arquivo e ignora o nome recebido para criar a chave R2. Os avatares autorizados carregam diretamente de hosts externos (`lh3.googleusercontent.com`, `avatars.githubusercontent.com` ou `github.com`); ao solicitar a imagem, o navegador compartilha o endereço IP do visitante com o host. Motivos de denúncias e identidade de quem denuncia não são públicos. Pedidos de correção/remoção são recebidos no contato privado publicado. A administração global tem papéis `member`, `moderator` e `site_admin`, permissões persistidas no D1, herança de papéis e auditoria de concessões/revogações; decisões verificam estado da conta, propriedade e estado do recurso no backend. A interface ainda pede declaração de 16 anos; a interface pede declaração de 16 anos ou mais. Revise retenção real, bases legais e medidas aplicáveis a menores antes de ampliar o lançamento. A lista de requisitos está em `skills/lgpd/references/privacy-law-and-product-checklist.md`.

O texto e a implementação são uma base de transparência e privacidade desde a concepção; não representam certificação ou garantia de conformidade em todas as jurisdições. Reveja a lei e o fluxo atual antes de cada lançamento.

## Aplicativo nativo Social

O app Expo usa a mesma API de conta e os mesmos dados públicos e controles de
autorização da web. O seletor nativo permite escolher imagens para publicação.
Links de vídeo são abertos em uma visualização incorporada somente após a ação
do usuário; a conexão então compartilha o endereço IP com o serviço de vídeo.
A revisão de textos públicos e das permissões de cada plataforma deve acompanhar
qualquer mudança nos dados coletados ou nos fornecedores.

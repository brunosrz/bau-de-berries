# Produto: Loja Baú de Berries

## Objetivo

Oferecer uma experiência de descoberta de jogos e projetos da comunidade dentro do ecossistema Baú de Berries. A loja é um app independente em `apps/loja`, publicado em `loja.baudeberries.com`, e usa a conta central do site.

## Experiência

- Catálogo público, busca, páginas de detalhes e coleções pessoais.
- Carrinho e lista de desejos com estado claramente associado à conta.
- Biblioteca e painel da loja após autenticação.
- Primitivos acessíveis do Radix e layout responsivo herdado do frontend MIT `Robotbino/gameStore`.
- A navegação de login e cadastro leva ao site principal e retorna à loja após autenticação.

## Estado da integração

O frontend mantém os contratos de serviço do projeto de origem enquanto o backend Rust recebe os recursos comerciais. No estado deste PR, a API compartilhada não implementa catálogo, lista de desejos, biblioteca, pedidos nem checkout. Essas telas não devem ser anunciadas como operações de compra disponíveis.

O checkout herdado é apenas uma demonstração visual e não movimenta dinheiro. Não se coletam nem se enviam dados de cartão. A ativação de compras depende de decisões de produto, integração de pagamento compatível e implementação dos recursos correspondentes no backend.

## Identidade

Existe uma conta por pessoa em todos os apps Baú de Berries. Credenciais, verificação de e-mail, perfil, preferências e papéis globais ficam no site principal; a loja não cria usuários nem mantém credenciais próprias.

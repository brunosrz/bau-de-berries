# Design da Loja

## Direção visual

A aplicação preserva o layout, a hierarquia visual, as animações e os breakpoints do frontend MIT `Robotbino/gameStore`, com identidade textual Baú de Berries. Componentes são adaptados ao padrão React e Tailwind do monorepo; diálogos e menus usam Radix UI com os estilos existentes.

## Regras de interface

- O catálogo é público; conta é exigida apenas para ações pessoais.
- Login e cadastro são serviços do site principal e não têm formulários duplicados na loja.
- Elementos de administração dependem de sessão válida e do papel global `site_admin`; o backend continua sendo a autoridade final.
- Estados sem API comercial devem explicar a indisponibilidade sem sugerir compra ou cobrança concluída.
- Alvos interativos devem manter navegação por teclado, foco visível e rótulos acessíveis.
- Layout deve funcionar em telas estreitas e largas; não se introduz uma paleta alternativa à marca do projeto.

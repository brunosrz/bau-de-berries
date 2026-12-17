# 3. Perfis e descoberta

## Referências

`src/screens/Profile`, `Search`, `Feeds`, `List` e consultas de perfil, seguidores e busca em `src/state/queries`.

## Trabalho

- Implementar perfil público, edição vinculada à conta Baú, avatar e capa, contagens e abas suportadas pelo backend.
- Adicionar seguir/deixar de seguir, bloqueio e silenciamento, listas paginadas de seguidores e seguindo.
- Construir busca de pessoas e publicações com filtros, debounce, cancelamento de consultas e URLs compartilháveis.
- Integrar feeds salvos, listas e recomendações conforme capacidades reais da API; registrar contratos faltantes antes de habilitar a interface.
- Definir SEO para perfis públicos, canonical e cartões sociais sem indexar dados privados.

## Aceite

Testar perfil inexistente, alteração concorrente de relação, busca vazia, paginação, falhas e permissões. Validar navegação por teclado e leitura pública.

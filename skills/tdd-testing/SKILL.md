# Testes TDD e regressão na Vectora

## Quando usar

Use ao corrigir defeitos, adicionar comportamento, alterar contratos ou refatorar lógica observável.

## Ciclo de trabalho

1. Identifique o contrato observável e os casos válidos, inválidos e de borda antes de mudar a implementação.
2. Para bugs, escreva primeiro um teste que reproduza a falha. Para comportamento novo, cubra ao menos um caminho feliz e um caminho de erro relevante.
3. Execute o teste novo e confirme que falha pela razão esperada; então implemente a menor mudança que o faça passar.
4. Inclua regressões para invariantes afetadas, falhas de dependências e transições importantes de estado. Teste resultados observáveis, não detalhes de implementação desnecessários.
5. Refatore com os testes verdes e rode os checks do escopo alterado. Não reduza assertions nem transforme falhas em skips para obter um resultado verde.

## Padrões do repositório

- Python: `pytest`, fixtures tipadas e `uv run pytest <caminho-do-teste> -q`. O `pyproject.toml` exclui testes marcados como `live` da execução padrão; consulte o marcador antes de classificar um teste como executado.
- TypeScript/React: Vitest e Testing Library conforme os testes próximos ao código; rode `pnpm --dir frontend exec vitest run <arquivo-ou-filtro>`.
- Tipagem faz parte do teste: rode `uv run ty check backend tests` para Python e `pnpm --dir frontend run typecheck` e/ou `pnpm --dir frontend run electron:typecheck` para TypeScript.
- Para `.github/workflows/`, cubra sucesso, falhas relevantes e efeitos colaterais com `tests/unit/test_workflow_sim.py` ou `tests/unit/test_release_workflow_simulation.py`; rode ambos conforme `CONTRIBUTING.md`.
- Use mocks apenas nas fronteiras externas. Prefira cenários determinísticos; mantenha testes de integração reais quando o contrato depender da integração.
- Não assuma uma meta universal de cobertura percentual: use os gates e a configuração existentes. Em código alterado, cubra branches de decisão e erros importantes; reporte cobertura somente quando medida.
- Evite `skip`/`xfail`. Se um teste realmente depender de SO, serviço externo ou pré-requisito indisponível, siga as convenções existentes, explique a limitação e não conte o teste como validação aprovada.

## Relato

Informe comandos realmente executados e resultados. Diferencie testes locais, testes ignorados pelo marcador, checks do CI pendentes e falhas ambientais.

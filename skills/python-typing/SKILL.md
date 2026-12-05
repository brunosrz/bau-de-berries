---
name: python-typing
description: Create or modify the repository's Python maintenance scripts under utils/ with clear types, safe input handling, and focused checks.
metadata:
  short-description: Tipagem dos utilitários Python
---

# Python nos utilitários

## Quando usar

Use somente ao criar ou alterar ferramentas Python em `utils/`. O backend do produto será Rust.

## Regras

- Confira a versão Python disponível e os padrões dos scripts existentes antes de adicionar dependências ou configurar uma versão.
- Anote parâmetros e retornos públicos, preserve tipos estreitos e evite `Any` quando `object`, unions ou estruturas explícitas forem suficientes.
- Valide entradas externas e diferencie campo ausente, valor inválido e valor padrão.
- Não introduza Python no runtime do produto ou na API backend sem mudança explícita de arquitetura.
- Não copie configurações ou comandos `uv`, `ty`, `ruff` de outro repositório; primeiro confirme que estão instalados e configurados aqui.

## Verificação

Use `python -m compileall` no script alterado e os hooks/checks configurados neste repositório. Se não houver linter ou typechecker Python instalado/configurado, informe isso em vez de alegar aprovação.

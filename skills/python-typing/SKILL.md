---
name: python-typing
description: Type, validate, and maintain Python utilities or services introduced in this repository without assuming an unconfigured backend toolchain.
metadata:
  short-description: Python typing for project utilities
---

# Tipagem Python

## Quando usar

Use ao alterar scripts Python existentes em `utils/` ou se Python passar a fazer parte do produto. O site não tem backend Python nem configuração atual de `ty`, `ruff` ou pytest; confirme as ferramentas disponíveis antes de prescrever comandos.

## Regras

- Confira a versão e os formatadores/validadores configurados na pasta ou no workflow afetado; não invente Python 3.13, `uv` ou `ty` se não estiverem configurados.
- Anote parâmetros e retornos de funções reutilizadas, incluindo `-> None` quando apropriado. Prefira tipos concretos e estreitos da biblioteca padrão para helpers e dados estruturados.
- Evite `Any`, casts sem justificativa e `type: ignore`. Para JSON ou dados de ambiente, valide e estreite a estrutura antes de acessar campos.
- Modele ausência, `None`, valor inválido e default de acordo com o contrato existente; não altere o formato serializado sem necessidade.
- Use `dataclass`, `TypedDict`, enums e `Protocol` somente quando melhorarem o contrato real; evite abstrações de tipo redundantes.

## Verificação

Rode a checagem configurada para o diretório Python alterado. Para helpers sem verificador dedicado, pelo menos execute o script com entradas representativas e use `python -m py_compile` quando adequado; não assuma diretórios `backend/`, `tests/` ou contratos HTTP neste projeto.

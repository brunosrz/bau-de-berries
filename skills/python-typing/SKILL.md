# Tipagem Python na Vectora

## Quando usar

Use estas regras ao criar ou alterar código Python. O verificador `ty` configurado no projeto cobre `backend/` e `tests/`; para `utils/`, execute os hooks definidos para os arquivos alterados.

## Regras do projeto

- Use a versão configurada em `.python-version` e `pyproject.toml` (Python 3.13) e anote parâmetros, retornos, atributos e fixtures. Use `-> None` quando aplicável.
- Faça `uv run ty check backend tests` passar para as alterações em `backend/` e `tests/`. `ty` é o verificador usado pelo repositório; não substitua a checagem por mypy ou pyright.
- Reutilize os tipos do domínio em `backend/vtypes/`. Importe o tipo específico de `backend.vtypes` quando exportado; para contratos auxiliares, importe do módulo específico, como `backend.vtypes.contracts`. Antes de criar um tipo, procure o contrato equivalente.
- Trate `backend/vtypes` como tipagem compartilhada do runtime Python, não como validação automática de dados externos. Preserve os contratos serializados e as conversões existentes.
- Use `Pydantic` quando a fronteira exigir validação em runtime (por exemplo, schemas HTTP, configurações e payloads externos). Para dados JSON dinâmicos, prefira `JsonValue`/`JsonObject` e estreite o tipo antes de acessar valores; use os helpers já existentes em `backend.vtypes.contracts` quando apropriado.
- Para estruturas internas, escolha entre dataclasses, `TypedDict`, enums e modelos já usados na área. Não converta estruturas para outro formato sem necessidade do contrato.
- Evite `Any`. Quando a biblioteca ou uma fronteira realmente exigir, mantenha-o localizado, documente por que não cabe um tipo mais preciso e valide os dados antes de usá-los. Não esconda incompatibilidades com `cast`, `type: ignore` ou anotações inventadas.
- Prefira `Protocol` para dependências estruturais injetadas e tipos genéricos para comportamento reutilizável. Evite abstrações de tipo que apenas repitam uma assinatura existente.
- Não confunda valor ausente, `None`, valor inválido e valor padrão. Modele cada caso conforme o contrato e preserve a compatibilidade de persistência/API.

## Verificação

Rode `uv run ty check backend tests` e os testes relevantes com `uv run pytest <caminho-do-teste> -q`. Se alterar contratos HTTP, SSE ou tools, siga também `backend/contracts/README.md` e rode `uv run python -m backend.contracts check`.

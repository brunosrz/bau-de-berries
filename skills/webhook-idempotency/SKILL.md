---
name: webhook-idempotency
description: Implement or review payment, OAuth, storage, or community webhooks and asynchronous effects with signature validation, idempotency, and safe retries.
metadata:
  short-description: Webhooks e idempotência
---

# Webhooks, retries e idempotência

## Quando usar

Use para webhooks de pagamentos/armazenamento, callbacks externos, jobs assíncronos e qualquer efeito que possa ser entregue mais de uma vez.

## Regras

- Trate cada request externo como não confiável. Valide assinatura sobre o corpo bruto conforme contrato do provedor, timestamp/replay window quando disponível, tipo de evento e conta/ambiente de destino.
- Limite tamanho e tempo do request; valide schema/versionamento e rejeite payload malformado sem efeitos parciais.
- Persista chave de entrega/idempotência e transição de estado atomicamente antes de confirmar processamento concluído.
- Defina deduplicação por provedor + conta + ID do evento e proteja concorrência com restrição única/transação, não apenas cache em memória.
- Reconheça que entrega externa é normalmente at-least-once. Não prometa exactly-once; desenhe efeitos idempotentes e reconciliação para estados incertos.
- Diferencie falha transitória, permanente e conflito de estado. Retry precisa de backoff, limite, dead-letter/revisão e replay seguro.
- Para pagamentos, não confie em redirect do browser; concilie webhook assinado com o objeto/estado do provedor e não duplique captura, refund ou repasse.
- Redija assinatura, tokens, dados pessoais e payloads privados de logs. Registre IDs técnicos suficientes para rastrear sem expor segredos.

## Testes

Cubra assinatura inválida, evento duplicado, replay, payload desconhecido, ordem fora de sequência, concorrência, falha após persistência/antes da resposta, retry após restart e reconciliação de resultado incerto. Testes nunca devem chamar endpoints financeiros reais.

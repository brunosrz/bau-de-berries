---
name: marketplace
description: Design or implement game and asset marketplace behavior, seller publishing, pricing, donations, payments, payouts, refunds, disputes, and financial records.
metadata:
  short-description: Loja, pagamentos e ledger
---

# Loja e marketplace

## Quando usar

Use ao planejar ou implementar catálogo, produtos digitais, preços, compras, contribuições voluntárias, pagamentos, repasses, reembolsos, taxas, fraude ou disputas.

## Direção do produto

- Desenvolvedores não pagarão para publicar; vendedores definem o preço ou oferecem o produto gratuitamente.
- Compradores poderão contribuir voluntariamente também em produtos gratuitos.
- A experiência de publicação deve ser rápida, usando itch.io como referência de agilidade, sem presumir parceria nem copiar estrutura de taxas.
- Backend de marketplace e operações financeiras serão implementados em Rust.
- Gateway, modelo de taxas, payout, impostos, jurisdições, moeda, refund e chargeback ainda precisam de decisão. Não invente fornecedor nem prometa repasse líquido sem taxa.

## Invariantes financeiras

- O servidor é a fonte de verdade para preço, moeda, desconto, total, estado de pagamento e repasse. Recalcule todos os valores no backend.
- Use unidades monetárias inteiras explícitas (por exemplo, centavos) e códigos de moeda; nunca `float` para dinheiro.
- Modele contribuições opcionais separadas do preço base e comunique claramente valor total antes da confirmação.
- Registre movimentos financeiros em ledger auditável e append-only; correções devem ser lançamentos compensatórios, não edição silenciosa de histórico.
- Faça transições de pedido/pagamento explicitamente e com transação. Webhooks repetidos, retries e concorrência não podem duplicar cobrança nem repasse.
- Não marque compra como paga apenas por retorno do browser. Confirme o evento assinado/estado consultado no provedor e reconcilie estados incertos.
- Separe saldo pendente, disponível, retido, estornado e repassado. Defina regras para reembolso, chargeback, fraude, disputa e obrigações fiscais antes do lançamento.
- Garanta idempotência para criação de checkout, captura, refund e payout. Persista chave e resultado para sobreviver a restart.
- Não exponha dados de pagamento ou credenciais nos logs. Use dados tokenizados do provedor quando possível e evite armazenar cartão.

## Conteúdo e direitos

- Defina licença concedida pelo vendedor, titularidade, remoção por denúncia, contrafação e tratamento de conteúdo ilegal antes de abrir publicação.
- Arquivos enviados são não confiáveis; aplique validação de tipo/tamanho, varredura conforme política, URLs assinadas e autorização por recurso.
- Markdown pode ser renderizado com sanitização. HTML/CSS arbitrários exigem isolamento de origem, CSP e limites claros; não renderize no domínio autenticado principal.

## Testes obrigatórios para fluxos críticos

Cubra preço alterado no cliente, moeda inválida, produto gratuito, contribuição zero e positiva, evento falso, webhook duplicado, replay, timeout do provedor, resposta incerta, concorrência, refund repetido, saldo insuficiente e payout repetido. Use simuladores determinísticos e testes de integração do contrato do provedor; nunca mova dinheiro real em testes.

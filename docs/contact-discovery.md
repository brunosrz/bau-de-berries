# Descoberta de contatos

A API oferece importação opcional de contatos pelo protocolo XRPC. A pessoa verifica o próprio telefone via Twilio Verify antes de importar números em formato E.164. O token de importação é de uso único e vinculado à conta. Só aparecem correspondências quando ambas as pessoas importaram o telefone uma da outra. Bloqueios, contas inativas, relações já seguidas e correspondências dispensadas são filtrados.

Os números são convertidos em HMAC-SHA256 com uma chave exclusiva antes da persistência. O serviço SMS recebe o número durante a verificação. A remoção dos dados apaga os hashes e a associação do telefone da conta. A interface deve informar a finalidade e obter autorização antes de enviar a agenda.

## Configuração

Configure as variáveis `CONTACT_HASH_SECRET`, `TWILIO_ACCOUNT_SID`, `TWILIO_AUTH_TOKEN` e `TWILIO_VERIFY_SERVICE_SID` no ambiente local de implantação. A chave de hash precisa de pelo menos 32 bytes aleatórios. Para preview use os nomes com prefixo `PREVIEW_` do arquivo `.env.example`. Execute `scons env` para sincronizar os secrets com os Workers. Use um serviço Verify de teste no preview e configure limites de envio no provedor.

A rotação da chave invalida a correspondência dos hashes existentes. Planeje a remoção e nova importação antes de trocar a chave. A integração local testa isolamento, consumo único, correspondência mútua e remoção com desafios preparados na base de teste. A entrega de SMS exige validação com uma conta Twilio configurada.

// O template Expo assina builds release com a chave de debug. Removemos essa
// assinatura antes de gerar os arquivos destinados à distribuição.
import { readFile, writeFile } from 'node:fs/promises';
const path = process.argv[2];
const source = await readFile(path, 'utf8');
const pattern = /(release\s*\{[^{}]*?)signingConfig\s+signingConfigs\.debug/;
if (!pattern.test(source))
  throw new Error('Assinatura de debug do release Expo não encontrada');
await writeFile(path, source.replace(pattern, '$1'));

import { cp, mkdir, access, rm } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const repositoryRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const appOutput = resolve(repositoryRoot, 'apps/web/.vercel/output');
const vercelOutput = resolve(repositoryRoot, '.vercel/output');

try {
  await access(resolve(appOutput, 'config.json'));
} catch {
  throw new Error(
    `TanStack Start did not generate a Vercel Build Output API at ${appOutput}.`,
  );
}

await mkdir(dirname(vercelOutput), { recursive: true });
await rm(vercelOutput, { recursive: true, force: true });
await cp(appOutput, vercelOutput, { recursive: true });

console.log(`Prepared Vercel Build Output API at ${vercelOutput}`);

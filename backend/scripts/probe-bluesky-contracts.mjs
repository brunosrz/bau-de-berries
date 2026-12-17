// Probe the isolated local Worker. Procedures receive malformed JSON and no credentials.
// This establishes dispatch/guard evidence only, never semantic equivalence.
import { readFile, writeFile } from 'node:fs/promises';

export async function probeBlueskyContracts(baseUrl, outputPath) {
  const url = new URL(baseUrl);
  if (url.hostname !== '127.0.0.1' || url.protocol !== 'http:') {
    throw new Error('Contract probes require the isolated loopback Worker');
  }
  const csv = await readFile(
    new URL('../../docs/backend-bluesky-contracts.csv', import.meta.url),
    'utf8',
  );
  const contracts = csv
    .trimEnd()
    .split('\n')
    .slice(1)
    .map((line) => {
      const [nsid, kind] = line.split(',');
      return { nsid, kind };
    });
  const results = new Array(contracts.length);
  let index = 0;
  async function run() {
    while (index < contracts.length) {
      const i = index++;
      const contract = contracts[i];
      if (contract.kind === 'subscription') {
        results[i] = { ...contract, outcome: 'websocket-test-required' };
        continue;
      }
      const procedure = contract.kind === 'procedure';
      try {
        const res = await fetch(`${baseUrl}/xrpc/${contract.nsid}`, {
          method: procedure ? 'POST' : 'GET',
          headers: procedure ? { 'Content-Type': 'application/json' } : {},
          body: procedure ? '{' : undefined,
          signal: AbortSignal.timeout(10000),
          redirect: 'manual',
        });
        const raw = await res.text();
        let body;
        try {
          body = JSON.parse(raw);
        } catch {
          body = {};
        }
        const error = typeof body?.error === 'string' ? body.error : undefined;
        results[i] = {
          ...contract,
          status: res.status,
          error,
          outcome:
            res.status >= 500
              ? 'server-error'
              : res.status === 404 || error === 'MethodNotFound'
                ? 'not-found-review'
                : 'responded',
        };
      } catch (error) {
        results[i] = {
          ...contract,
          outcome: 'transport-error',
          error: String(error),
        };
      }
    }
  }
  await Promise.all(Array.from({ length: 8 }, run));
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        evidence:
          'Anonymous GET or malformed unauthenticated POST on isolated local Worker; not semantic parity.',
        results,
      },
      null,
      2,
    ) + '\n',
  );
  return results;
}

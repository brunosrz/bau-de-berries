import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const generator = fileURLToPath(
  new URL('../../../utils/generate_app_social_cards.py', import.meta.url),
);
const result = spawnSync('python3', [generator, '--app', 'social'], {
  stdio: 'inherit',
});
if (result.error) throw result.error;
process.exitCode = result.status ?? 1;

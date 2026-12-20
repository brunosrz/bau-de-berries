import { spawn } from 'node:child_process';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const child = spawn(
  process.execPath,
  [require.resolve('expo/bin/cli'), 'start', '--web', '--port', '5174'],
  {
    stdio: 'inherit',
    env: {
      ...process.env,
      EXPO_PUBLIC_API_URL:
        process.env.EXPO_PUBLIC_API_URL || 'http://localhost:8787',
    },
  },
);
for (const signal of ['SIGINT', 'SIGTERM']) {
  process.on(signal, () => child.kill(signal));
}
child.on('exit', (code) => {
  process.exitCode = code ?? 1;
});

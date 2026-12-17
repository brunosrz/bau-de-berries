import { spawnSync, execFileSync } from 'node:child_process';
import { mkdir, writeFile } from 'node:fs/promises';

const dir = 'backend/target/coverage';
await mkdir(dir, { recursive: true });

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { stdio: 'inherit', ...options });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}

run('pnpm', ['cf:test:local'], {
  env: {
    ...process.env,
    BAU_WASM_COVERAGE: '1',
    BACKEND_CONTRACT_PROBE: `${dir}/contracts.json`,
  },
});
const wasm = spawnSync(
  'llvm-cov',
  [
    'export',
    '-format=lcov',
    'backend/target/wasm32-unknown-unknown/debug/api.wasm',
    `-instr-profile=${dir}/worker.profdata`,
  ],
  { maxBuffer: 100 * 1024 * 1024 },
);
if (wasm.error) throw wasm.error;
if (wasm.status !== 0) {
  process.stderr.write(wasm.stderr);
  process.exit(wasm.status ?? 1);
}
await writeFile(`${dir}/worker.lcov`, wasm.stdout);
const nativeEnv = {
  ...process.env,
  CARGO_PROFILE_DEV_DEBUG: '0',
  LLVM_COV:
    process.env.LLVM_COV ||
    execFileSync('which', ['llvm-cov'], { encoding: 'utf8' }).trim(),
  LLVM_PROFDATA:
    process.env.LLVM_PROFDATA ||
    execFileSync('which', ['llvm-profdata'], { encoding: 'utf8' }).trim(),
};
// The native-only modules and the Worker-compatible modules have distinct cfgs.
run(
  'cargo',
  [
    'llvm-cov',
    '--manifest-path',
    'backend/Cargo.toml',
    '--workspace',
    '--lcov',
    '--output-path',
    `${dir}/native-default.lcov`,
  ],
  { env: nativeEnv },
);
run(
  'cargo',
  [
    'llvm-cov',
    '--manifest-path',
    'backend/Cargo.toml',
    '--workspace',
    '--features',
    'api/worker-coverage',
    '--lcov',
    '--output-path',
    `${dir}/native.lcov`,
  ],
  { env: nativeEnv },
);
run('python3', [
  'backend/scripts/merge-rust-coverage.py',
  `${dir}/worker.lcov`,
  `${dir}/native-default.lcov`,
  `${dir}/native.lcov`,
  '--output',
  `${dir}/merged.json`,
]);
run('python3', [
  'backend/scripts/check-rust-coverage.py',
  `${dir}/merged.json`,
]);

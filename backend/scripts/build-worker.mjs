import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const coverage = process.env.BAU_WASM_COVERAGE === '1';
const env = { ...process.env };
let args = ['--release', '--no-opt', 'backend/crates/api'];
if (coverage) {
  const version = spawnSync('rustc', ['-vV'], { encoding: 'utf8' });
  if (version.status !== 0 || !version.stdout.includes('LLVM version: 23.')) {
    throw new Error('Worker coverage requires Rust with LLVM 23');
  }
  env.RUSTC_BOOTSTRAP = '1';
  env.RUSTC_WORKSPACE_WRAPPER = fileURLToPath(
    new URL('./coverage-rustc-wrapper.py', import.meta.url),
  );
  env.CARGO_PROFILE_DEV_DEBUG = '0';
  args = [
    '--dev',
    '--no-opt',
    'backend/crates/api',
    '--',
    '--features',
    'wasm-coverage',
  ];
}
const result = spawnSync('worker-build', args, { env, stdio: 'inherit' });
if (result.error) throw result.error;
process.exit(result.status ?? 1);

import { execFileSync, spawn } from 'node:child_process';
import { realpathSync, readlinkSync } from 'node:fs';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const repoRoot = realpathSync(
  path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..'),
);

function processSnapshot() {
  const output = execFileSync('ps', ['-eo', 'pid=,ppid=,args='], {
    encoding: 'utf8',
  });
  return output.split('\n').flatMap((line) => {
    const match = line.match(/^\s*(\d+)\s+(\d+)\s+(.*)$/);
    if (!match) return [];
    const pid = Number(match[1]);
    try {
      const cwd =
        process.platform === 'linux'
          ? realpathSync(readlinkSync(`/proc/${pid}/cwd`))
          : cwdOnMac(pid);
      if (!cwd) return [];
      return [{ pid, ppid: Number(match[2]), command: match[3], cwd }];
    } catch {
      return [];
    }
  });
}

function cwdOnMac(pid) {
  const output = execFileSync(
    'lsof',
    ['-a', '-p', String(pid), '-d', 'cwd', '-Fn'],
    {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
    },
  );
  const cwd = output.split('\n').find((line) => line.startsWith('n/'));
  return cwd ? realpathSync(cwd.slice(1)) : null;
}

function isInsideRepo(cwd) {
  return cwd === repoRoot || cwd.startsWith(`${repoRoot}${path.sep}`);
}

function isDevelopmentRoot(processInfo) {
  if (!isInsideRepo(processInfo.cwd)) return false;
  return (
    /turbo(?:\/bin\/turbo)?\s+run\s+dev(?:\s|$)/.test(processInfo.command) ||
    /pnpm(?:\.cjs)?\s+(?:run\s+)?(?:dev|dev:api|dev:social|dev:mobile|dev:store)(?:\s|$)/.test(
      processInfo.command,
    ) ||
    /vite\/bin\/vite\.js\s+.*(?:--host|--port)/.test(processInfo.command) ||
    /wrangler(?:-dist\/cli\.js)?\s+dev(?:\s|$)/.test(processInfo.command)
  );
}

function descendantsOf(rootPids, processes) {
  const selected = new Set(rootPids);
  let changed = true;
  while (changed) {
    changed = false;
    for (const processInfo of processes) {
      if (!selected.has(processInfo.pid) && selected.has(processInfo.ppid)) {
        selected.add(processInfo.pid);
        changed = true;
      }
    }
  }
  return selected;
}

function ancestorsOfCurrentProcess(processes) {
  const byPid = new Map(
    processes.map((processInfo) => [processInfo.pid, processInfo]),
  );
  const ancestors = new Set([process.pid]);
  let current = byPid.get(process.pid);
  while (current && current.ppid !== 0 && !ancestors.has(current.ppid)) {
    ancestors.add(current.ppid);
    current = byPid.get(current.ppid);
  }
  return ancestors;
}

async function stopPreviousDevelopmentServers() {
  if (process.platform !== 'linux' && process.platform !== 'darwin') {
    console.warn(
      'A limpeza automática antes do Turbo é suportada no Linux e macOS.',
    );
    return;
  }
  const processes = processSnapshot();
  const currentAncestors = ancestorsOfCurrentProcess(processes);
  const roots = processes
    .filter(
      (processInfo) =>
        !currentAncestors.has(processInfo.pid) &&
        isDevelopmentRoot(processInfo),
    )
    .map(({ pid }) => pid);
  if (roots.length === 0) return;

  const selected = descendantsOf(roots, processes);
  const pids = [...selected].filter((pid) => pid !== process.pid).reverse();
  console.log('Encerrando processos dev anteriores deste repositório…');
  for (const pid of pids) {
    try {
      process.kill(pid, 'SIGTERM');
    } catch (error) {
      if (error.code !== 'ESRCH') throw error;
    }
  }

  const deadline = Date.now() + 8000;
  while (Date.now() < deadline) {
    const remaining = pids.filter((pid) => {
      try {
        process.kill(pid, 0);
        return true;
      } catch {
        return false;
      }
    });
    if (remaining.length === 0) return;
    await delay(150);
  }

  for (const pid of pids) {
    try {
      process.kill(pid, 'SIGKILL');
    } catch (error) {
      if (error.code !== 'ESRCH') throw error;
    }
  }
}

await stopPreviousDevelopmentServers();

const turbo = spawn('pnpm', ['exec', 'turbo', 'run', 'dev'], {
  cwd: repoRoot,
  stdio: 'inherit',
  env: process.env,
});

for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) {
  process.on(signal, () => {
    if (!turbo.killed) turbo.kill(signal);
  });
}

turbo.on('error', (error) => {
  console.error(`Não foi possível iniciar o Turbo: ${error.message}`);
  process.exitCode = 1;
});
turbo.on('exit', (code, signal) => {
  process.exitCode = signal ? 1 : (code ?? 1);
});

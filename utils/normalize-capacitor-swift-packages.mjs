import { readdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '..');
const packagesRoot = path.join(root, 'node_modules/.pnpm');
const capacitorIos = path.join(root, 'node_modules/@capacitor/ios');

async function walk(directory) {
  let entries;
  try {
    entries = await readdir(directory, { withFileTypes: true });
  } catch {
    return;
  }
  for (const entry of entries) {
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) {
      await walk(file);
    } else if (entry.name === 'Package.swift') {
      const source = await readFile(file, 'utf8');
      const normalized = source.replace(
        /\.package\(name: "capacitor-ios", path: "[^"]+"\)/g,
        `.package(name: "capacitor-ios", path: "${capacitorIos}")`,
      );
      if (normalized !== source) await writeFile(file, normalized);
    }
  }
}

await Promise.all([
  walk(packagesRoot),
  walk(path.join(root, 'apps/mobile/ios/App/CapApp-SPM')),
  walk(path.join(root, 'apps/loja-mobile/ios/App/CapApp-SPM')),
]);

import { readFile, mkdir, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const root = resolve(import.meta.dirname, '..');
const directory = resolve(root, 'public/banners');
await mkdir(directory, { recursive: true });
const escape = (value) =>
  value
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('"', '&quot;');
for (const locale of ['pt', 'en']) {
  const messages = JSON.parse(
    await readFile(
      resolve(root, '../../packages/i18n/messages/' + locale + '.json'),
      'utf8',
    ),
  );
  for (const page of ['home', 'search', 'profile', 'notifications']) {
    const title = escape(messages['social_' + page + '_banner']);
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630">
  <defs><linearGradient id="g"><stop stop-color="#322335"/><stop offset="1" stop-color="#664464"/></linearGradient></defs>
  <rect width="1200" height="630" fill="url(#g)"/>
  <g fill="none" stroke="#e896ad" stroke-width="3" opacity=".65"><circle cx="1040" cy="140" r="160"/><circle cx="1040" cy="140" r="210"/><circle cx="1120" cy="440" r="160"/></g>
  <text x="70" y="220" fill="#ffd39e" font-family="sans-serif" font-size="28">BAÚ DE BERRIES · SOCIAL</text>
  <text x="70" y="310" fill="white" font-family="sans-serif" font-size="40" font-weight="bold">${title}</text>
</svg>\n`;
    const name = page + '-' + locale;
    await writeFile(resolve(directory, name + '.svg'), svg);
    const result = spawnSync(
      'rsvg-convert',
      [
        '-o',
        resolve(directory, name + '.png'),
        resolve(directory, name + '.svg'),
      ],
      { encoding: 'utf8' },
    );
    if (result.status !== 0)
      throw new Error(
        'Instale rsvg-convert para gerar os PNGs: ' +
          (result.stderr || result.error),
      );
  }
}

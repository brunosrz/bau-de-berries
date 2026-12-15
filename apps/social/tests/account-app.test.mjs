import assert from 'node:assert/strict';
import test from 'node:test';
import { resolveAccountPreviewOrigin } from '../src/lib/account-app.ts';

test('maps a social PR preview to the main site preview for the same PR', () => {
  assert.equal(
    resolveAccountPreviewOrigin(
      'bau-de-berries-social-git-feat-auth-brunos-projects-3974b54d.vercel.app',
    ),
    'https://bau-de-berries-git-feat-auth-brunos-projects-3974b54d.vercel.app',
  );
});

test('keeps an existing main site preview and rejects unrelated Vercel hosts', () => {
  assert.equal(
    resolveAccountPreviewOrigin(
      'bau-de-berries-git-feat-auth-brunos-projects-3974b54d.vercel.app',
    ),
    'https://bau-de-berries-git-feat-auth-brunos-projects-3974b54d.vercel.app',
  );
  assert.equal(resolveAccountPreviewOrigin('attacker.vercel.app'), null);
});

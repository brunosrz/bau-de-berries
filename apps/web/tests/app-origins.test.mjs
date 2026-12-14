import assert from 'node:assert/strict';
import test from 'node:test';
import {
  resolveSocialAppOrigin,
  resolveVercelPreviewHost,
} from '../src/lib/app-origins.ts';

test('accepts the Vercel preview aliases for this team only', () => {
  assert.equal(
    resolveVercelPreviewHost(
      'bau-de-berries-git-feat-social-brunos-projects-3974b54d.vercel.app',
    ),
    'bau-de-berries-git-feat-social-brunos-projects-3974b54d.vercel.app',
  );
  assert.equal(resolveVercelPreviewHost('attacker.vercel.app'), null);
});

test('maps the main site preview to the matching social preview', () => {
  assert.equal(
    resolveSocialAppOrigin(
      'bau-de-berries-git-feat-auth-brunos-projects-3974b54d.vercel.app',
    ),
    'https://bau-de-berries-social-git-feat-auth-brunos-projects-3974b54d.vercel.app',
  );
});

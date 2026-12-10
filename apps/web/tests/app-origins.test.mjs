import assert from 'node:assert/strict';
import test from 'node:test';
import {
  resolveForumAppOrigin,
  resolveVercelPreviewHost,
} from '../src/lib/app-origins.ts';

test('accepts the Vercel preview aliases for this team only', () => {
  assert.equal(
    resolveVercelPreviewHost(
      'bau-de-berries-git-feat-forum-brunos-projects-3974b54d.vercel.app',
    ),
    'bau-de-berries-git-feat-forum-brunos-projects-3974b54d.vercel.app',
  );
  assert.equal(resolveVercelPreviewHost('attacker.vercel.app'), null);
});

test('maps the main site preview to the matching forum preview', () => {
  assert.equal(
    resolveForumAppOrigin(
      'bau-de-berries-git-feat-auth-brunos-projects-3974b54d.vercel.app',
    ),
    'https://bau-de-berries-forum-git-feat-auth-brunos-projects-3974b54d.vercel.app',
  );
});

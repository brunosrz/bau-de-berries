import assert from 'node:assert/strict';
import test from 'node:test';
import {
  getSocialAppOrigin,
  getStoreAppOrigin,
} from '../src/lib/app-origins.ts';

test('links use the public app subdomains', () => {
  assert.equal(getStoreAppOrigin(), 'https://loja.baudeberries.com');
  assert.equal(getSocialAppOrigin(), 'https://social.baudeberries.com');
});

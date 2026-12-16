import assert from 'node:assert/strict';
import test from 'node:test';
import {
  getPublicAppUrl,
  getSocialAppOrigin,
  getStoreAppOrigin,
} from '../src/lib/app-origins.ts';

test('links use the public app subdomains', () => {
  assert.equal(getStoreAppOrigin(), 'https://loja.baudeberries.com');
  assert.equal(getSocialAppOrigin(), 'https://social.baudeberries.com');
});

test('redirects preserve language, query and fragment on canonical domains', () => {
  assert.equal(
    getPublicAppUrl('store', '/en/store', '?ref=home', '#games'),
    'https://loja.baudeberries.com/en?ref=home#games',
  );
  assert.equal(
    getPublicAppUrl('social', '/social', '?ref=home', '#feed'),
    'https://social.baudeberries.com/?ref=home#feed',
  );
  assert.equal(
    getPublicAppUrl('store', '/store'),
    'https://loja.baudeberries.com/',
  );
});

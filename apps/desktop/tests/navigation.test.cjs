const test = require('node:test');
const assert = require('node:assert/strict');
const { sites, navigationPolicy } = require('../navigation.cjs');

test('permite os apps e provedores de login conhecidos', () => {
  for (const url of [
    ...Object.values(sites),
    'https://accounts.google.com/o/oauth2',
    'https://github.com/login/oauth/authorize',
  ]) {
    assert.equal(navigationPolicy(url), 'internal');
  }
});
test('bloqueia protocolos locais e domínios enganosos', () => {
  for (const url of [
    'file:///etc/passwd',
    'javascript:alert(1)',
    'https://github.com@evil.test',
    'http://localhost:3000',
  ]) {
    assert.equal(navigationPolicy(url), 'deny');
  }
  assert.equal(navigationPolicy('https://github.com.evil.test'), 'external');
  assert.equal(
    navigationPolicy('https://www.baudeberries.com:444/'),
    'external',
  );
});

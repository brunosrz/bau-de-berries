const sites = Object.freeze({
  site: 'https://www.baudeberries.com/',
  social: 'https://social.baudeberries.com/',
  loja: 'https://loja.baudeberries.com/',
});

function navigationPolicy(raw) {
  let url;
  try {
    url = new URL(raw);
  } catch {
    return 'deny';
  }
  if (url.protocol !== 'https:' || url.username || url.password) return 'deny';
  const internal = new Set([
    'www.baudeberries.com',
    'baudeberries.com',
    'api.baudeberries.com',
    'social.baudeberries.com',
    'loja.baudeberries.com',
    'accounts.google.com',
    'github.com',
  ]);
  return internal.has(url.hostname) && !url.port ? 'internal' : 'external';
}

module.exports = { sites, navigationPolicy };

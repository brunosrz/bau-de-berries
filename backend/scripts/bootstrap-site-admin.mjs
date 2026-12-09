import process from 'node:process';
import { randomUUID } from 'node:crypto';

const cloudflareAccountId = process.env.CLOUDFLARE_ACCOUNT_ID;
const apiToken = process.env.CLOUDFLARE_API_TOKEN;
const databaseName = process.env.CLOUDFLARE_D1_DATABASE_NAME;
const adminEmail = process.env.SITE_ADMIN_EMAIL?.trim().toLowerCase();

if (!cloudflareAccountId || !apiToken || !databaseName || !adminEmail) {
  throw new Error(
    'Cloudflare D1 credentials, database name, and SITE_ADMIN_EMAIL are required.',
  );
}
if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(adminEmail)) {
  throw new Error('SITE_ADMIN_EMAIL must be a valid email address.');
}

async function cloudflare(path, init = {}) {
  const response = await fetch(`https://api.cloudflare.com/client/v4${path}`, {
    ...init,
    headers: {
      Authorization: `Bearer ${apiToken}`,
      'Content-Type': 'application/json',
      ...init.headers,
    },
  });
  const payload = await response.json();
  if (!response.ok || !payload.success) {
    throw new Error(
      `Cloudflare D1 administrator bootstrap failed (${response.status}).`,
    );
  }
  return payload.result;
}

const databases = await cloudflare(
  `/accounts/${cloudflareAccountId}/d1/database?name=${encodeURIComponent(databaseName)}`,
);
const database = databases.find((item) => item.name === databaseName);
if (!database?.uuid) {
  throw new Error(`Cloudflare D1 database ${databaseName} was not found.`);
}

const result = await cloudflare(
  `/accounts/${cloudflareAccountId}/d1/database/${database.uuid}/query`,
  {
    method: 'POST',
    body: JSON.stringify({
      batch: [
        {
          sql: "INSERT OR IGNORE INTO site_account_roles (account_id, role_key, grant_source) SELECT id, 'site_admin', 'bootstrap_secret' FROM forum_accounts WHERE provider = 'email' AND lower(email) = lower(?) AND email_verified_at IS NOT NULL",
          params: [adminEmail],
        },
        {
          sql: "INSERT INTO site_role_assignment_audit (id, target_account_id, role_key, action, grant_source) SELECT ?, id, 'site_admin', 'grant', 'bootstrap_secret' FROM forum_accounts WHERE provider = 'email' AND lower(email) = lower(?) AND email_verified_at IS NOT NULL AND changes() > 0",
          params: [randomUUID(), adminEmail],
        },
      ],
    }),
  },
);
if (!Array.isArray(result) || result.some((query) => !query.success)) {
  throw new Error('Cloudflare D1 rejected the site administrator bootstrap.');
}
const changed = result[0].meta?.changes ?? 0;
console.log(
  changed > 0
    ? 'Site administrator role granted to the configured verified account.'
    : 'No verified account matched the configured administrator; email verification will grant the role later.',
);

UPDATE forum_accounts
SET handle = 'member-' || substr(replace(id, '-', ''), -12)
WHERE handle LIKE 'member-%';

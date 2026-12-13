ALTER TABLE store_orders ADD COLUMN idempotency_key TEXT;
ALTER TABLE store_orders ADD COLUMN request_fingerprint TEXT;

CREATE UNIQUE INDEX store_orders_account_idempotency
    ON store_orders (account_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

ALTER TABLE store_games ADD COLUMN title_key TEXT NOT NULL DEFAULT '';

UPDATE store_games SET title_key = lower(title);

CREATE UNIQUE INDEX store_games_published_title
    ON store_games (title_key)
    WHERE status = 'published';

CREATE TRIGGER store_reward_balance_guard
BEFORE INSERT ON store_reward_transactions
BEGIN
    SELECT CASE
        WHEN NEW.balance_after != COALESCE(
            (SELECT SUM(delta) FROM store_reward_transactions WHERE account_id = NEW.account_id),
            0
        ) + NEW.delta
        THEN RAISE(ABORT, 'store_reward_balance_mismatch')
    END;
    SELECT CASE
        WHEN NEW.balance_after < 0
        THEN RAISE(ABORT, 'store_reward_balance_negative')
    END;
END;

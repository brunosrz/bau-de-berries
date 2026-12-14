CREATE TABLE store_games (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 160),
    genre TEXT NOT NULL DEFAULT '' CHECK (length(genre) <= 500),
    price_minor INTEGER NOT NULL CHECK (price_minor >= 0),
    rating_centi INTEGER NOT NULL DEFAULT 0 CHECK (rating_centi BETWEEN 0 AND 500),
    description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 12000),
    image_url TEXT NOT NULL CHECK (length(image_url) BETWEEN 1 AND 2048 AND image_url LIKE 'https://%'),
    hero_image TEXT NOT NULL CHECK (length(hero_image) BETWEEN 1 AND 2048 AND hero_image LIKE 'https://%'),
    status TEXT NOT NULL DEFAULT 'published' CHECK (status IN ('published', 'archived')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX store_games_publication_order
    ON store_games (status, title COLLATE NOCASE, id);

CREATE TABLE store_wishlist (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    game_id INTEGER NOT NULL REFERENCES store_games(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (account_id, game_id)
);

CREATE INDEX store_wishlist_account_order
    ON store_wishlist (account_id, created_at DESC, game_id DESC);

CREATE TABLE store_orders (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    subtotal_minor INTEGER NOT NULL CHECK (subtotal_minor >= 0),
    points_redeemed INTEGER NOT NULL CHECK (points_redeemed >= 0),
    discount_minor INTEGER NOT NULL CHECK (discount_minor >= 0),
    total_minor INTEGER NOT NULL CHECK (total_minor >= 0),
    points_earned INTEGER NOT NULL CHECK (points_earned >= 0),
    points_balance INTEGER NOT NULL CHECK (points_balance >= 0),
    payment_method TEXT NOT NULL CHECK (payment_method IN ('CARD', 'STRIPE', 'PAYFLEX')),
    payment_reference TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('PAID')),
    already_owned_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX store_orders_account_order
    ON store_orders (account_id, created_at DESC, id DESC);

CREATE TABLE store_order_items (
    order_id TEXT NOT NULL REFERENCES store_orders(id) ON DELETE CASCADE,
    game_id INTEGER REFERENCES store_games(id) ON DELETE SET NULL,
    title_snapshot TEXT NOT NULL,
    unit_price_minor INTEGER NOT NULL CHECK (unit_price_minor >= 0),
    image_url_snapshot TEXT,
    PRIMARY KEY (order_id, title_snapshot)
);

CREATE TABLE store_purchases (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    game_id INTEGER NOT NULL REFERENCES store_games(id) ON DELETE CASCADE,
    order_id TEXT NOT NULL REFERENCES store_orders(id) ON DELETE CASCADE,
    purchased_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (account_id, game_id)
);

CREATE INDEX store_purchases_account_order
    ON store_purchases (account_id, purchased_at DESC, id DESC);

CREATE TABLE store_reward_transactions (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    delta INTEGER NOT NULL CHECK (delta != 0),
    balance_after INTEGER NOT NULL CHECK (balance_after >= 0),
    reason TEXT NOT NULL CHECK (reason IN ('EARN', 'REDEEM', 'ADJUST')),
    order_id TEXT REFERENCES store_orders(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX store_rewards_account_order
    ON store_reward_transactions (account_id, created_at DESC, id DESC);

ALTER TABLE forum_oauth_states ADD COLUMN mobile_app TEXT
    CHECK (mobile_app IS NULL OR mobile_app IN ('site', 'store'));

ALTER TABLE forum_email_tokens ADD COLUMN mobile_app TEXT
    CHECK (mobile_app IS NULL OR mobile_app IN ('site', 'store'));

CREATE TABLE IF NOT EXISTS wallets (
    discord_id  BIGINT PRIMARY KEY REFERENCES members(discord_id) ON DELETE CASCADE,
    balance     BIGINT NOT NULL DEFAULT 1000,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS casino_history (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    discord_id  BIGINT NOT NULL,
    game        TEXT NOT NULL,
    bet         BIGINT NOT NULL,
    result      TEXT NOT NULL,
    delta       BIGINT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS tickets (
    channel_id  BIGINT PRIMARY KEY,
    guild_id    BIGINT NOT NULL,
    opener_id   BIGINT NOT NULL,
    kind        TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

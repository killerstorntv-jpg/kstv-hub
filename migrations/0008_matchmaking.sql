CREATE TABLE IF NOT EXISTS matchmaking_queue (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    discord_id  BIGINT NOT NULL,
    guild_id    BIGINT NOT NULL,
    game        TEXT NOT NULL,
    mode_index  INT NOT NULL,
    tier_index  INT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_matchmaking_lookup ON matchmaking_queue (game, mode_index, tier_index);

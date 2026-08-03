CREATE TABLE IF NOT EXISTS avatar_sessions (
    discord_id          BIGINT PRIMARY KEY REFERENCES members(discord_id) ON DELETE CASCADE,
    private_channel_id  BIGINT NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

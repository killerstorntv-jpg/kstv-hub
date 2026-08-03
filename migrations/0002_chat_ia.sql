CREATE TABLE IF NOT EXISTS gemini_keys (
    discord_id          BIGINT PRIMARY KEY REFERENCES members(discord_id) ON DELETE CASCADE,
    api_key             TEXT NOT NULL,
    private_channel_id  BIGINT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS contributor_teams (
    owner_id BIGINT PRIMARY KEY REFERENCES members(discord_id) ON DELETE CASCADE,
    guild_id BIGINT NOT NULL,
    name TEXT NOT NULL,
    role_id BIGINT NOT NULL,
    category_id BIGINT NOT NULL,
    management_channel_id BIGINT NOT NULL,
    voice_channel_id BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

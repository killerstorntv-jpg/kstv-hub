CREATE TABLE IF NOT EXISTS dynamic_voice_channels (
    channel_id  BIGINT PRIMARY KEY,
    guild_id    BIGINT NOT NULL,
    creator_id  BIGINT NOT NULL,
    locked      BOOLEAN NOT NULL DEFAULT FALSE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

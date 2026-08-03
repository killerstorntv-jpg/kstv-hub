CREATE TABLE IF NOT EXISTS mailbox_events (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    discord_id  BIGINT NOT NULL REFERENCES members(discord_id) ON DELETE CASCADE,
    category    TEXT NOT NULL,
    description TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_mailbox_events_discord_id ON mailbox_events (discord_id);
CREATE INDEX IF NOT EXISTS idx_mailbox_events_category ON mailbox_events (discord_id, category);

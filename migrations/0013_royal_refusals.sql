CREATE TABLE IF NOT EXISTS royal_refusals (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    guild_id        BIGINT NOT NULL,
    member_id       BIGINT NOT NULL,
    refused_by      BIGINT NOT NULL,
    expires_at      TIMESTAMPTZ NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_royal_refusals_member ON royal_refusals (guild_id, member_id, expires_at);

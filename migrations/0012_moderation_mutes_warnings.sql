-- Table des mutes actifs (vocal)
CREATE TABLE IF NOT EXISTS active_mutes (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    guild_id        BIGINT NOT NULL,
    member_id       BIGINT NOT NULL,
    moderator_id    BIGINT NOT NULL,
    reason          TEXT NOT NULL,
    expires_at      TIMESTAMPTZ,          -- NULL = permanent
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_active_mutes_member ON active_mutes (member_id);
CREATE INDEX IF NOT EXISTS idx_active_mutes_expires ON active_mutes (expires_at) WHERE expires_at IS NOT NULL;

-- Table des avertissements
CREATE TABLE IF NOT EXISTS warnings (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    guild_id        BIGINT NOT NULL,
    member_id       BIGINT NOT NULL,
    moderator_id    BIGINT NOT NULL,
    reason          TEXT NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_warnings_member ON warnings (guild_id, member_id);

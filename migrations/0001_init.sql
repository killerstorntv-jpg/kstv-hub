-- Schéma initial : couvre l'onboarding (section 1 du cahier des charges).

-- Un membre du serveur KSTV Hub.
CREATE TABLE IF NOT EXISTS members (
    discord_id      BIGINT PRIMARY KEY,
    verified        BOOLEAN NOT NULL DEFAULT FALSE,
    verified_at     TIMESTAMPTZ,
    joined_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Session de vérification en cours (calcul mathématique, section 1.2).
CREATE TABLE IF NOT EXISTS verification_sessions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    discord_id      BIGINT NOT NULL REFERENCES members(discord_id) ON DELETE CASCADE,
    channel_id      BIGINT NOT NULL,
    expected_answer INTEGER NOT NULL,
    attempts_used   INTEGER NOT NULL DEFAULT 0,
    max_attempts    INTEGER NOT NULL,
    expires_at      TIMESTAMPTZ NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Plateformes choisies par un membre (Steam, Epic Games, Roblox, Riot Games).
CREATE TABLE IF NOT EXISTS member_platforms (
    discord_id      BIGINT NOT NULL REFERENCES members(discord_id) ON DELETE CASCADE,
    platform        TEXT NOT NULL,
    PRIMARY KEY (discord_id, platform)
);

-- Jeux choisis par un membre, avec pseudo optionnel associé.
CREATE TABLE IF NOT EXISTS member_games (
    discord_id      BIGINT NOT NULL REFERENCES members(discord_id) ON DELETE CASCADE,
    platform        TEXT NOT NULL,
    game            TEXT NOT NULL,
    username        TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (discord_id, platform, game)
);

CREATE INDEX IF NOT EXISTS idx_verification_sessions_discord_id
    ON verification_sessions (discord_id);

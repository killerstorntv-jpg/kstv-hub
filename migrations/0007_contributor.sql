CREATE TABLE IF NOT EXISTS contributor_ranks (
    rank_key   TEXT PRIMARY KEY,
    label      TEXT NOT NULL,
    price_eur  INT NOT NULL,
    tier       TEXT NOT NULL,
    tier_order INT NOT NULL
);

INSERT INTO contributor_ranks (rank_key, label, price_eur, tier, tier_order) VALUES
    ('perm_1', 'Perm 1', 2, 'perm', 1),
    ('perm_2', 'Perm 2', 4, 'perm', 2),
    ('perm_3', 'Perm 3', 6, 'perm', 3),
    ('perm_4', 'Perm 4', 8, 'perm', 4),
    ('perm_5', 'Perm 5', 10, 'perm', 5),
    ('perm_6', 'Perm 6', 12, 'perm', 6),
    ('perm_7', 'Perm 7', 14, 'perm', 7),
    ('perm_8', 'Perm 8', 16, 'perm', 8),
    ('perm_9', 'Perm 9', 18, 'perm', 9),
    ('perm_10', 'Perm 10', 20, 'perm', 10),
    ('etoile_10', 'Étoile 10', 22, 'etoile', 11),
    ('etoile_9', 'Étoile 9', 24, 'etoile', 12),
    ('etoile_8', 'Étoile 8', 26, 'etoile', 13),
    ('etoile_7', 'Étoile 7', 28, 'etoile', 14),
    ('etoile_6', 'Étoile 6', 30, 'etoile', 15),
    ('etoile_5', 'Étoile 5', 32, 'etoile', 16),
    ('etoile_4', 'Étoile 4', 34, 'etoile', 17),
    ('etoile_3', 'Étoile 3', 36, 'etoile', 18),
    ('etoile_2', 'Étoile 2', 38, 'etoile', 19),
    ('etoile_1', 'Étoile 1', 40, 'etoile', 20),
    ('diamant_10', 'Diamant 10', 42, 'diamant', 21),
    ('diamant_9', 'Diamant 9', 44, 'diamant', 22),
    ('diamant_8', 'Diamant 8', 46, 'diamant', 23),
    ('diamant_7', 'Diamant 7', 48, 'diamant', 24),
    ('diamant_6', 'Diamant 6', 50, 'diamant', 25),
    ('diamant_5', 'Diamant 5', 52, 'diamant', 26),
    ('diamant_4', 'Diamant 4', 54, 'diamant', 27),
    ('diamant_3', 'Diamant 3', 56, 'diamant', 28),
    ('diamant_2', 'Diamant 2', 58, 'diamant', 29),
    ('diamant_1', 'Diamant 1', 60, 'diamant', 30),
    ('couronne_3', 'Couronne 3', 100, 'couronne', 31),
    ('couronne_2', 'Couronne 2', 200, 'couronne', 32),
    ('couronne_1', 'Couronne 1', 300, 'couronne', 33),
    ('galaxie', 'Galaxie', 1000, 'galaxie', 34)
ON CONFLICT (rank_key) DO NOTHING;

CREATE TABLE IF NOT EXISTS member_contributions (
    discord_id   BIGINT PRIMARY KEY REFERENCES members(discord_id) ON DELETE CASCADE,
    current_rank TEXT REFERENCES contributor_ranks(rank_key),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS contribution_payments (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    discord_id  BIGINT NOT NULL,
    rank_key    TEXT NOT NULL,
    method      TEXT,
    status      TEXT NOT NULL DEFAULT 'pending',
    channel_id  BIGINT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS thread_announcements (
    thread_id   BIGINT PRIMARY KEY,
    game_key    TEXT NOT NULL,
    admin_id    BIGINT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

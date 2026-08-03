use anyhow::Result;
use chrono::{Duration, Utc};
use sqlx::PgPool;

pub const CATEGORIES: &[(&str, &str)] = &[
    ("mention", "Mentions"),
    ("ghost_ping", "Ghost Pings"),
    ("edit", "Éditions"),
    ("delete", "Supprimés"),
    ("moderation", "Modération"),
    ("role", "Rôles"),
    ("pseudo", "Pseudos"),
    ("voice", "Vocal"),
    ("reaction", "Réactions"),
];

pub fn category_label(key: &str) -> &'static str {
    CATEGORIES
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, l)| *l)
        .unwrap_or("Inconnu")
}

pub async fn log_event(
    db: &PgPool,
    discord_id: i64,
    category: &str,
    description: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO members (discord_id) VALUES ($1) ON CONFLICT (discord_id) DO NOTHING")
        .bind(discord_id)
        .execute(db)
        .await?;

    sqlx::query(
        "INSERT INTO mailbox_events (discord_id, category, description) VALUES ($1, $2, $3)",
    )
    .bind(discord_id)
    .bind(category)
    .bind(description)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn count(db: &PgPool, discord_id: i64, category: &str) -> Result<i64> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM mailbox_events WHERE discord_id = $1 AND category = $2",
    )
    .bind(discord_id)
    .bind(category)
    .fetch_one(db)
    .await?;
    Ok(count)
}

pub fn period_cutoff(period: &str) -> Option<chrono::DateTime<Utc>> {
    match period {
        "24h" => Some(Utc::now() - Duration::hours(24)),
        "7j" => Some(Utc::now() - Duration::days(7)),
        "30j" => Some(Utc::now() - Duration::days(30)),
        _ => None,
    }
}

pub async fn list(
    db: &PgPool,
    discord_id: i64,
    category: &str,
    period: &str,
    limit: i64,
) -> Result<Vec<(String, chrono::DateTime<Utc>)>> {
    let rows: Vec<(String, chrono::DateTime<Utc>)> = if let Some(cutoff) = period_cutoff(period) {
        sqlx::query_as(
            "SELECT description, created_at FROM mailbox_events
             WHERE discord_id = $1 AND category = $2 AND created_at >= $3
             ORDER BY created_at DESC LIMIT $4",
        )
        .bind(discord_id)
        .bind(category)
        .bind(cutoff)
        .bind(limit)
        .fetch_all(db)
        .await?
    } else {
        sqlx::query_as(
            "SELECT description, created_at FROM mailbox_events
             WHERE discord_id = $1 AND category = $2
             ORDER BY created_at DESC LIMIT $3",
        )
        .bind(discord_id)
        .bind(category)
        .bind(limit)
        .fetch_all(db)
        .await?
    };
    Ok(rows)
}

pub async fn clear_all(db: &PgPool, discord_id: i64) -> Result<()> {
    sqlx::query("DELETE FROM mailbox_events WHERE discord_id = $1")
        .bind(discord_id)
        .execute(db)
        .await?;
    Ok(())
}

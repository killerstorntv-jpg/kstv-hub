use anyhow::Result;
use sqlx::PgPool;

#[derive(sqlx::FromRow, Clone)]
pub struct Rank {
    pub rank_key: String,
    pub label: String,
    pub price_eur: i32,
    pub tier: String,
}

pub async fn ranks_for_tier(db: &PgPool, tier: &str) -> Result<Vec<Rank>> {
    let rows = sqlx::query_as::<_, Rank>(
        "SELECT rank_key, label, price_eur, tier FROM contributor_ranks WHERE tier = $1 ORDER BY tier_order",
    )
    .bind(tier)
    .fetch_all(db)
    .await?;
    Ok(rows)
}

pub async fn get_rank(db: &PgPool, rank_key: &str) -> Result<Option<Rank>> {
    let row = sqlx::query_as::<_, Rank>(
        "SELECT rank_key, label, price_eur, tier FROM contributor_ranks WHERE rank_key = $1",
    )
    .bind(rank_key)
    .fetch_optional(db)
    .await?;
    Ok(row)
}

pub async fn all_rank_labels(db: &PgPool) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as("SELECT label FROM contributor_ranks")
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().map(|(l,)| l).collect())
}

pub fn tier_color(tier: &str) -> u32 {
    match tier {
        "perm" => 0x99AAB5,
        "etoile" => 0xF1C40F,
        "diamant" => 0x3498DB,
        "couronne" => 0xE91E63,
        "galaxie" => 0x9B59B6,
        _ => 0xFFFFFF,
    }
}

pub async fn create_payment(
    db: &PgPool,
    discord_id: i64,
    rank_key: &str,
    channel_id: i64,
) -> Result<uuid::Uuid> {
    sqlx::query("INSERT INTO members (discord_id) VALUES ($1) ON CONFLICT (discord_id) DO NOTHING")
        .bind(discord_id)
        .execute(db)
        .await?;

    let id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO contribution_payments (discord_id, rank_key, channel_id) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(discord_id)
    .bind(rank_key)
    .bind(channel_id)
    .fetch_one(db)
    .await?;
    Ok(id)
}

#[derive(sqlx::FromRow)]
pub struct Payment {
    pub discord_id: i64,
    pub rank_key: String,
}

pub async fn get_payment(db: &PgPool, id: uuid::Uuid) -> Result<Option<Payment>> {
    let row = sqlx::query_as::<_, Payment>(
        "SELECT discord_id, rank_key FROM contribution_payments WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(row)
}

pub async fn set_method(db: &PgPool, id: uuid::Uuid, method: &str) -> Result<()> {
    sqlx::query("UPDATE contribution_payments SET method = $1 WHERE id = $2")
        .bind(method)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn validate_payment(db: &PgPool, id: uuid::Uuid) -> Result<()> {
    sqlx::query("UPDATE contribution_payments SET status = 'validated' WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_current_rank(db: &PgPool, discord_id: i64, rank_key: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO member_contributions (discord_id, current_rank) VALUES ($1, $2)
         ON CONFLICT (discord_id) DO UPDATE SET current_rank = $2, updated_at = now()",
    )
    .bind(discord_id)
    .bind(rank_key)
    .execute(db)
    .await?;
    Ok(())
}

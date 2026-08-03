use anyhow::Result;
use sqlx::PgPool;

pub async fn ensure_wallet(db: &PgPool, discord_id: i64) -> Result<()> {
    sqlx::query("INSERT INTO members (discord_id) VALUES ($1) ON CONFLICT (discord_id) DO NOTHING")
        .bind(discord_id)
        .execute(db)
        .await?;
    sqlx::query("INSERT INTO wallets (discord_id) VALUES ($1) ON CONFLICT (discord_id) DO NOTHING")
        .bind(discord_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn get_balance(db: &PgPool, discord_id: i64) -> Result<i64> {
    ensure_wallet(db, discord_id).await?;
    let balance: i64 = sqlx::query_scalar("SELECT balance FROM wallets WHERE discord_id = $1")
        .bind(discord_id)
        .fetch_one(db)
        .await?;
    Ok(balance)
}

pub async fn add_balance(db: &PgPool, discord_id: i64, amount: i64) -> Result<i64> {
    ensure_wallet(db, discord_id).await?;
    let balance: i64 = sqlx::query_scalar(
        "UPDATE wallets SET balance = balance + $1, updated_at = now() WHERE discord_id = $2 RETURNING balance",
    )
    .bind(amount)
    .bind(discord_id)
    .fetch_one(db)
    .await?;
    Ok(balance)
}

/// Retire `amount` si le solde est suffisant. Retourne false sinon (aucun changement).
pub async fn try_debit(db: &PgPool, discord_id: i64, amount: i64) -> Result<bool> {
    ensure_wallet(db, discord_id).await?;
    let result = sqlx::query(
        "UPDATE wallets SET balance = balance - $1, updated_at = now()
         WHERE discord_id = $2 AND balance >= $1",
    )
    .bind(amount)
    .bind(discord_id)
    .execute(db)
    .await?;
    Ok(result.rows_affected() > 0)
}

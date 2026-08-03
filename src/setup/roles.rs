use anyhow::Result;
use serenity::builder::EditRole;
use serenity::model::guild::Role;
use serenity::model::id::GuildId;
use serenity::prelude::*;

pub async fn ensure_role(ctx: &Context, guild_id: GuildId, name: &str, color: u32) -> Result<Role> {
    let roles = guild_id.roles(&ctx.http).await?;
    if let Some((_, role)) = roles.iter().find(|(_, r)| r.name == name) {
        return Ok(role.clone());
    }

    let role = guild_id
        .create_role(
            &ctx.http,
            EditRole::new()
                .name(name)
                .colour(color)
                .hoist(false)
                .mentionable(false),
        )
        .await?;
    Ok(role)
}

/// Rôles de base créés de façon idempotente.
pub async fn ensure_moderation_roles(ctx: &Context, guild_id: GuildId) -> Result<()> {
    ensure_role(ctx, guild_id, "Modérateur test", 0x95A5A6).await?;
    ensure_role(ctx, guild_id, "Modérateur", 0x3498DB).await?;
    ensure_role(ctx, guild_id, "Modérateur chef", 0xE67E22).await?;
    ensure_role(ctx, guild_id, "Roi", 0xF1C40F).await?;
    ensure_role(ctx, guild_id, "Reine", 0xE91E63).await?;
    ensure_role(ctx, guild_id, "Musique", 0x9B59B6).await?;
    Ok(())
}

pub async fn ensure_verified_role(ctx: &Context, guild_id: GuildId) -> Result<Role> {
    ensure_role(ctx, guild_id, "Vérifié", 0x57F287).await
}

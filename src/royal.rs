use crate::AppState;
use anyhow::Result;
use chrono::{Duration, Utc};
use serenity::builder::{
    CreateCommand, CreateCommandOption, CreateInteractionResponse,
    CreateInteractionResponseMessage,
};
use serenity::model::application::{CommandInteraction, CommandOptionType};
use serenity::model::id::{GuildId, UserId};
use serenity::model::Permissions;
use serenity::prelude::*;
use std::sync::Arc;

pub async fn register_commands(ctx: &Context, guild_id: GuildId) -> Result<()> {
    for name in ["accepte", "deny"] {
        guild_id.create_command(&ctx.http,
            CreateCommand::new(name)
                .description(if name == "accepte" { "Accepte une demande royale" } else { "Refuse une demande royale" })
                .default_member_permissions(Permissions::ADMINISTRATOR)
                .add_option(
                    CreateCommandOption::new(CommandOptionType::User, "membre", "Membre (optionnel)")
                        .required(false)
                )
        ).await?;
    }
    Ok(())
}

pub async fn handle_command(
    ctx: &Context,
    command: &CommandInteraction,
    state: &Arc<AppState>,
) -> Result<bool> {
    let name = command.data.name.as_str();
    if !["accepte", "deny"].contains(&name) {
        return Ok(false);
    }

    let Some(guild_id) = command.guild_id else { return Ok(true) };

    let member = guild_id.member(&ctx.http, command.user.id).await?;
    let roles = guild_id.roles(&ctx.http).await?;
    let is_royal = member.roles.iter().any(|r| {
        roles.get(r).map(|role| role.name == "Roi" || role.name == "Reine").unwrap_or(false)
    });
    if !is_royal && !member.permissions.map(|p| p.contains(Permissions::ADMINISTRATOR)).unwrap_or(false) {
        command.create_response(&ctx.http, CreateInteractionResponse::Message(
            CreateInteractionResponseMessage::new()
                .content("Seuls le Roi, la Reine ou un administrateur peuvent utiliser cette commande.")
                .ephemeral(true)
        )).await?;
        return Ok(true);
    }

    let target = command.data.options.iter()
        .find(|o| o.name == "membre")
        .and_then(|o| o.value.as_user_id())
        .unwrap_or(command.user.id);

    if name == "accepte" {
        accept(ctx, guild_id, target, command.user.id, state).await?;
    } else {
        deny(ctx, guild_id, target, command.user.id, state).await?;
    }

    command.create_response(&ctx.http, CreateInteractionResponse::Message(
        CreateInteractionResponseMessage::new()
            .content(format!("Action `{}` effectuée sur <@{}>", name, target))
            .ephemeral(true)
    )).await?;

    Ok(true)
}

async fn accept(ctx: &Context, guild_id: GuildId, target: UserId, _royal: UserId, state: &Arc<AppState>) -> Result<()> {
    let channels = guild_id.channels(&ctx.http).await?;
    let royal_voice = channels.values().find(|c| c.name == "vocal-royal").unwrap().id;

    guild_id.move_member(&ctx.http, target, royal_voice).await?;

    let overwrite = serenity::model::channel::PermissionOverwrite {
        allow: Permissions::SPEAK | Permissions::CONNECT,
        deny: Permissions::empty(),
        kind: serenity::model::channel::PermissionOverwriteType::Member(target),
    };
    let edit_channel = serenity::builder::EditChannel::default().permissions(vec![overwrite]);
    royal_voice.edit(&ctx.http, edit_channel).await?;

    sqlx::query(
        "DELETE FROM royal_refusals WHERE guild_id = $1 AND member_id = $2",
    )
    .bind(guild_id.get() as i64)
    .bind(target.get() as i64)
    .execute(&state.db)
    .await?;

    Ok(())
}

async fn deny(ctx: &Context, guild_id: GuildId, target: UserId, royal: UserId, state: &Arc<AppState>) -> Result<()> {
    let channels = guild_id.channels(&ctx.http).await?;
    let waiting_voice = channels.values().find(|c| c.name == "attente-du-roi").unwrap().id;

    guild_id.disconnect_member(&ctx.http, target).await?;

    let expires_at = Utc::now() + Duration::minutes(10);
    sqlx::query(
        "INSERT INTO royal_refusals (guild_id, member_id, refused_by, expires_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(guild_id.get() as i64)
    .bind(target.get() as i64)
    .bind(royal.get() as i64)
    .bind(expires_at)
    .execute(&state.db)
    .await?;

    let count: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM royal_refusals WHERE guild_id = $1 AND member_id = $2 AND expires_at > now()",
    )
    .bind(guild_id.get() as i64)
    .bind(target.get() as i64)
    .fetch_one(&state.db)
    .await?;

    if count >= 3 {
        guild_id.kick(&ctx.http, target).await?;
        tokio::spawn(async move {
            tokio::time::sleep(tokio::time::Duration::from_secs(60)).await;
        });
    }

    Ok(())
}

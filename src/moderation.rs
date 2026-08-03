use crate::AppState;
use anyhow::Result;
use chrono::{Duration, Utc};
use sqlx::Row;
use serenity::builder::{
    CreateCommand, CreateCommandOption, CreateInteractionResponse,
    CreateInteractionResponseMessage,
};
use serenity::model::application::{CommandInteraction, CommandOptionType};
use serenity::model::id::{GuildId, UserId};
use serenity::model::Permissions;
use serenity::prelude::*;
use std::sync::Arc;
use std::time::Duration as StdDuration;

pub async fn register_commands(ctx: &Context, guild_id: GuildId) -> Result<()> {
    let commands = vec![
        ("mute", "Coupe le micro vocal d'un membre (permanent)"),
        ("unmute", "Rétablit le micro vocal d'un membre"),
        ("tempmute", "Coupe temporairement le micro vocal"),
        ("warn", "Enregistre un avertissement"),
        ("derank", "Retire les rôles non protégés"),
    ];

    for (name, desc) in commands {
        let mut cmd = CreateCommand::new(name)
            .description(desc)
            .default_member_permissions(Permissions::MODERATE_MEMBERS)
            .add_option(
                CreateCommandOption::new(CommandOptionType::User, "membre", "Membre visé")
                    .required(true),
            )
            .add_option(
                CreateCommandOption::new(CommandOptionType::String, "raison", "Raison")
                    .required(false),
            );

        if name == "tempmute" {
            cmd = cmd.add_option(
                CreateCommandOption::new(CommandOptionType::Integer, "duree", "Durée en minutes")
                    .required(true)
                    .min_int_value(1),
            );
        }

        guild_id.create_command(&ctx.http, cmd).await?;
    }
    Ok(())
}

pub async fn handle_command(
    ctx: &Context,
    command: &CommandInteraction,
    state: &Arc<AppState>,
) -> Result<bool> {
    let name = command.data.name.as_str();
    if !["mute", "unmute", "tempmute", "warn", "derank"].contains(&name) {
        return Ok(false);
    }

    let Some(guild_id) = command.guild_id else { return Ok(true) };
    let Some(target) = command.data.options.iter()
        .find(|o| o.name == "membre")
        .and_then(|o| o.value.as_user_id())
    else { return Ok(true) };

    let reason = command.data.options.iter()
        .find(|o| o.name == "raison")
        .and_then(|o| o.value.as_str())
        .unwrap_or("Aucune raison");

    let moderator = guild_id.member(&ctx.http, command.user.id).await?;
    let target_member = guild_id.member(&ctx.http, target).await?;

    let mod_top = moderator.roles.iter().map(|r| r.get()).max().unwrap_or(0);
    let target_top = target_member.roles.iter().map(|r| r.get()).max().unwrap_or(0);
    let owner_id = ctx.cache.guild(guild_id).map(|g| g.owner_id).unwrap_or(command.user.id);
    if target_top >= mod_top && command.user.id != owner_id {
        command.create_response(&ctx.http, CreateInteractionResponse::Message(
            CreateInteractionResponseMessage::new()
                .content("Tu ne peux pas sanctionner un membre avec un rôle supérieur ou égal.")
                .ephemeral(true)
        )).await?;
        return Ok(true);
    }

    let channel = ctx.http.get_channel(command.channel_id).await?;
    let is_modo_channel = channel.guild()
        .map(|c| c.name == "commandes-modo")
        .unwrap_or(false);
    if !is_modo_channel {
        command.create_response(&ctx.http, CreateInteractionResponse::Message(
            CreateInteractionResponseMessage::new()
                .content("Cette commande ne peut être utilisée que dans #commandes-modo.")
                .ephemeral(true)
        )).await?;
        return Ok(true);
    }

    match name {
        "mute" => apply_mute(ctx, guild_id, target, command.user.id, reason, None, state).await?,
        "tempmute" => {
            let duree = command.data.options.iter()
                .find(|o| o.name == "duree")
                .and_then(|o| o.value.as_i64())
                .unwrap_or(10);
            let max_duration = get_max_duration(&ctx, guild_id, &moderator).await?;
            if duree > max_duration {
                command.create_response(&ctx.http, CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(format!("Durée maximale autorisée pour ton rôle : {} minutes.", max_duration))
                        .ephemeral(true)
                )).await?;
                return Ok(true);
            }
            let expires = Utc::now() + Duration::minutes(duree);
            apply_mute(ctx, guild_id, target, command.user.id, reason, Some(expires), state).await?;
        }
        "unmute" => remove_mute(ctx, guild_id, target, state).await?,
        "warn" => {
            sqlx::query(
                "INSERT INTO warnings (guild_id, member_id, moderator_id, reason) VALUES ($1, $2, $3, $4)",
            )
            .bind(guild_id.get() as i64)
            .bind(target.get() as i64)
            .bind(command.user.id.get() as i64)
            .bind(reason)
            .execute(&state.db)
            .await?;

            let warns: Vec<(String, chrono::DateTime<Utc>)> = sqlx::query_as::<_, (String, chrono::DateTime<Utc>)>(
                "SELECT reason, created_at FROM warnings WHERE guild_id = $1 AND member_id = $2 ORDER BY created_at DESC LIMIT 5",
            )
            .bind(guild_id.get() as i64)
            .bind(target.get() as i64)
            .fetch_all(&state.db)
            .await?;

            let history = warns.iter()
                .map(|(r, d)| format!("- {}: {}", d.format("%Y-%m-%d"), r))
                .collect::<Vec<_>>()
                .join("\n");

            command.create_response(&ctx.http, CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!(
                        "Avertissement enregistré pour <@{}>.\nHistorique (5 derniers) :\n{}",
                        target, history
                    ))
                    .ephemeral(true)
            )).await?;
        }
        "derank" => {
            let protected = vec!["Vérifié", "Administrateur", "Roi", "Reine", "Modérateur chef"];
            let guild_roles = guild_id.roles(&ctx.http).await?;
            let member = guild_id.member(&ctx.http, target).await?;
            for role_id in &member.roles {
                if let Some(role) = guild_roles.get(role_id) {
                    if !protected.contains(&role.name.as_str()) {
                        member.remove_role(&ctx.http, *role_id).await.ok();
                    }
                }
            }
            command.create_response(&ctx.http, CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!("Rôles non protégés retirés pour <@{}>.", target))
                    .ephemeral(true)
            )).await?;
        }
        _ => {}
    }

    let _ = crate::mailbox::log::log_event(
        &state.db,
        target.get() as i64,
        "moderation",
        &format!("Action {} par {} : {}", name, command.user.name, reason),
    ).await;

    Ok(true)
}

async fn get_max_duration(
    ctx: &Context,
    guild_id: GuildId,
    moderator: &serenity::model::guild::Member,
) -> Result<i64> {
    let roles = guild_id.roles(&ctx.http).await?;
    for role_id in &moderator.roles {
        if let Some(role) = roles.get(role_id) {
            match role.name.as_str() {
                "Modérateur test" => return Ok(10),
                "Modérateur" => return Ok(30),
                "Modérateur chef" => return Ok(300),
                _ => continue,
            }
        }
    }
    Ok(10)
}

async fn apply_mute(
    ctx: &Context,
    guild_id: GuildId,
    target: UserId,
    moderator: UserId,
    reason: &str,
    expires_at: Option<chrono::DateTime<Utc>>,
    state: &Arc<AppState>,
) -> Result<()> {
    let mut member = guild_id.member(&ctx.http, target).await?;
    member.edit(&ctx.http, serenity::builder::EditMember::new().mute(true)).await?;

    sqlx::query(
        "INSERT INTO active_mutes (guild_id, member_id, moderator_id, reason, expires_at) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(guild_id.get() as i64)
    .bind(target.get() as i64)
    .bind(moderator.get() as i64)
    .bind(reason)
    .bind(expires_at)
    .execute(&state.db)
    .await?;

    let duration_str = expires_at.map(|d| format!(" jusqu'à {}", d.format("%H:%M"))).unwrap_or_default();
    let msg = format!("<@{}> a été muté{} (raison : {}).", target, duration_str, reason);
    if let Some((_, c)) = guild_id
        .channels(&ctx.http)
        .await?
        .iter()
        .find(|(_, c)| c.name == "commandes-modo")
    {
        let _ = c.id.say(&ctx.http, msg).await;
    }
    Ok(())
}

async fn remove_mute(ctx: &Context, guild_id: GuildId, target: UserId, state: &Arc<AppState>) -> Result<()> {
    let mut member = guild_id.member(&ctx.http, target).await?;
    member.edit(&ctx.http, serenity::builder::EditMember::new().mute(false)).await?;

    sqlx::query(
        "DELETE FROM active_mutes WHERE guild_id = $1 AND member_id = $2",
    )
    .bind(guild_id.get() as i64)
    .bind(target.get() as i64)
    .execute(&state.db)
    .await?;

    Ok(())
}

pub fn start_mute_expiry_worker(ctx: Context, state: Arc<AppState>) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(StdDuration::from_secs(30)).await;
            let rows = sqlx::query(
                "SELECT guild_id, member_id FROM active_mutes WHERE expires_at IS NOT NULL AND expires_at <= now()",
            )
            .fetch_all(&state.db)
            .await;
            if let Ok(rows) = rows {
                for row in rows {
                    let guild_id_res = row.try_get::<i64, _>("guild_id");
                    let member_res = row.try_get::<i64, _>("member_id");
                    if let (Ok(guild_id), Ok(member_id)) = (guild_id_res, member_res) {
                        let guild_id = GuildId::new(guild_id as u64);
                        let member = UserId::new(member_id as u64);
                        let _ = remove_mute(&ctx, guild_id, member, &state).await;
                    }
                }
            }
        }
    });
}

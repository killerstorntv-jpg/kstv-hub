use crate::setup::channels::{ensure_category, ensure_text_channel};
use crate::AppState;
use anyhow::Result;
use serenity::builder::{
    CreateCommand, CreateCommandOption, CreateInteractionResponse, CreateInteractionResponseMessage,
};
use serenity::model::application::{CommandInteraction, CommandOptionType};
use serenity::model::channel::{PermissionOverwrite, PermissionOverwriteType};
use serenity::model::id::GuildId;
use serenity::model::Permissions;
use serenity::prelude::*;

pub async fn register_command(ctx: &Context, guild_id: GuildId) -> Result<()> {
    let command = CreateCommand::new("activater")
        .description("Affiche l'activité d'un membre dans un salon privé (staff uniquement)")
        .default_member_permissions(Permissions::ADMINISTRATOR)
        .add_option(
            CreateCommandOption::new(CommandOptionType::User, "membre", "Le membre à consulter")
                .required(true),
        );

    guild_id.create_command(&ctx.http, command).await?;
    Ok(())
}

pub async fn handle_command(ctx: &Context, command: &CommandInteraction) -> Result<bool> {
    if command.data.name != "activater" {
        return Ok(false);
    }
    let Some(guild_id) = command.guild_id else {
        return Ok(true);
    };
    let Some(target) = command
        .data
        .options
        .iter()
        .find(|o| o.name == "membre")
        .and_then(|o| o.value.as_user_id())
    else {
        return Ok(true);
    };

    let data = ctx.data.read().await;
    let state = data
        .get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone();
    drop(data);

    let member = guild_id.member(&ctx.http, target).await?;
    let voice_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM mailbox_events WHERE discord_id = $1 AND category = 'voice'",
    )
    .bind(target.get() as i64)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let current_voice = ctx
        .cache
        .guild(guild_id)
        .and_then(|g| g.voice_states.get(&target).and_then(|vs| vs.channel_id))
        .and_then(|cid| ctx.cache.channel(cid).map(|c| c.name.clone()));

    let category = ensure_category(ctx, guild_id, "Activité").await?;
    let overwrites = vec![
        PermissionOverwrite {
            allow: Permissions::empty(),
            deny: Permissions::VIEW_CHANNEL,
            kind: PermissionOverwriteType::Role(serenity::model::id::RoleId::new(guild_id.get())),
        },
        PermissionOverwrite {
            allow: Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES,
            deny: Permissions::empty(),
            kind: PermissionOverwriteType::Member(command.user.id),
        },
    ];

    let channel_name = format!("activite-{}", member.user.name.to_lowercase());
    let (channel, _) =
        ensure_text_channel(ctx, guild_id, &channel_name, category.id, overwrites).await?;

    let content = format!(
        "**ID** : {}\n**Pseudo** : {}\n**A rejoint le serveur** : <t:{}:F>\n\
         **Statut vocal actuel** : {}\n**Entrées/sorties vocal enregistrées** : {}\n\n\
         _Suivi simplifié pour l'instant : pas encore de temps de jeu par titre précis, seulement l'activité vocale globale._",
        target,
        member.user.name,
        member.joined_at.map(|t| t.unix_timestamp()).unwrap_or(0),
        current_voice.unwrap_or_else(|| "hors vocal".to_string()),
        voice_count,
    );
    channel.id.say(&ctx.http, content).await.ok();

    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!("Salon d'activité : <#{}>", channel.id))
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(true)
}

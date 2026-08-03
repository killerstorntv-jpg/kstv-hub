use crate::setup::channels::{ensure_category, ensure_text_channel};
use crate::AppState;
use anyhow::Result;
use serenity::builder::{
    CreateActionRow, CreateButton, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage,
};
use serenity::model::application::Interaction;
use serenity::model::channel::{PermissionOverwrite, PermissionOverwriteType};
use serenity::model::id::{ChannelId, GuildId, UserId};
use serenity::model::Permissions;
use serenity::prelude::*;
use std::sync::Arc;

const SUPPORT_BUTTON: &str = "ticket_open_support";

/// Ouvre un salon privé de ticket, réutilisable par n'importe quel module
/// (contribuable, demande de création de jeu, plainte, support...).
pub async fn open_ticket(
    ctx: &Context,
    guild_id: GuildId,
    opener_id: UserId,
    kind: &str,
    channel_name: &str,
    intro_message: &str,
    state: &Arc<AppState>,
) -> Result<ChannelId> {
    let category = ensure_category(ctx, guild_id, "Tickets").await?;

    let everyone = serenity::model::id::RoleId::new(guild_id.get());
    let overwrites = vec![
        PermissionOverwrite {
            allow: Permissions::empty(),
            deny: Permissions::VIEW_CHANNEL,
            kind: PermissionOverwriteType::Role(everyone),
        },
        PermissionOverwrite {
            allow: Permissions::VIEW_CHANNEL
                | Permissions::SEND_MESSAGES
                | Permissions::READ_MESSAGE_HISTORY,
            deny: Permissions::empty(),
            kind: PermissionOverwriteType::Member(opener_id),
        },
    ];

    let (channel, created) =
        ensure_text_channel(ctx, guild_id, channel_name, category.id, overwrites).await?;

    if created {
        sqlx::query(
            "INSERT INTO tickets (channel_id, guild_id, opener_id, kind) VALUES ($1, $2, $3, $4)",
        )
        .bind(channel.id.get() as i64)
        .bind(guild_id.get() as i64)
        .bind(opener_id.get() as i64)
        .bind(kind)
        .execute(&state.db)
        .await
        .ok();
        channel.id.say(&ctx.http, intro_message).await.ok();
    }

    Ok(channel.id)
}

pub async fn send_support_panel(ctx: &Context, channel_id: ChannelId) -> Result<()> {
    let button = CreateButton::new(SUPPORT_BUTTON).label("Ouvrir un ticket support");
    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content("Besoin d'aide ? Ouvre un ticket privé.")
                .components(vec![CreateActionRow::Buttons(vec![button])]),
        )
        .await?;
    Ok(())
}

pub async fn handle_interaction(ctx: &Context, interaction: &Interaction) -> Result<()> {
    let Interaction::Component(component) = interaction else {
        return Ok(());
    };
    if component.data.custom_id != SUPPORT_BUTTON {
        return Ok(());
    }
    let Some(guild_id) = component.guild_id else {
        return Ok(());
    };

    let data = ctx.data.read().await;
    let state = data
        .get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone();
    drop(data);

    let channel_name = format!("ticket-support-{}", component.user.name.to_lowercase());
    let channel_id = open_ticket(
        ctx,
        guild_id,
        component.user.id,
        "support",
        &channel_name,
        &format!("{} a ouvert un ticket support.", component.user.mention()),
        &state,
    )
    .await?;

    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!("Ton ticket : <#{channel_id}>"))
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

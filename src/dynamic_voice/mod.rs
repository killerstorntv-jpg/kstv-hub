use crate::AppState;
use anyhow::Result;
use serenity::all::InputTextStyle;
use serenity::builder::{
    CreateActionRow, CreateButton, CreateChannel, CreateInputText, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateModal, CreateSelectMenu,
    CreateSelectMenuKind, EditChannel,
};
use serenity::model::application::{
    ComponentInteraction, ComponentInteractionDataKind, Interaction, ModalInteraction,
};
use serenity::model::channel::ChannelType;
use serenity::model::id::{ChannelId, GuildId, UserId};
use serenity::model::voice::VoiceState;
use serenity::model::Permissions;
use serenity::prelude::*;
use std::sync::Arc;

const HUB_NAME: &str = "Vocal 1";

pub async fn handle_voice_state_update(
    ctx: &Context,
    old: Option<&VoiceState>,
    new: &VoiceState,
    state: &Arc<AppState>,
) {
    let Some(guild_id) = new.guild_id else { return };

    if let Some(channel_id) = new.channel_id {
        if is_hub(ctx, channel_id).await {
            spawn_channel(ctx, guild_id, channel_id, new.user_id, state)
                .await
                .ok();
        }
    }

    if let Some(old_channel) = old.and_then(|s| s.channel_id) {
        if old_channel != new.channel_id.unwrap_or(ChannelId::new(0)) {
            cleanup_if_empty(ctx, guild_id, old_channel, state)
                .await
                .ok();
        }
    }
}

async fn is_hub(ctx: &Context, channel_id: ChannelId) -> bool {
    ctx.http
        .get_channel(channel_id)
        .await
        .ok()
        .and_then(|c| c.guild())
        .map(|c| c.name == HUB_NAME)
        .unwrap_or(false)
}

async fn spawn_channel(
    ctx: &Context,
    guild_id: GuildId,
    hub_id: ChannelId,
    user_id: UserId,
    state: &Arc<AppState>,
) -> Result<()> {
    let hub = ctx
        .http
        .get_channel(hub_id)
        .await?
        .guild()
        .ok_or_else(|| anyhow::anyhow!("pas un salon de guilde"))?;
    let username = ctx
        .http
        .get_user(user_id)
        .await
        .map(|u| u.name)
        .unwrap_or_else(|_| "membre".to_string());

    let new_channel = guild_id
        .create_channel(
            &ctx.http,
            CreateChannel::new(format!("🔊 Salon de {username}"))
                .kind(ChannelType::Voice)
                .category(hub.parent_id.unwrap_or(hub_id)),
        )
        .await?;

    guild_id
        .move_member(&ctx.http, user_id, new_channel.id)
        .await
        .ok();

    sqlx::query(
        "INSERT INTO dynamic_voice_channels (channel_id, guild_id, creator_id) VALUES ($1, $2, $3)",
    )
    .bind(new_channel.id.get() as i64)
    .bind(guild_id.get() as i64)
    .bind(user_id.get() as i64)
    .execute(&state.db)
    .await?;

    send_panel(ctx, new_channel.id).await.ok();

    Ok(())
}

async fn cleanup_if_empty(
    ctx: &Context,
    guild_id: GuildId,
    channel_id: ChannelId,
    state: &Arc<AppState>,
) -> Result<()> {
    let is_tracked: Option<(i64,)> =
        sqlx::query_as("SELECT creator_id FROM dynamic_voice_channels WHERE channel_id = $1")
            .bind(channel_id.get() as i64)
            .fetch_optional(&state.db)
            .await?;
    if is_tracked.is_none() {
        return Ok(());
    }

    let count = ctx
        .cache
        .guild(guild_id)
        .map(|g| {
            g.voice_states
                .values()
                .filter(|vs| vs.channel_id == Some(channel_id))
                .count()
        })
        .unwrap_or(0);

    if count == 0 {
        channel_id.delete(&ctx.http).await.ok();
        sqlx::query("DELETE FROM dynamic_voice_channels WHERE channel_id = $1")
            .bind(channel_id.get() as i64)
            .execute(&state.db)
            .await
            .ok();
    }

    Ok(())
}

async fn send_panel(ctx: &Context, channel_id: ChannelId) -> Result<()> {
    let buttons = vec![
        CreateButton::new(format!("dvc_rename_{channel_id}")).label("Renommer"),
        CreateButton::new(format!("dvc_kick_{channel_id}")).label("Kick"),
        CreateButton::new(format!("dvc_lock_{channel_id}")).label("Verrouiller/Déverrouiller"),
        CreateButton::new(format!("dvc_limit_{channel_id}")).label("Nombre max"),
    ];

    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content("Ton salon vocal, gère-le avec les boutons ci-dessous.")
                .components(vec![CreateActionRow::Buttons(buttons)]),
        )
        .await?;
    Ok(())
}

async fn get_state(ctx: &Context) -> Arc<AppState> {
    let data = ctx.data.read().await;
    data.get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone()
}

async fn is_creator(state: &Arc<AppState>, channel_id: u64, user_id: u64) -> bool {
    sqlx::query_scalar::<_, i64>(
        "SELECT creator_id FROM dynamic_voice_channels WHERE channel_id = $1",
    )
    .bind(channel_id as i64)
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten()
    .map(|creator| creator as u64 == user_id)
    .unwrap_or(false)
}

pub async fn handle_interaction(ctx: &Context, interaction: &Interaction) -> Result<()> {
    match interaction {
        Interaction::Component(component) => route_component(ctx, component).await?,
        Interaction::Modal(modal) => route_modal(ctx, modal).await?,
        _ => {}
    }
    Ok(())
}

async fn route_component(ctx: &Context, interaction: &ComponentInteraction) -> Result<()> {
    let id = interaction.data.custom_id.as_str();

    let (prefix, channel_id_str) = match id.rsplit_once('_') {
        Some((p, c)) if p.starts_with("dvc_") => (p, c),
        _ => return Ok(()),
    };
    let Ok(channel_id) = channel_id_str.parse::<u64>() else {
        return Ok(());
    };

    let state = get_state(ctx).await;
    if !is_creator(&state, channel_id, interaction.user.id.get()).await {
        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("Seul le créateur du salon peut faire ça.")
                        .ephemeral(true),
                ),
            )
            .await
            .ok();
        return Ok(());
    }

    match prefix {
        "dvc_rename" => {
            let input = CreateInputText::new(InputTextStyle::Short, "Nouveau nom", "new_name")
                .required(true);
            let modal = CreateModal::new(
                format!("dvc_rename_modal_{channel_id}"),
                "Renommer le salon",
            )
            .components(vec![CreateActionRow::InputText(input)]);
            interaction
                .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
                .await?;
        }
        "dvc_kick" => {
            let menu = CreateSelectMenu::new(
                format!("dvc_kick_select_{channel_id}"),
                CreateSelectMenuKind::User {
                    default_users: None,
                },
            )
            .placeholder("Choisis un membre à exclure");
            interaction
                .create_response(
                    &ctx.http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .components(vec![CreateActionRow::SelectMenu(menu)])
                            .ephemeral(true),
                    ),
                )
                .await?;
        }
        "dvc_kick_select" => {
            if let ComponentInteractionDataKind::UserSelect { values } = &interaction.data.kind {
                if let Some(target) = values.first() {
                    if let Some(guild_id) = interaction.guild_id {
                        guild_id.disconnect_member(&ctx.http, *target).await.ok();
                    }
                }
            }
            interaction
                .create_response(
                    &ctx.http,
                    CreateInteractionResponse::UpdateMessage(
                        CreateInteractionResponseMessage::new()
                            .content("Membre exclu.")
                            .components(vec![]),
                    ),
                )
                .await
                .ok();
        }
        "dvc_lock" => {
            toggle_lock(ctx, &state, ChannelId::new(channel_id), interaction).await?;
        }
        "dvc_limit" => {
            let input = CreateInputText::new(
                InputTextStyle::Short,
                "Nombre max de membres (0 = illimité)",
                "limit",
            )
            .required(true);
            let modal =
                CreateModal::new(format!("dvc_limit_modal_{channel_id}"), "Limite de membres")
                    .components(vec![CreateActionRow::InputText(input)]);
            interaction
                .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
                .await?;
        }
        _ => {}
    }

    Ok(())
}

async fn toggle_lock(
    ctx: &Context,
    state: &Arc<AppState>,
    channel_id: ChannelId,
    interaction: &ComponentInteraction,
) -> Result<()> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };

    let locked: bool =
        sqlx::query_scalar("SELECT locked FROM dynamic_voice_channels WHERE channel_id = $1")
            .bind(channel_id.get() as i64)
            .fetch_optional(&state.db)
            .await?
            .unwrap_or(false);

    let new_locked = !locked;
    let everyone = serenity::model::id::RoleId::new(guild_id.get());

    let mut perms = vec![];
    if new_locked {
        perms.push(serenity::model::channel::PermissionOverwrite {
            allow: Permissions::empty(),
            deny: Permissions::CONNECT,
            kind: serenity::model::channel::PermissionOverwriteType::Role(everyone),
        });
    }

    channel_id
        .edit(&ctx.http, EditChannel::new().permissions(perms))
        .await
        .ok();

    sqlx::query("UPDATE dynamic_voice_channels SET locked = $1 WHERE channel_id = $2")
        .bind(new_locked)
        .bind(channel_id.get() as i64)
        .execute(&state.db)
        .await
        .ok();

    interaction
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(if new_locked {
                        "Salon verrouillé."
                    } else {
                        "Salon déverrouillé."
                    })
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

async fn route_modal(ctx: &Context, interaction: &ModalInteraction) -> Result<()> {
    let id = interaction.data.custom_id.as_str();

    if let Some(channel_id) = id.strip_prefix("dvc_rename_modal_") {
        if let Some(value) = extract_value(interaction) {
            if let Ok(cid) = channel_id.parse::<u64>() {
                ChannelId::new(cid)
                    .edit(&ctx.http, EditChannel::new().name(value))
                    .await
                    .ok();
            }
        }
        ack(ctx, interaction, "Salon renommé.").await?;
    } else if let Some(channel_id) = id.strip_prefix("dvc_limit_modal_") {
        if let Some(value) = extract_value(interaction) {
            if let (Ok(cid), Ok(limit)) = (channel_id.parse::<u64>(), value.parse::<u32>()) {
                ChannelId::new(cid)
                    .edit(&ctx.http, EditChannel::new().user_limit(limit))
                    .await
                    .ok();
            }
        }
        ack(ctx, interaction, "Limite mise à jour.").await?;
    }

    Ok(())
}

fn extract_value(interaction: &ModalInteraction) -> Option<String> {
    for row in &interaction.data.components {
        for component in &row.components {
            if let serenity::model::application::ActionRowComponent::InputText(input) = component {
                if let Some(value) = &input.value {
                    if !value.trim().is_empty() {
                        return Some(value.trim().to_string());
                    }
                }
            }
        }
    }
    None
}

async fn ack(ctx: &Context, interaction: &ModalInteraction, content: &str) -> Result<()> {
    interaction
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

pub(crate) mod gemini;

use crate::setup::channels::{ensure_category, ensure_text_channel};
use crate::AppState;
use anyhow::Result;
use serenity::all::InputTextStyle;
use serenity::builder::{
    CreateActionRow, CreateButton, CreateInputText, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateModal,
};
use serenity::model::application::{ComponentInteraction, Interaction, ModalInteraction};
use serenity::model::channel::{Message, PermissionOverwrite, PermissionOverwriteType};
use serenity::model::id::{ChannelId, GuildId, RoleId};
use serenity::model::Permissions;
use serenity::prelude::*;
use std::sync::Arc;

const BUTTON_ID: &str = "chatia_configure_key";
const MODAL_ID: &str = "chatia_key_modal";

pub async fn send_panel(ctx: &Context, channel_id: ChannelId) -> Result<()> {
    let button = CreateButton::new(BUTTON_ID).label("Configurer ma clé Gemini");

    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content(
                    "Fournis ta propre clé Gemini pour discuter avec l'IA dans un salon privé rien qu'à toi. \
                     Cette même clé sera aussi utilisée pour #avatar.",
                )
                .components(vec![CreateActionRow::Buttons(vec![button])]),
        )
        .await?;
    Ok(())
}

pub async fn handle_interaction(ctx: &Context, interaction: &Interaction) -> Result<()> {
    match interaction {
        Interaction::Component(component) if component.data.custom_id == BUTTON_ID => {
            handle_button(ctx, component).await?;
        }
        Interaction::Modal(modal) if modal.data.custom_id == MODAL_ID => {
            let state = get_state(ctx).await;
            handle_modal(ctx, modal, &state).await?;
        }
        _ => {}
    }
    Ok(())
}

async fn get_state(ctx: &Context) -> Arc<AppState> {
    let data = ctx.data.read().await;
    data.get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone()
}

async fn handle_button(ctx: &Context, interaction: &ComponentInteraction) -> Result<()> {
    let input =
        CreateInputText::new(InputTextStyle::Short, "Clé API Gemini", "api_key").required(true);
    let modal = CreateModal::new(MODAL_ID, "Configurer Gemini")
        .components(vec![CreateActionRow::InputText(input)]);

    interaction
        .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
        .await?;
    Ok(())
}

async fn handle_modal(
    ctx: &Context,
    interaction: &ModalInteraction,
    state: &Arc<AppState>,
) -> Result<()> {
    let Some(api_key) = extract_key(interaction) else {
        return Ok(());
    };

    let discord_id = interaction.user.id.get() as i64;

    sqlx::query("INSERT INTO members (discord_id) VALUES ($1) ON CONFLICT (discord_id) DO NOTHING")
        .bind(discord_id)
        .execute(&state.db)
        .await?;

    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };

    let channel_id = get_or_create_private_channel(
        ctx,
        guild_id,
        interaction.user.id.get(),
        &interaction.user.name,
    )
    .await?;

    sqlx::query(
        "INSERT INTO gemini_keys (discord_id, api_key, private_channel_id) VALUES ($1, $2, $3)
         ON CONFLICT (discord_id) DO UPDATE SET api_key = $2, private_channel_id = $3",
    )
    .bind(discord_id)
    .bind(&api_key)
    .bind(channel_id.get() as i64)
    .execute(&state.db)
    .await?;

    interaction
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!(
                        "C'est configuré, rejoins ton salon privé : <#{channel_id}>"
                    ))
                    .ephemeral(true),
            ),
        )
        .await?;

    channel_id
        .say(
            &ctx.http,
            "Salon prêt. Écris-moi ce que tu veux, je réponds avec Gemini.",
        )
        .await
        .ok();

    Ok(())
}

fn extract_key(interaction: &ModalInteraction) -> Option<String> {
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

async fn get_or_create_private_channel(
    ctx: &Context,
    guild_id: GuildId,
    user_id: u64,
    username: &str,
) -> Result<ChannelId> {
    let category = ensure_category(ctx, guild_id, "IA Privé").await?;

    let everyone = RoleId::new(guild_id.get());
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
            kind: PermissionOverwriteType::Member(serenity::model::id::UserId::new(user_id)),
        },
    ];

    let name = format!("ia-{username}");
    let channel = ensure_text_channel(ctx, guild_id, &name, category.id, overwrites).await?;
    Ok(channel.0.id)
}

pub async fn handle_message(ctx: &Context, msg: &Message) -> Result<()> {
    if msg.author.bot {
        return Ok(());
    }

    let state = get_state(ctx).await;

    let row: Option<(String,)> =
        sqlx::query_as("SELECT api_key FROM gemini_keys WHERE private_channel_id = $1")
            .bind(msg.channel_id.get() as i64)
            .fetch_optional(&state.db)
            .await?;

    let Some((api_key,)) = row else {
        return Ok(());
    };

    match gemini::ask(&api_key, &msg.content).await {
        Ok(reply) => {
            msg.reply(&ctx.http, reply).await.ok();
        }
        Err(e) => {
            msg.reply(
                &ctx.http,
                "Erreur avec la clé Gemini fournie, vérifie qu'elle est valide.",
            )
            .await
            .ok();
            tracing::warn!("Erreur Gemini: {e:?}");
        }
    }

    Ok(())
}

/// Réutilisable par le futur module #avatar : récupère la clé Gemini d'un membre si elle existe.
pub async fn get_key(discord_id: u64, state: &Arc<AppState>) -> Option<String> {
    sqlx::query_scalar::<_, String>("SELECT api_key FROM gemini_keys WHERE discord_id = $1")
        .bind(discord_id as i64)
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten()
}

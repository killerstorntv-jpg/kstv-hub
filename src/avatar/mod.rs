use crate::chat_ia;
use crate::setup::channels::{ensure_category, ensure_text_channel};
use crate::AppState;
use anyhow::Result;
use serenity::builder::{
    CreateActionRow, CreateButton, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage,
};
use serenity::model::application::{ComponentInteraction, Interaction};
use serenity::model::channel::{Message, PermissionOverwrite, PermissionOverwriteType};
use serenity::model::id::{ChannelId, GuildId, RoleId};
use serenity::model::Permissions;
use serenity::prelude::*;
use std::sync::Arc;

const BUTTON_ID: &str = "avatar_start";

const SYSTEM_PROMPT: &str = "Tu aides un membre Discord à décrire l'avatar qu'il veut. \
Pose des questions courtes pour affiner style, couleurs, ambiance. Réponds toujours en français, \
de façon concise.";

pub async fn send_panel(ctx: &Context, channel_id: ChannelId) -> Result<()> {
    let button = CreateButton::new(BUTTON_ID).label("Créer/modifier mon avatar");

    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content("Clique pour créer ou modifier ton avatar dans un salon privé (nécessite ta clé Gemini configurée dans #chat-ia).")
                .components(vec![CreateActionRow::Buttons(vec![button])]),
        )
        .await?;
    Ok(())
}

pub async fn handle_interaction(ctx: &Context, interaction: &Interaction) -> Result<()> {
    if let Interaction::Component(component) = interaction {
        if component.data.custom_id == BUTTON_ID {
            handle_button(ctx, component).await?;
        }
    }
    Ok(())
}

async fn handle_button(ctx: &Context, interaction: &ComponentInteraction) -> Result<()> {
    let state = get_state(ctx).await;

    let Some(_key) = chat_ia::get_key(interaction.user.id.get(), &state).await else {
        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("Configure d'abord ta clé Gemini dans #chat-ia avant d'utiliser #avatar.")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    };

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
        "INSERT INTO avatar_sessions (discord_id, private_channel_id) VALUES ($1, $2)
         ON CONFLICT (discord_id) DO UPDATE SET private_channel_id = $2",
    )
    .bind(interaction.user.id.get() as i64)
    .bind(channel_id.get() as i64)
    .execute(&state.db)
    .await?;

    interaction
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!("Ton salon avatar : <#{channel_id}>"))
                    .ephemeral(true),
            ),
        )
        .await?;

    channel_id
        .say(
            &ctx.http,
            "Décris l'avatar que tu veux (style, couleurs, ambiance), on l'affine ensemble. \
             (Génération d'image à venir : pour l'instant on discute du concept.)",
        )
        .await
        .ok();

    Ok(())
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

    let name = format!("avatar-{username}");
    let (channel, _) = ensure_text_channel(ctx, guild_id, &name, category.id, overwrites).await?;
    Ok(channel.id)
}

pub async fn handle_message(ctx: &Context, msg: &Message) -> Result<()> {
    if msg.author.bot {
        return Ok(());
    }

    let state = get_state(ctx).await;

    let is_avatar_channel: Option<(i64,)> =
        sqlx::query_as("SELECT discord_id FROM avatar_sessions WHERE private_channel_id = $1")
            .bind(msg.channel_id.get() as i64)
            .fetch_optional(&state.db)
            .await?;

    let Some((discord_id,)) = is_avatar_channel else {
        return Ok(());
    };

    let Some(_api_key) = chat_ia::get_key(discord_id as u64, &state).await else {
        return Ok(());
    };

    let prompt = format!("{SYSTEM_PROMPT}\n\nMessage du membre : {}", msg.content);

    match generate_image(&prompt).await {
        Ok(image_bytes) => {
            let attachment = serenity::builder::CreateAttachment::bytes(image_bytes, "avatar.png");
            msg.channel_id
                .send_message(&ctx.http, CreateMessage::new().content("Voici ton avatar généré :").add_file(attachment))
                .await?;
        }
        Err(e) => {
            msg.reply(
                &ctx.http,
                "Impossible de générer l'image pour le moment. Vérifie la configuration de l'API DALL-E/OpenAI.",
            )
            .await
            .ok();
            tracing::warn!("Erreur génération avatar : {e:?}");
        }
    }

    Ok(())
}

async fn generate_image(prompt: &str) -> Result<Vec<u8>> {
    let api_key = std::env::var("DALLE_API_KEY")
        .or_else(|_| std::env::var("OPENAI_API_KEY"))
        .map_err(|_| anyhow::anyhow!("DALLE_API_KEY ou OPENAI_API_KEY manquant"))?;

    let client = reqwest::Client::new();
    let body = serde_json::json!({
        "prompt": prompt,
        "n": 1,
        "size": "1024x1024"
    });

    let response = client
        .post("https://api.openai.com/v1/images/generations")
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await?;

    if !response.status().is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(anyhow::anyhow!("API image échouée : {text}"));
    }

    let data: serde_json::Value = response.json().await?;
    let base64_data = data["data"][0]["b64_json"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("Réponse image invalide"))?;

    let bytes = base64::decode(base64_data)?;
    Ok(bytes)
}

async fn get_state(ctx: &Context) -> Arc<AppState> {
    let data = ctx.data.read().await;
    data.get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone()
}

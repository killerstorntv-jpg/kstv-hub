use crate::AppState;
use anyhow::Result;
use serenity::builder::{
    CreateActionRow, CreateButton, CreateChannel, CreateInputText, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateModal,
};
use serenity::model::application::InputTextStyle;
use serenity::model::application::{ComponentInteraction, ModalInteraction};
use serenity::model::channel::{ChannelType, PermissionOverwrite, PermissionOverwriteType};
use serenity::model::id::{GuildId, UserId};
use serenity::model::Permissions;
use serenity::prelude::*;
use std::sync::Arc;

pub async fn handle_team_setup(
    ctx: &Context,
    interaction: &ComponentInteraction,
    state: &Arc<AppState>,
) -> Result<()> {
    let discord_id = interaction.user.id.get() as i64;
    let rank: Option<String> = sqlx::query_scalar::<_, String>(
        "SELECT current_rank FROM member_contributions WHERE discord_id = $1",
    )
    .bind(discord_id)
    .fetch_optional(&state.db)
    .await?;

    let is_eligible = rank
        .as_deref()
        .map(|r| r.starts_with("couronne") || r.starts_with("galaxie") || r.starts_with("diamant"))
        .unwrap_or(false);

    if !is_eligible {
        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("Seuls les rangs Couronne, Galaxie ou Diamant peuvent créer une Team.")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }

    let modal = CreateModal::new("team_setup_modal", "Configurer ma Team")
        .components(vec![
            CreateActionRow::InputText(
                CreateInputText::new(InputTextStyle::Short, "Nom de la Team", "team_name")
                    .required(true)
                    .min_length(3)
                    .max_length(32),
            ),
            CreateActionRow::InputText(
                CreateInputText::new(InputTextStyle::Short, "Nom du salon vocal", "voice_name")
                    .required(true)
                    .min_length(2)
                    .max_length(32),
            ),
        ]);

    interaction
        .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
        .await?;
    Ok(())
}

pub async fn handle_team_modal(
    ctx: &Context,
    interaction: &ModalInteraction,
    state: &Arc<AppState>,
) -> Result<()> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };

    let mut team_name = String::new();
    let mut voice_name = String::new();

    for row in &interaction.data.components {
        for comp in &row.components {
            if let serenity::model::application::ActionRowComponent::InputText(input) = comp {
                if let Some(val) = &input.value {
                    if input.custom_id == "team_name" {
                        team_name = val.trim().to_string();
                    }
                    if input.custom_id == "voice_name" {
                        voice_name = val.trim().to_string();
                    }
                }
            }
        }
    }

    if team_name.len() < 3 || team_name.len() > 32 {
        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("Le nom de la Team doit faire entre 3 et 32 caractères.")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }

    let existing: Option<String> = sqlx::query_scalar::<_, String>(
        "SELECT name FROM contributor_teams WHERE guild_id = $1 AND name = $2",
    )
    .bind(guild_id.get() as i64)
    .bind(team_name.clone())
    .fetch_optional(&state.db)
    .await?;

    if existing.is_some() {
        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("Ce nom de Team est déjà utilisé.")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }

    // Créer le rôle Team
    let role = crate::setup::roles::ensure_role(
        ctx,
        guild_id,
        &format!("Team {}", team_name),
        0x9B59B6,
    )
    .await?;

    // Catégorie privée
    let category = crate::setup::channels::ensure_category(ctx, guild_id, &format!("👑 {}", team_name))
        .await?;

    let everyone = serenity::model::id::RoleId::new(guild_id.get());
    let overwrites = vec![
        PermissionOverwrite {
            allow: Permissions::empty(),
            deny: Permissions::VIEW_CHANNEL | Permissions::CONNECT,
            kind: PermissionOverwriteType::Role(everyone),
        },
        PermissionOverwrite {
            allow: Permissions::VIEW_CHANNEL
                | Permissions::SEND_MESSAGES
                | Permissions::CONNECT
                | Permissions::SPEAK
                | Permissions::READ_MESSAGE_HISTORY,
            deny: Permissions::empty(),
            kind: PermissionOverwriteType::Role(role.id),
        },
        PermissionOverwrite {
            allow: Permissions::VIEW_CHANNEL
                | Permissions::SEND_MESSAGES
                | Permissions::CONNECT
                | Permissions::SPEAK
                | Permissions::READ_MESSAGE_HISTORY,
            deny: Permissions::empty(),
            kind: PermissionOverwriteType::Member(interaction.user.id),
        },
    ];

    let management = guild_id
        .create_channel(
            &ctx.http,
            CreateChannel::new("gestion-team")
                .kind(ChannelType::Text)
                .category(category.id)
                .permissions(overwrites.clone()),
        )
        .await?;

    let voice = guild_id
        .create_channel(
            &ctx.http,
            CreateChannel::new(voice_name)
                .kind(ChannelType::Voice)
                .category(category.id)
                .permissions(overwrites.clone()),
        )
        .await?;

    // Attribuer le rôle au propriétaire
    let member = guild_id.member(&ctx.http, interaction.user.id).await?;
    member.add_role(&ctx.http, role.id).await?;

    sqlx::query(
        "INSERT INTO contributor_teams 
         (owner_id, guild_id, name, role_id, category_id, management_channel_id, voice_channel_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (owner_id) DO UPDATE SET 
             name = $3, role_id = $4, category_id = $5, 
             management_channel_id = $6, voice_channel_id = $7",
    )
    .bind(interaction.user.id.get() as i64)
    .bind(guild_id.get() as i64)
    .bind(team_name.clone())
    .bind(role.id.get() as i64)
    .bind(category.id.get() as i64)
    .bind(management.id.get() as i64)
    .bind(voice.id.get() as i64)
    .execute(&state.db)
    .await?;

    // Panneau de gestion de la Team
    let panel = CreateActionRow::Buttons(vec![
        CreateButton::new(format!("team_add_{}", interaction.user.id)).label("Ajouter un membre"),
        CreateButton::new(format!("team_remove_{}", interaction.user.id)).label("Retirer un membre"),
        CreateButton::new(format!("team_rename_{}", interaction.user.id)).label("Renommer"),
    ]);

    management
        .id
        .say(
            &ctx.http,
            format!(
                "Bienvenue dans votre Team **{}** ! Utilisez les boutons ci-dessous pour gérer les membres.",
                team_name
            ),
        )
        .await?;

    management
        .id
        .send_message(&ctx.http, CreateMessage::new().components(vec![panel]))
        .await?;

    interaction
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!(
                        "Team **{}** créée ! Accédez à <#{}> et <#{}>.",
                        team_name, management.id, voice.id
                    ))
                    .ephemeral(true),
            ),
        )
        .await?;

    Ok(())
}

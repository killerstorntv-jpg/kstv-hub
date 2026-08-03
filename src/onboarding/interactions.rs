use super::{data, finalize, games, platforms};
use crate::AppState;
use anyhow::Result;
use serenity::all::InputTextStyle;
use serenity::builder::{
    CreateActionRow, CreateInputText, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateModal,
};
use serenity::model::application::{
    ActionRowComponent, ComponentInteraction, ComponentInteractionDataKind, ModalInteraction,
};
use serenity::prelude::*;
use std::sync::Arc;

/// Traite la sélection des plateformes (menu envoyé par `platforms::send_platform_selection`).
pub async fn handle_platform_select(
    ctx: &Context,
    interaction: &ComponentInteraction,
    state: &Arc<AppState>,
) -> Result<()> {
    let ComponentInteractionDataKind::StringSelect { values } = &interaction.data.kind else {
        return Ok(());
    };

    let discord_id = interaction.user.id.get() as i64;

    for platform in values {
        sqlx::query(
            "INSERT INTO member_platforms (discord_id, platform) VALUES ($1, $2)
             ON CONFLICT DO NOTHING",
        )
        .bind(discord_id)
        .bind(platform)
        .execute(&state.db)
        .await?;
    }

    if values.is_empty() {
        // Aucune plateforme -> serveur purement communautaire (section 1.3).
        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new().content(
                        "Pas de souci, tu resteras sur la partie communautaire du serveur !",
                    ),
                ),
            )
            .await?;
    } else {
        let rows: Vec<CreateActionRow> = values
            .iter()
            .filter_map(|p| games::build_game_select_row(p).ok())
            .collect();

        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("Choisis maintenant les jeux qui t'intéressent pour chaque plateforme :")
                        .components(rows),
                ),
            )
            .await?;
    }

    // Le choix des plateformes valide l'accès au serveur (les jeux/pseudos
    // continuent d'être renseignés dans ce même salon en arrière-plan).
    if let Some(guild_id) = interaction.guild_id {
        finalize::finalize_onboarding(ctx, guild_id, interaction.user.id, interaction.channel_id)
            .await?;
    }

    Ok(())
}

/// Traite la sélection des jeux pour une plateforme donnée, puis ouvre un modal
/// pour récupérer le(s) pseudo(s) (section 1.5).
pub async fn handle_game_select(
    ctx: &Context,
    interaction: &ComponentInteraction,
    platform: &str,
    state: &Arc<AppState>,
) -> Result<()> {
    let ComponentInteractionDataKind::StringSelect { values } = &interaction.data.kind else {
        return Ok(());
    };

    let discord_id = interaction.user.id.get() as i64;

    for game in values {
        sqlx::query(
            "INSERT INTO member_games (discord_id, platform, game) VALUES ($1, $2, $3)
             ON CONFLICT (discord_id, platform, game) DO NOTHING",
        )
        .bind(discord_id)
        .bind(platform)
        .bind(game)
        .execute(&state.db)
        .await?;
    }

    if let Some(guild_id) = interaction.guild_id {
        for game in values {
            let label = if game == crate::games::config::GAKURAN_ONLY.0 {
                Some(crate::games::config::GAKURAN_ONLY.1)
            } else {
                crate::games::config::find(game).map(|g| g.label)
            };
            let Some(label) = label else { continue };

            if let Ok(role) = crate::setup::roles::ensure_role(
                ctx,
                guild_id,
                &crate::games::config::role_name(label),
                0x2ECC71,
            )
            .await
            {
                if let Ok(member) = guild_id.member(&ctx.http, interaction.user.id).await {
                    member.add_role(&ctx.http, role.id).await.ok();
                }
            }
        }
    }

    if values.is_empty() {
        interaction
            .create_response(&ctx.http, CreateInteractionResponse::Acknowledge)
            .await
            .ok();
        return Ok(());
    }

    // Roblox : un seul pseudo obligatoire pour toute la plateforme.
    // Autres plateformes : un champ de pseudo par jeu sélectionné (section 1.5).
    let mut inputs: Vec<CreateInputText> = Vec::new();
    if data::username_required(platform) {
        inputs.push(
            CreateInputText::new(InputTextStyle::Short, "Pseudo Roblox", "username_roblox")
                .required(true),
        );
    } else {
        for game in values.iter().take(5) {
            let label = data::game_label(platform, game);
            inputs.push(
                CreateInputText::new(
                    InputTextStyle::Short,
                    format!("Pseudo pour {label}"),
                    format!("username_{game}"),
                )
                .required(false),
            );
        }
    }

    let modal = CreateModal::new(
        format!("onboarding_username_modal_{platform}"),
        "Tes pseudos",
    )
    .components(inputs.into_iter().map(CreateActionRow::InputText).collect());

    interaction
        .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
        .await?;

    Ok(())
}

/// Traite la soumission du modal de pseudo(s) et les enregistre en base.
pub async fn handle_username_modal(
    ctx: &Context,
    interaction: &ModalInteraction,
    platform: &str,
    state: &Arc<AppState>,
) -> Result<()> {
    let discord_id = interaction.user.id.get() as i64;

    for row in &interaction.data.components {
        for component in &row.components {
            let ActionRowComponent::InputText(input) = component else {
                continue;
            };
            let Some(value) = &input.value else { continue };
            if value.trim().is_empty() {
                continue;
            }

            if data::username_required(platform) {
                // Un seul pseudo Roblox pour tous les jeux Roblox sélectionnés.
                sqlx::query(
                    "UPDATE member_games SET username = $1 WHERE discord_id = $2 AND platform = $3",
                )
                .bind(value)
                .bind(discord_id)
                .bind(platform)
                .execute(&state.db)
                .await?;
            } else if let Some(game) = input.custom_id.strip_prefix("username_") {
                sqlx::query(
                    "UPDATE member_games SET username = $1
                     WHERE discord_id = $2 AND platform = $3 AND game = $4",
                )
                .bind(value)
                .bind(discord_id)
                .bind(platform)
                .bind(game)
                .execute(&state.db)
                .await?;
            }
        }
    }

    interaction
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content("Pseudo(s) enregistré(s), merci !")
                    .ephemeral(true),
            ),
        )
        .await?;

    Ok(())
}

/// Route une interaction de composant (menu déroulant) vers le bon handler
/// selon son custom_id.
pub async fn route_component(
    ctx: &Context,
    interaction: &ComponentInteraction,
    state: &Arc<AppState>,
) -> Result<()> {
    if interaction.data.custom_id == platforms::SELECT_ID {
        handle_platform_select(ctx, interaction, state).await?;
    } else if let Some(platform) = interaction.data.custom_id.strip_prefix("onboarding_games_") {
        handle_game_select(ctx, interaction, platform, state).await?;
    }
    Ok(())
}

/// Route une soumission de modal vers le bon handler selon son custom_id.
pub async fn route_modal(
    ctx: &Context,
    interaction: &ModalInteraction,
    state: &Arc<AppState>,
) -> Result<()> {
    if let Some(platform) = interaction
        .data
        .custom_id
        .strip_prefix("onboarding_username_modal_")
    {
        handle_username_modal(ctx, interaction, platform, state).await?;
    }
    Ok(())
}

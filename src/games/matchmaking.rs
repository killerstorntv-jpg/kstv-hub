use super::config;
use crate::AppState;
use anyhow::Result;
use serenity::builder::{
    CreateActionRow, CreateButton, CreateChannel, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption,
};
use serenity::model::application::{
    ComponentInteraction, ComponentInteractionDataKind, Interaction,
};
use serenity::model::channel::ChannelType;
use serenity::model::id::{ChannelId, GuildId, UserId};
use serenity::prelude::*;
use std::sync::Arc;

pub async fn send_panel(ctx: &Context, channel_id: ChannelId, game_key: &str) -> Result<()> {
    let button = CreateButton::new(format!("mm_start_{game_key}")).label("Chercher une partie");
    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content("Trouve un coéquipier du même profil.")
                .components(vec![CreateActionRow::Buttons(vec![button])]),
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

pub async fn handle_interaction(ctx: &Context, interaction: &Interaction) -> Result<()> {
    let Interaction::Component(component) = interaction else {
        return Ok(());
    };
    let id = component.data.custom_id.as_str();

    if let Some(game_key) = id.strip_prefix("mm_start_") {
        show_mode_select(ctx, component, game_key).await?;
    } else if let Some(rest) = id.strip_prefix("mm_mode_") {
        handle_mode_selected(ctx, component, rest).await?;
    } else if let Some(rest) = id.strip_prefix("mm_tier_") {
        handle_tier_selected(ctx, component, rest).await?;
    }

    Ok(())
}

async fn show_mode_select(
    ctx: &Context,
    interaction: &ComponentInteraction,
    game_key: &str,
) -> Result<()> {
    let Some(game) = config::find(game_key) else {
        return Ok(());
    };

    let options: Vec<CreateSelectMenuOption> = game
        .modes
        .iter()
        .enumerate()
        .map(|(i, m)| CreateSelectMenuOption::new(*m, i.to_string()))
        .collect();

    let menu = CreateSelectMenu::new(
        format!("mm_mode_{game_key}"),
        CreateSelectMenuKind::String { options },
    )
    .placeholder("Choisis un mode");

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
    Ok(())
}

async fn handle_mode_selected(
    ctx: &Context,
    interaction: &ComponentInteraction,
    game_key: &str,
) -> Result<()> {
    let ComponentInteractionDataKind::StringSelect { values } = &interaction.data.kind else {
        return Ok(());
    };
    let Some(mode_index) = values.first().and_then(|v| v.parse::<usize>().ok()) else {
        return Ok(());
    };
    let Some(game) = config::find(game_key) else {
        return Ok(());
    };

    let needs_tier = match game.ranked_mode {
        Some(ranked) => game.modes.get(mode_index) == Some(&ranked),
        None => !game.tiers.is_empty(),
    };

    if needs_tier && !game.tiers.is_empty() {
        let options: Vec<CreateSelectMenuOption> = game
            .tiers
            .iter()
            .enumerate()
            .map(|(i, t)| CreateSelectMenuOption::new(*t, i.to_string()))
            .collect();
        let menu = CreateSelectMenu::new(
            format!("mm_tier_{game_key}_{mode_index}"),
            CreateSelectMenuKind::String { options },
        )
        .placeholder("Choisis ton niveau");

        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .components(vec![CreateActionRow::SelectMenu(menu)]),
                ),
            )
            .await?;
    } else {
        enqueue(ctx, interaction, game_key, mode_index, None).await?;
    }

    Ok(())
}

async fn handle_tier_selected(
    ctx: &Context,
    interaction: &ComponentInteraction,
    rest: &str,
) -> Result<()> {
    let ComponentInteractionDataKind::StringSelect { values } = &interaction.data.kind else {
        return Ok(());
    };
    let Some(tier_index) = values.first().and_then(|v| v.parse::<usize>().ok()) else {
        return Ok(());
    };
    let Some((game_key, mode_index_str)) = rest.rsplit_once('_') else {
        return Ok(());
    };
    let Ok(mode_index) = mode_index_str.parse::<usize>() else {
        return Ok(());
    };

    enqueue(ctx, interaction, game_key, mode_index, Some(tier_index)).await
}

async fn enqueue(
    ctx: &Context,
    interaction: &ComponentInteraction,
    game_key: &str,
    mode_index: usize,
    tier_index: Option<usize>,
) -> Result<()> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let state = get_state(ctx).await;
    let discord_id = interaction.user.id.get() as i64;

    let existing_match: Option<(uuid::Uuid, i64)> = if let Some(tier) = tier_index {
        sqlx::query_as(
            "SELECT id, discord_id FROM matchmaking_queue
             WHERE game = $1 AND mode_index = $2 AND tier_index = $3 AND discord_id != $4
             ORDER BY created_at LIMIT 1",
        )
        .bind(game_key)
        .bind(mode_index as i32)
        .bind(tier as i32)
        .bind(discord_id)
        .fetch_optional(&state.db)
        .await?
    } else {
        sqlx::query_as(
            "SELECT id, discord_id FROM matchmaking_queue
             WHERE game = $1 AND mode_index = $2 AND tier_index IS NULL AND discord_id != $3
             ORDER BY created_at LIMIT 1",
        )
        .bind(game_key)
        .bind(mode_index as i32)
        .bind(discord_id)
        .fetch_optional(&state.db)
        .await?
    };

    if let Some((queue_id, other_discord_id)) = existing_match {
        sqlx::query("DELETE FROM matchmaking_queue WHERE id = $1")
            .bind(queue_id)
            .execute(&state.db)
            .await
            .ok();
        create_match_channels(
            ctx,
            guild_id,
            UserId::new(other_discord_id as u64),
            interaction.user.id,
            game_key,
        )
        .await
        .ok();

        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .content("Coéquipier trouvé ! Un salon a été créé pour vous deux.")
                        .components(vec![]),
                ),
            )
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO matchmaking_queue (discord_id, guild_id, game, mode_index, tier_index) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(discord_id)
        .bind(guild_id.get() as i64)
        .bind(game_key)
        .bind(mode_index as i32)
        .bind(tier_index.map(|t| t as i32))
        .execute(&state.db)
        .await?;

        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .content("Tu es en attente d'un coéquipier du même profil. Le salon sera créé automatiquement dès qu'un match est trouvé.")
                        .components(vec![]),
                ),
            )
            .await?;
    }

    Ok(())
}

async fn create_match_channels(
    ctx: &Context,
    guild_id: GuildId,
    user_a: UserId,
    user_b: UserId,
    game_key: &str,
) -> Result<()> {
    let category = crate::setup::channels::ensure_category(ctx, guild_id, "Matchs").await?;
    let name = format!("match-{game_key}-{}", rand_suffix());

    let overwrites = vec![
        serenity::model::channel::PermissionOverwrite {
            allow: serenity::model::Permissions::empty(),
            deny: serenity::model::Permissions::VIEW_CHANNEL,
            kind: serenity::model::channel::PermissionOverwriteType::Role(
                serenity::model::id::RoleId::new(guild_id.get()),
            ),
        },
        serenity::model::channel::PermissionOverwrite {
            allow: serenity::model::Permissions::VIEW_CHANNEL
                | serenity::model::Permissions::SEND_MESSAGES,
            deny: serenity::model::Permissions::empty(),
            kind: serenity::model::channel::PermissionOverwriteType::Member(user_a),
        },
        serenity::model::channel::PermissionOverwrite {
            allow: serenity::model::Permissions::VIEW_CHANNEL
                | serenity::model::Permissions::SEND_MESSAGES,
            deny: serenity::model::Permissions::empty(),
            kind: serenity::model::channel::PermissionOverwriteType::Member(user_b),
        },
    ];

    let text_channel = guild_id
        .create_channel(
            &ctx.http,
            CreateChannel::new(&name)
                .kind(ChannelType::Text)
                .category(category.id)
                .permissions(overwrites.clone()),
        )
        .await?;
    guild_id
        .create_channel(
            &ctx.http,
            CreateChannel::new(format!("🔊 {name}"))
                .kind(ChannelType::Voice)
                .category(category.id)
                .permissions(overwrites),
        )
        .await?;

    text_channel
        .id
        .say(
            &ctx.http,
            format!("Match trouvé pour <@{user_a}> et <@{user_b}> ! Bon jeu."),
        )
        .await
        .ok();

    Ok(())
}

fn rand_suffix() -> String {
    use rand::Rng;
    let n: u32 = rand::thread_rng().gen_range(1000..9999);
    n.to_string()
}

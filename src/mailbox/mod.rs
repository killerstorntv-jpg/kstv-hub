pub mod events;
pub mod log;

use crate::AppState;
use anyhow::Result;
use serenity::builder::{
    CreateActionRow, CreateButton, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage,
};
use serenity::model::application::{ComponentInteraction, Interaction};
use serenity::model::id::ChannelId;
use serenity::prelude::*;
use std::sync::Arc;

const OPEN_ID: &str = "mailbox_open";
const HOME_ID: &str = "mailbox_home";
const STATS_ID: &str = "mailbox_stats";
const CLEAR_ID: &str = "mailbox_clear";

pub async fn send_panel(ctx: &Context, channel_id: ChannelId) -> Result<()> {
    let button = CreateButton::new(OPEN_ID).label("Mon Inbox");
    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content("Centre de notifications personnel : mentions, actions de modération, changements de rôle et de pseudo, activité sur le serveur.")
                .components(vec![CreateActionRow::Buttons(vec![button])]),
        )
        .await?;
    Ok(())
}

pub async fn handle_interaction(ctx: &Context, interaction: &Interaction) -> Result<()> {
    let Interaction::Component(component) = interaction else {
        return Ok(());
    };
    let id = component.data.custom_id.as_str();

    if id == OPEN_ID {
        show_home(ctx, component, true).await?;
    } else if id == HOME_ID {
        show_home(ctx, component, false).await?;
    } else if id == STATS_ID {
        show_stats(ctx, component).await?;
    } else if id == CLEAR_ID {
        clear(ctx, component).await?;
    } else if let Some(rest) = id.strip_prefix("mailbox_cat_") {
        let (category, period) = rest.rsplit_once('_').unwrap_or((rest, "all"));
        show_category(ctx, component, category, period).await?;
    }

    Ok(())
}

async fn get_state(ctx: &Context) -> Arc<AppState> {
    let data = ctx.data.read().await;
    data.get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone()
}

async fn show_home(
    ctx: &Context,
    interaction: &ComponentInteraction,
    first_open: bool,
) -> Result<()> {
    let state = get_state(ctx).await;
    let discord_id = interaction.user.id.get() as i64;

    let mut lines = Vec::new();
    let mut rows: Vec<CreateActionRow> = Vec::new();
    let mut buttons = Vec::new();

    for (key, label) in log::CATEGORIES {
        let n = log::count(&state.db, discord_id, key).await.unwrap_or(0);
        lines.push(format!("{label} · {n}"));
        buttons.push(CreateButton::new(format!("mailbox_cat_{key}_all")).label(*label));
    }

    for chunk in buttons.chunks(5) {
        rows.push(CreateActionRow::Buttons(chunk.to_vec()));
    }
    rows.push(CreateActionRow::Buttons(vec![
        CreateButton::new(STATS_ID).label("Statistiques"),
        CreateButton::new(CLEAR_ID)
            .label("Tout effacer")
            .style(serenity::all::ButtonStyle::Danger),
    ]));

    respond(ctx, interaction, &lines.join("\n"), rows, first_open).await
}

async fn show_category(
    ctx: &Context,
    interaction: &ComponentInteraction,
    category: &str,
    period: &str,
) -> Result<()> {
    let state = get_state(ctx).await;
    let discord_id = interaction.user.id.get() as i64;

    let events = log::list(&state.db, discord_id, category, period, 10)
        .await
        .unwrap_or_default();

    let content = if events.is_empty() {
        format!(
            "Aucun changement de {} récent.",
            log::category_label(category).to_lowercase()
        )
    } else {
        events
            .iter()
            .map(|(desc, at)| format!("**{}** · <t:{}:R>", desc, at.timestamp()))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let period_row = CreateActionRow::Buttons(vec![
        CreateButton::new(format!("mailbox_cat_{category}_all")).label("Tout"),
        CreateButton::new(format!("mailbox_cat_{category}_24h")).label("24h"),
        CreateButton::new(format!("mailbox_cat_{category}_7j")).label("7 jours"),
        CreateButton::new(format!("mailbox_cat_{category}_30j")).label("30 jours"),
        CreateButton::new(HOME_ID)
            .label("Retour")
            .style(serenity::all::ButtonStyle::Secondary),
    ]);

    respond(ctx, interaction, &content, vec![period_row], false).await
}

async fn show_stats(ctx: &Context, interaction: &ComponentInteraction) -> Result<()> {
    let state = get_state(ctx).await;
    let discord_id = interaction.user.id.get() as i64;

    let mut lines = Vec::new();
    for (key, label) in log::CATEGORIES {
        let n = log::count(&state.db, discord_id, key).await.unwrap_or(0);
        lines.push(format!("{label} · {n}"));
    }

    let back = CreateActionRow::Buttons(vec![CreateButton::new(HOME_ID).label("Retour")]);
    respond(ctx, interaction, &lines.join("\n"), vec![back], false).await
}

async fn clear(ctx: &Context, interaction: &ComponentInteraction) -> Result<()> {
    let state = get_state(ctx).await;
    log::clear_all(&state.db, interaction.user.id.get() as i64)
        .await
        .ok();
    respond(
        ctx,
        interaction,
        "Historique effacé.",
        vec![CreateActionRow::Buttons(vec![
            CreateButton::new(HOME_ID).label("Retour")
        ])],
        false,
    )
    .await
}

async fn respond(
    ctx: &Context,
    interaction: &ComponentInteraction,
    content: &str,
    rows: Vec<CreateActionRow>,
    first_open: bool,
) -> Result<()> {
    let message = CreateInteractionResponseMessage::new()
        .content(content)
        .components(rows)
        .ephemeral(true);

    if first_open {
        interaction
            .create_response(&ctx.http, CreateInteractionResponse::Message(message))
            .await?;
    } else {
        interaction
            .create_response(&ctx.http, CreateInteractionResponse::UpdateMessage(message))
            .await?;
    }
    Ok(())
}

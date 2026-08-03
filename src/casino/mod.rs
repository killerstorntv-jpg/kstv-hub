use crate::economy::{get_state, wallet};
use anyhow::Result;
use rand::Rng;
use serenity::all::InputTextStyle;
use serenity::builder::{
    CreateActionRow, CreateButton, CreateInputText, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateModal,
};
use serenity::model::application::{Interaction, ModalInteraction};
use serenity::model::id::ChannelId;
use serenity::prelude::*;

pub async fn send_panel(ctx: &Context, channel_id: ChannelId) -> Result<()> {
    let buttons = vec![
        CreateButton::new("casino_coinflip").label("Pile ou Face"),
        CreateButton::new("casino_roulette").label("Roulette simple"),
    ];
    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content("Casino virtuel (aucun argent réel). D'autres jeux arriveront ici progressivement.")
                .components(vec![CreateActionRow::Buttons(buttons)]),
        )
        .await?;
    Ok(())
}

pub async fn handle_interaction(ctx: &Context, interaction: &Interaction) -> Result<()> {
    match interaction {
        Interaction::Component(component) if component.data.custom_id == "casino_coinflip" => {
            open_bet_modal(
                ctx,
                component,
                "casino_coinflip_modal",
                "Pile ou Face",
                &["Mise"],
            )
            .await?;
        }
        Interaction::Component(component) if component.data.custom_id == "casino_roulette" => {
            open_bet_modal(
                ctx,
                component,
                "casino_roulette_modal",
                "Roulette simple",
                &["Mise", "Couleur (rouge/noir/vert)"],
            )
            .await?;
        }
        Interaction::Modal(modal) if modal.data.custom_id == "casino_coinflip_modal" => {
            resolve_coinflip(ctx, modal).await?;
        }
        Interaction::Modal(modal) if modal.data.custom_id == "casino_roulette_modal" => {
            resolve_roulette(ctx, modal).await?;
        }
        _ => {}
    }
    Ok(())
}

async fn open_bet_modal(
    ctx: &Context,
    component: &serenity::model::application::ComponentInteraction,
    modal_id: &str,
    title: &str,
    fields: &[&str],
) -> Result<()> {
    let inputs: Vec<CreateActionRow> = fields
        .iter()
        .enumerate()
        .map(|(i, label)| {
            CreateActionRow::InputText(
                CreateInputText::new(InputTextStyle::Short, *label, format!("field_{i}"))
                    .required(true),
            )
        })
        .collect();

    let modal = CreateModal::new(modal_id, title).components(inputs);
    component
        .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
        .await?;
    Ok(())
}

fn field_values(interaction: &ModalInteraction) -> Vec<String> {
    let mut values = Vec::new();
    for row in &interaction.data.components {
        for component in &row.components {
            if let serenity::model::application::ActionRowComponent::InputText(input) = component {
                values.push(input.value.clone().unwrap_or_default());
            }
        }
    }
    values
}

async fn resolve_coinflip(ctx: &Context, interaction: &ModalInteraction) -> Result<()> {
    let values = field_values(interaction);
    let Some(Ok(bet)) = values.first().map(|v| v.trim().parse::<i64>()) else {
        return reply(ctx, interaction, "Mise invalide.").await;
    };
    if bet <= 0 {
        return reply(ctx, interaction, "La mise doit être positive.").await;
    }

    let state = get_state(ctx).await;
    let discord_id = interaction.user.id.get() as i64;

    if !wallet::try_debit(&state.db, discord_id, bet).await? {
        return reply(ctx, interaction, "Solde insuffisant.").await;
    }

    let won = rand::thread_rng().gen_bool(0.5);
    let delta = if won { bet } else { -bet };
    if won {
        wallet::add_balance(&state.db, discord_id, bet * 2).await?;
    }

    log_result(&state, discord_id, "coinflip", bet, won, delta).await;

    let new_balance = wallet::get_balance(&state.db, discord_id)
        .await
        .unwrap_or(0);
    let msg = if won {
        format!("Face ! Tu gagnes **{bet} $**. Solde : {new_balance} $")
    } else {
        format!("Pile... tu perds **{bet} $**. Solde : {new_balance} $")
    };
    reply(ctx, interaction, &msg).await
}

async fn resolve_roulette(ctx: &Context, interaction: &ModalInteraction) -> Result<()> {
    let values = field_values(interaction);
    let Some(Ok(bet)) = values.first().map(|v| v.trim().parse::<i64>()) else {
        return reply(ctx, interaction, "Mise invalide.").await;
    };
    let Some(color) = values.get(1).map(|v| v.trim().to_lowercase()) else {
        return reply(ctx, interaction, "Couleur invalide.").await;
    };
    if bet <= 0 || !["rouge", "noir", "vert"].contains(&color.as_str()) {
        return reply(
            ctx,
            interaction,
            "Mise ou couleur invalide (rouge, noir, vert).",
        )
        .await;
    }

    let state = get_state(ctx).await;
    let discord_id = interaction.user.id.get() as i64;

    if !wallet::try_debit(&state.db, discord_id, bet).await? {
        return reply(ctx, interaction, "Solde insuffisant.").await;
    }

    // Approximation d'une roulette européenne : 18 rouge, 18 noir, 1 vert (sur 37 cases).
    let roll = rand::thread_rng().gen_range(0..37);
    let result_color = if roll == 0 {
        "vert"
    } else if roll % 2 == 0 {
        "noir"
    } else {
        "rouge"
    };

    let won = color == result_color;
    let payout_multiplier = if result_color == "vert" { 14 } else { 2 };
    let delta = if won {
        bet * (payout_multiplier - 1)
    } else {
        -bet
    };

    if won {
        wallet::add_balance(&state.db, discord_id, bet * payout_multiplier).await?;
    }

    log_result(&state, discord_id, "roulette", bet, won, delta).await;

    let new_balance = wallet::get_balance(&state.db, discord_id)
        .await
        .unwrap_or(0);
    let msg = format!(
        "La bille tombe sur **{result_color}** (case {roll}). {} Solde : {new_balance} $",
        if won {
            format!("Tu gagnes **{} $** !", delta)
        } else {
            format!("Tu perds **{bet} $**.")
        }
    );
    reply(ctx, interaction, &msg).await
}

async fn log_result(
    state: &std::sync::Arc<crate::AppState>,
    discord_id: i64,
    game: &str,
    bet: i64,
    won: bool,
    delta: i64,
) {
    sqlx::query("INSERT INTO casino_history (discord_id, game, bet, result, delta) VALUES ($1, $2, $3, $4, $5)")
        .bind(discord_id)
        .bind(game)
        .bind(bet)
        .bind(if won { "win" } else { "loss" })
        .bind(delta)
        .execute(&state.db)
        .await
        .ok();
}

async fn reply(ctx: &Context, interaction: &ModalInteraction, content: &str) -> Result<()> {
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

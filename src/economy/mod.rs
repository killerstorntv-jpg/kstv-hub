pub mod wallet;

use crate::AppState;
use anyhow::Result;
use serenity::builder::{
    CreateActionRow, CreateButton, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage,
};
use serenity::model::application::Interaction;
use serenity::model::id::ChannelId;
use serenity::prelude::*;
use std::sync::Arc;

const BALANCE_BUTTON: &str = "wallet_balance";

pub async fn send_panel(ctx: &Context, channel_id: ChannelId) -> Result<()> {
    let button = CreateButton::new(BALANCE_BUTTON).label("Voir mon solde");
    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content(
                    "Ton solde virtuel, utilisé au casino. Aucun argent réel n'est en jeu ici.",
                )
                .components(vec![CreateActionRow::Buttons(vec![button])]),
        )
        .await?;
    Ok(())
}

pub async fn handle_interaction(ctx: &Context, interaction: &Interaction) -> Result<()> {
    let Interaction::Component(component) = interaction else {
        return Ok(());
    };
    if component.data.custom_id != BALANCE_BUTTON {
        return Ok(());
    }

    let data = ctx.data.read().await;
    let state = data
        .get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone();
    drop(data);

    let balance = wallet::get_balance(&state.db, component.user.id.get() as i64)
        .await
        .unwrap_or(0);

    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!("Ton solde : **{balance} $**"))
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

pub async fn get_state(ctx: &Context) -> Arc<AppState> {
    let data = ctx.data.read().await;
    data.get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone()
}

use super::data::PLATFORMS;
use anyhow::Result;
use serenity::builder::{
    CreateActionRow, CreateMessage, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
};
use serenity::model::id::ChannelId;
use serenity::prelude::*;

pub const SELECT_ID: &str = "onboarding_platform_select";

/// Envoie le menu de sélection des plateformes (Steam, Epic Games, Roblox, Riot Games).
/// Le membre peut ne rien sélectionner -> serveur purement communautaire (section 1.3).
pub async fn send_platform_selection(ctx: &Context, channel_id: ChannelId) -> Result<()> {
    let options: Vec<CreateSelectMenuOption> = PLATFORMS
        .iter()
        .map(|(key, label)| CreateSelectMenuOption::new(*label, *key))
        .collect();

    let menu = CreateSelectMenu::new(SELECT_ID, CreateSelectMenuKind::String { options })
        .placeholder("Choisis tes plateformes (ou ignore si tu veux rester communautaire)")
        .min_values(0)
        .max_values(PLATFORMS.len() as u8);

    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content(
                    "Sur quelles plateformes joues-tu ? Tu peux en choisir plusieurs, \
                     ou aucune si tu veux juste accéder à la partie communautaire du serveur.",
                )
                .components(vec![CreateActionRow::SelectMenu(menu)]),
        )
        .await?;

    Ok(())
}

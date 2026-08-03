use crate::games::config;
use anyhow::Result;
use serenity::builder::{
    CreateCommand, CreateCommandOption, CreateInteractionResponse, CreateInteractionResponseMessage,
};
use serenity::model::application::{CommandInteraction, CommandOptionType};
use serenity::model::channel::ChannelType;
use serenity::model::Permissions;
use serenity::prelude::*;

pub async fn register_command(ctx: &Context, guild_id: serenity::model::id::GuildId) -> Result<()> {
    let mut game = CreateCommandOption::new(
        CommandOptionType::String,
        "jeu",
        "Salon de jeu destinataire",
    )
    .required(true);
    for item in config::GAMES {
        game = game.add_string_choice(item.label, item.key);
    }
    game = game.add_string_choice(config::GAKURAN_ONLY.1, config::GAKURAN_ONLY.0);
    guild_id
        .create_command(
            &ctx.http,
            CreateCommand::new("annonce")
                .description("Publie une annonce via le bot dans le salon général d'un jeu")
                .default_member_permissions(Permissions::MANAGE_MESSAGES)
                .add_option(game)
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "message",
                        "Texte de l'annonce",
                    )
                    .required(true),
                ),
        )
        .await?;
    Ok(())
}

pub async fn handle_command(ctx: &Context, command: &CommandInteraction) -> Result<bool> {
    if command.data.name != "annonce" {
        return Ok(false);
    }
    let Some(guild_id) = command.guild_id else {
        return Ok(true);
    };
    let game_key = command
        .data
        .options
        .iter()
        .find(|o| o.name == "jeu")
        .and_then(|o| o.value.as_str())
        .unwrap_or("");
    let text = command
        .data
        .options
        .iter()
        .find(|o| o.name == "message")
        .and_then(|o| o.value.as_str())
        .unwrap_or("")
        .trim();
    let label = if game_key == config::GAKURAN_ONLY.0 {
        Some(config::GAKURAN_ONLY.1)
    } else {
        config::find(game_key).map(|g| g.label)
    };
    let result = if let Some(label) = label {
        let channels = guild_id.channels(&ctx.http).await?;
        if let Some(category) = channels
            .values()
            .find(|c| c.kind == ChannelType::Category && c.name == label)
        {
            if let Some(target) = channels.values().find(|c| {
                c.kind == ChannelType::Text
                    && c.name == "général-textuel"
                    && c.parent_id == Some(category.id)
            }) {
                target
                    .id
                    .say(&ctx.http, format!("📣 **Annonce · {label}**\n\n{text}"))
                    .await?;
                "Annonce publiée.".to_string()
            } else {
                "Salon destinataire introuvable.".to_string()
            }
        } else {
            "Catégorie de jeu introuvable.".to_string()
        }
    } else {
        "Jeu invalide.".to_string()
    };
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(result)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(true)
}

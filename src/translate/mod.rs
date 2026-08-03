mod gtranslate;

use anyhow::Result;
use serenity::builder::{CreateEmbed, CreateMessage};
use serenity::model::channel::Reaction;
use serenity::model::channel::{Channel, ReactionType};
use serenity::prelude::*;

const CHANNEL_NAME: &str = "chat-intercontinental";

pub async fn handle_reaction(ctx: &Context, reaction: &Reaction) -> Result<()> {
    let ReactionType::Unicode(emoji) = &reaction.emoji else {
        return Ok(());
    };

    let Some((target_code, target_label)) = gtranslate::language_for_flag(emoji) else {
        return Ok(());
    };

    let channel = ctx.http.get_channel(reaction.channel_id).await?;
    let Channel::Guild(guild_channel) = channel else {
        return Ok(());
    };
    if guild_channel.name != CHANNEL_NAME {
        return Ok(());
    }

    let message = ctx
        .http
        .get_message(reaction.channel_id, reaction.message_id)
        .await?;
    if message.author.bot || message.content.trim().is_empty() {
        return Ok(());
    }

    let translated = gtranslate::translate(&message.content, target_code).await?;

    let requester_name = match reaction.user_id {
        Some(user_id) => ctx
            .http
            .get_user(user_id)
            .await
            .map(|u| u.name)
            .unwrap_or_else(|_| "quelqu'un".to_string()),
        None => "quelqu'un".to_string(),
    };

    let embed = CreateEmbed::new()
        .author(serenity::builder::CreateEmbedAuthor::new(
            &message.author.name,
        ))
        .description(translated)
        .field("De", "Auto-détecté", true)
        .field("Vers", target_label, true)
        .footer(serenity::builder::CreateEmbedFooter::new(format!(
            "Traduction demandée par {requester_name} via la fonctionnalité Réaction-Drapeau."
        )));

    reaction
        .channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .embed(embed)
                .reference_message(&message),
        )
        .await?;

    Ok(())
}

pub mod activite;
pub mod annonces;
pub mod attente_abus;
pub mod commandes_cleanup;
pub mod fils;

use anyhow::Result;
use serenity::builder::CreateMessage;
use serenity::model::id::ChannelId;
use serenity::model::id::GuildId;
use serenity::prelude::*;

pub async fn register_commands(ctx: &Context, guild_id: GuildId) -> Result<()> {
    activite::register_command(ctx, guild_id).await?;
    annonces::register_command(ctx, guild_id).await
}

pub async fn handle_command(
    ctx: &Context,
    command: &serenity::model::application::CommandInteraction,
) -> Result<bool> {
    if activite::handle_command(ctx, command).await? {
        return Ok(true);
    }
    annonces::handle_command(ctx, command).await
}

pub async fn send_help(ctx: &Context, channel_id: ChannelId) -> Result<()> {
    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new().content(
                "## Centre de commande — propriétaire\n\n\
                **Modération**\n\
                `/annonce jeu:<jeu> message:<texte>` — publie dans le salon du jeu.\n\
                `/blr membre:<membre>` — sanctionne et retire les rôles contributeur.\n\n\
                **Gestion**\n\
                `/activater membre:<membre>` — ouvre l'activité privée du membre.\n\n\
                **Systèmes**\n\
                `#fils` — crée un fil, choisis le jeu, puis le bot relaie ton message.\n\
                `#mail-box` — chaque membre consulte ses notifications privées.\n\
                `#contribuable` — demande et validation des rangs contributeur.\n\n\
                Seul le propriétaire du serveur peut voir ce salon.",
            ),
        )
        .await?;
    Ok(())
}

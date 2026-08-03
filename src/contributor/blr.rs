use super::data;
use crate::setup::roles;
use crate::AppState;
use anyhow::Result;
use serenity::builder::{
    CreateCommand, CreateCommandOption, CreateInteractionResponse, CreateInteractionResponseMessage,
};
use serenity::model::application::{CommandInteraction, CommandOptionType};
use serenity::model::id::{GuildId, UserId};
use serenity::model::Permissions;
use serenity::prelude::*;
use std::sync::Arc;

pub async fn register_commands(ctx: &Context, guild_id: GuildId) -> Result<()> {
    let command = CreateCommand::new("blr")
        .description(
            "Sanctionne un membre : retire tous ses rôles contributeur et lui donne le rôle 💩blr",
        )
        .default_member_permissions(Permissions::ADMINISTRATOR)
        .add_option(
            CreateCommandOption::new(CommandOptionType::User, "membre", "Le membre à sanctionner")
                .required(true),
        );

    guild_id.create_command(&ctx.http, command).await?;
    Ok(())
}

pub async fn handle_command(ctx: &Context, command: &CommandInteraction) -> Result<bool> {
    if command.data.name != "blr" {
        return Ok(false);
    }
    let Some(guild_id) = command.guild_id else {
        return Ok(true);
    };

    let Some(target) = command
        .data
        .options
        .iter()
        .find(|o| o.name == "membre")
        .and_then(|o| o.value.as_user_id())
    else {
        return Ok(true);
    };

    let data = ctx.data.read().await;
    let state = data
        .get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone();
    drop(data);

    sanction(ctx, guild_id, target, &state).await.ok();

    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!("<@{target}> a été sanctionné, rôles contributeur retirés, rôle 💩blr attribué."))
                    .ephemeral(true),
            ),
        )
        .await?;

    Ok(true)
}

async fn sanction(
    ctx: &Context,
    guild_id: GuildId,
    target: UserId,
    state: &Arc<AppState>,
) -> Result<()> {
    let labels = data::all_rank_labels(&state.db).await.unwrap_or_default();
    let guild_roles = guild_id.roles(&ctx.http).await?;
    let member = guild_id.member(&ctx.http, target).await?;

    for (role_id, role) in guild_roles.iter() {
        if labels.contains(&role.name) && member.roles.contains(role_id) {
            member.remove_role(&ctx.http, *role_id).await.ok();
        }
    }

    let blr_role = roles::ensure_role(ctx, guild_id, "💩blr", 0x5C4033).await?;
    member.add_role(&ctx.http, blr_role.id).await.ok();

    data::set_current_rank(&state.db, target.get() as i64, None)
        .await
        .ok();

    Ok(())
}

pub(crate) mod channels;
pub(crate) mod roles;

use crate::avatar;
use crate::casino;
use crate::chat_ia;
use crate::contributor;
use crate::economy;
use crate::games;
use crate::mailbox;
use crate::moderation;
use crate::onboarding;
use crate::tickets;
use crate::utilities;
use anyhow::Result;
use serenity::model::id::{GuildId, RoleId};
use serenity::prelude::*;
use std::sync::Arc;
use tracing::info;
use crate::AppState;

pub async fn run_guild_setup(ctx: &Context, guild_id: GuildId) -> Result<()> {
    onboarding::cleanup_orphan_verification_channels(ctx, guild_id).await?;
    let verified_role = roles::ensure_verified_role(ctx, guild_id).await?;
    roles::ensure_moderation_roles(ctx, guild_id).await?;
    ensure_moderation_structure(ctx, guild_id).await?;
    ensure_royal_structure(ctx, guild_id).await?;

    let everyone_role = RoleId::new(guild_id.get());
    let state = get_state(ctx).await;
    let comm = channels::ensure_communautaire_structure(ctx, guild_id, everyone_role).await?;

    if !channels::has_panel(ctx, comm.help_channel, "## Centre de commande").await? {
        utilities::send_help(ctx, comm.help_channel).await?;
    }

    if !channels::has_panel(ctx, comm.chat_ia_channel, "Fournis ta propre cl").await? {
        chat_ia::send_panel(ctx, comm.chat_ia_channel).await.ok();
    }
    if !channels::has_panel(ctx, comm.avatar_channel, "Clique pour cr").await? {
        avatar::send_panel(ctx, comm.avatar_channel).await.ok();
    }
    if !channels::has_panel(ctx, comm.mail_box_channel, "Centre de notifications").await? {
        mailbox::send_panel(ctx, comm.mail_box_channel).await.ok();
    }
    if !channels::has_panel(ctx, comm.porte_monnaie_channel, "Ton solde virtuel").await? {
        economy::send_panel(ctx, comm.porte_monnaie_channel)
            .await
            .ok();
    }
    if !channels::has_panel(ctx, comm.casino_channel, "Casino virtuel").await? {
        casino::send_panel(ctx, comm.casino_channel).await.ok();
    }
    if !channels::has_panel(ctx, comm.commandes_channel, "Besoin d'aide").await? {
        tickets::send_support_panel(ctx, comm.commandes_channel)
            .await
            .ok();
    }
    if !channels::has_panel(ctx, comm.contribuable_channel, "Postule ").await? {
        contributor::send_panel(ctx, comm.contribuable_channel)
            .await
            .ok();
    }

    contributor::register_commands(ctx, guild_id).await.ok();
    moderation::register_commands(ctx, guild_id).await.ok();
    crate::royal::register_commands(ctx, guild_id).await.ok();
    crate::hierarchy::update_hierarchy(ctx, guild_id, &state).await;

    games::setup_all_games(ctx, guild_id, everyone_role)
        .await
        .ok();

    utilities::register_commands(ctx, guild_id).await.ok();
    utilities::attente_abus::apply_hub_limit(ctx, comm.attente_abus_channel).await;

    info!("Structure du serveur vérifiée/créée pour la guilde {guild_id}");

    verify_existing_members(ctx, guild_id, verified_role.id).await?;

    Ok(())
}

async fn get_state(ctx: &Context) -> Arc<AppState> {
    let data = ctx.data.read().await;
    data.get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone()
}

async fn ensure_moderation_structure(ctx: &Context, guild_id: GuildId) -> Result<()> {
    let roles_map = guild_id.roles(&ctx.http).await?;
    let everyone = RoleId::new(guild_id.get());
    let category = channels::ensure_category(ctx, guild_id, "🛡️ Modération").await?;
    let mut staff = vec![serenity::model::channel::PermissionOverwrite {
        allow: serenity::model::Permissions::empty(),
        deny: serenity::model::Permissions::VIEW_CHANNEL,
        kind: serenity::model::channel::PermissionOverwriteType::Role(everyone),
    }];
    for name in ["Modérateur test", "Modérateur", "Modérateur chef"] {
        if let Some((id, _)) = roles_map.iter().find(|(_, role)| role.name == name) {
            staff.push(serenity::model::channel::PermissionOverwrite {
                allow: serenity::model::Permissions::VIEW_CHANNEL
                    | serenity::model::Permissions::SEND_MESSAGES
                    | serenity::model::Permissions::READ_MESSAGE_HISTORY,
                deny: serenity::model::Permissions::empty(),
                kind: serenity::model::channel::PermissionOverwriteType::Role(*id),
            });
        }
    }
    channels::ensure_text_channel(ctx, guild_id, "commandes-modo", category.id, staff.clone())
        .await?;
    let (hierarchy, _) =
        channels::ensure_text_channel(ctx, guild_id, "hiérarchie", category.id, staff).await?;
    if !channels::has_panel(ctx, hierarchy.id, "## Hiérarchie").await? {
        hierarchy.id.say(&ctx.http, "## Hiérarchie\n\nModérateur test — mute jusqu'à 10 min\nModérateur — mute jusqu'à 30 min\nModérateur chef — mute jusqu'à 5 h, warn et derank").await?;
    }
    Ok(())
}

async fn ensure_royal_structure(ctx: &Context, guild_id: GuildId) -> Result<()> {
    let roles_map = guild_id.roles(&ctx.http).await?;
    let everyone = RoleId::new(guild_id.get());
    let royal_ids: Vec<RoleId> = ["Roi", "Reine"]
        .iter()
        .filter_map(|name| {
            roles_map
                .iter()
                .find(|(_, role)| role.name == *name)
                .map(|(id, _)| *id)
        })
        .collect();
    let category = channels::ensure_category(ctx, guild_id, "👑 Royal").await?;
    let mut private = vec![serenity::model::channel::PermissionOverwrite {
        allow: serenity::model::Permissions::empty(),
        deny: serenity::model::Permissions::VIEW_CHANNEL | serenity::model::Permissions::CONNECT,
        kind: serenity::model::channel::PermissionOverwriteType::Role(everyone),
    }];
    for role_id in royal_ids {
        private.push(serenity::model::channel::PermissionOverwrite {
            allow: serenity::model::Permissions::VIEW_CHANNEL
                | serenity::model::Permissions::CONNECT
                | serenity::model::Permissions::SPEAK,
            deny: serenity::model::Permissions::empty(),
            kind: serenity::model::channel::PermissionOverwriteType::Role(role_id),
        });
    }
    let (room, _) = channels::ensure_text_channel(
        ctx,
        guild_id,
        "royal-commands",
        category.id,
        private.clone(),
    )
    .await?;
    room.id
        .say(
            &ctx.http,
            "Utilise `/accepte` ou `/deny` depuis ce salon pour gérer les demandes royales.",
        )
        .await
        .ok();
    // Le vocal d'attente reste visible afin que les membres puissent demander l'accès.
    channels::ensure_voice_channel(ctx, guild_id, "attente-du-roi", category.id).await?;
    let existing = guild_id.channels(&ctx.http).await?;
    if let Some(channel) = existing
        .values()
        .find(|channel| channel.name == "vocal-royal" && channel.parent_id == Some(category.id))
    {
        channel
            .id
            .edit(
                &ctx.http,
                serenity::builder::EditChannel::new().permissions(private),
            )
            .await?;
    } else {
        guild_id
            .create_channel(
                &ctx.http,
                serenity::builder::CreateChannel::new("vocal-royal")
                    .kind(serenity::model::channel::ChannelType::Voice)
                    .category(category.id)
                    .permissions(private),
            )
            .await?;
    }
    Ok(())
}

async fn verify_existing_members(
    ctx: &Context,
    guild_id: GuildId,
    verified_role: RoleId,
) -> Result<()> {
    let mut after = None;
    let mut to_verify = Vec::new();

    loop {
        let batch = guild_id.members(&ctx.http, Some(1000), after).await?;
        if batch.is_empty() {
            break;
        }
        after = batch.last().map(|m| m.user.id);

        for member in &batch {
            if !member.user.bot && !member.roles.contains(&verified_role) {
                to_verify.push(member.clone());
            }
        }

        if batch.len() < 1000 {
            break;
        }
    }

    info!(
        "{} ancien(s) membre(s) non-vérifié(s) détecté(s)",
        to_verify.len()
    );

    for member in to_verify {
        onboarding::start_onboarding(ctx, &member).await.ok();
    }

    Ok(())
}

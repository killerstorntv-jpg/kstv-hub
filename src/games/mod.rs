pub mod config;
pub mod matchmaking;

use crate::setup::channels::{ensure_category, ensure_text_channel, ensure_voice_channel};
use crate::setup::roles;
use anyhow::Result;
use serenity::model::channel::{PermissionOverwrite, PermissionOverwriteType};
use serenity::model::id::{GuildId, RoleId};
use serenity::model::Permissions;
use serenity::prelude::*;

/// Crée (si besoin) la catégorie, le rôle d'accès et les salons de base pour
/// chaque jeu. La catégorie est restreinte au rôle du jeu ; ce rôle est
/// attribué au membre au moment où il choisit ce jeu à l'onboarding (section 1.4).
pub async fn setup_all_games(
    ctx: &Context,
    guild_id: GuildId,
    everyone_role: RoleId,
) -> Result<()> {
    for game in config::GAMES {
        setup_one_game(ctx, guild_id, everyone_role, game.key, game.label, true).await?;
    }
    setup_one_game(
        ctx,
        guild_id,
        everyone_role,
        config::GAKURAN_ONLY.0,
        config::GAKURAN_ONLY.1,
        false,
    )
    .await?;
    Ok(())
}

async fn setup_one_game(
    ctx: &Context,
    guild_id: GuildId,
    everyone_role: RoleId,
    key: &str,
    label: &str,
    with_matchmaking: bool,
) -> Result<()> {
    let role = roles::ensure_role(ctx, guild_id, &config::role_name(label), 0x2ECC71).await?;

    let category = ensure_category(ctx, guild_id, label).await?;
    let category_overwrites = vec![
        PermissionOverwrite {
            allow: Permissions::empty(),
            deny: Permissions::VIEW_CHANNEL,
            kind: PermissionOverwriteType::Role(everyone_role),
        },
        PermissionOverwrite {
            allow: Permissions::VIEW_CHANNEL,
            deny: Permissions::empty(),
            kind: PermissionOverwriteType::Role(role.id),
        },
    ];
    category
        .id
        .edit(
            &ctx.http,
            serenity::builder::EditChannel::new().permissions(category_overwrites),
        )
        .await
        .ok();

    ensure_text_channel(ctx, guild_id, "général-textuel", category.id, vec![]).await?;
    ensure_text_channel(ctx, guild_id, "clip", category.id, vec![]).await?;
    ensure_voice_channel(ctx, guild_id, "Vocal 1", category.id).await?;

    if with_matchmaking {
        let (channel, created) =
            ensure_text_channel(ctx, guild_id, "trouver-un-match", category.id, vec![]).await?;
        if created || !crate::setup::channels::has_panel(ctx, channel.id, "Trouve un match").await?
        {
            matchmaking::send_panel(ctx, channel.id, key).await.ok();
        }
    }

    Ok(())
}

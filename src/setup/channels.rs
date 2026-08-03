use anyhow::Result;
use serenity::builder::{CreateChannel, EditChannel, GetMessages};
use serenity::model::channel::{
    ChannelType, GuildChannel, PermissionOverwrite, PermissionOverwriteType,
};
use serenity::model::id::{ChannelId, GuildId, RoleId};
use serenity::model::Permissions;
use serenity::prelude::*;

pub async fn ensure_category(ctx: &Context, guild_id: GuildId, name: &str) -> Result<GuildChannel> {
    let channels = guild_id.channels(&ctx.http).await?;
    if let Some(existing) = channels
        .values()
        .find(|c| c.kind == ChannelType::Category && c.name == name)
    {
        return Ok(existing.clone());
    }
    let created = guild_id
        .create_channel(
            &ctx.http,
            CreateChannel::new(name).kind(ChannelType::Category),
        )
        .await?;
    Ok(created)
}

pub async fn ensure_text_channel(
    ctx: &Context,
    guild_id: GuildId,
    name: &str,
    category_id: ChannelId,
    overwrites: Vec<PermissionOverwrite>,
) -> Result<(GuildChannel, bool)> {
    let channels = guild_id.channels(&ctx.http).await?;
    if let Some(existing) = channels
        .values()
        .find(|c| c.kind == ChannelType::Text && c.name == name && c.parent_id == Some(category_id))
    {
        existing
            .id
            .edit(&ctx.http, EditChannel::new().permissions(overwrites))
            .await?;
        return Ok((existing.clone(), false));
    }
    let created = guild_id
        .create_channel(
            &ctx.http,
            CreateChannel::new(name)
                .kind(ChannelType::Text)
                .category(category_id)
                .permissions(overwrites),
        )
        .await?;
    Ok((created, true))
}

pub async fn ensure_voice_channel(
    ctx: &Context,
    guild_id: GuildId,
    name: &str,
    category_id: ChannelId,
) -> Result<GuildChannel> {
    let channels = guild_id.channels(&ctx.http).await?;
    if let Some(existing) = channels.values().find(|c| {
        c.kind == ChannelType::Voice && c.name == name && c.parent_id == Some(category_id)
    }) {
        return Ok(existing.clone());
    }
    let created = guild_id
        .create_channel(
            &ctx.http,
            CreateChannel::new(name)
                .kind(ChannelType::Voice)
                .category(category_id),
        )
        .await?;
    Ok(created)
}

/// Returns whether a previously published control panel is already present.
///
/// Server setup runs at every reconnect.  Looking for the panel before sending
/// it makes setup repairable for existing servers without flooding a channel
/// with a new panel on each restart.
pub async fn has_panel(ctx: &Context, channel_id: ChannelId, prefix: &str) -> Result<bool> {
    let messages = channel_id
        .messages(&ctx.http, GetMessages::new().limit(100))
        .await?;
    Ok(messages
        .iter()
        .any(|message| message.content.starts_with(prefix)))
}

pub struct CommunautaireSetup {
    pub help_channel: ChannelId,
    pub chat_ia_channel: ChannelId,
    pub avatar_channel: ChannelId,
    pub mail_box_channel: ChannelId,
    pub porte_monnaie_channel: ChannelId,
    pub casino_channel: ChannelId,
    pub commandes_channel: ChannelId,
    pub contribuable_channel: ChannelId,
    pub attente_abus_channel: ChannelId,
}

/// Section 2.1 : salons communautaires. Idempotent, ne recrée rien qui existe déjà.
pub async fn ensure_communautaire_structure(
    ctx: &Context,
    guild_id: GuildId,
    everyone_role: RoleId,
) -> Result<CommunautaireSetup> {
    let category = ensure_category(ctx, guild_id, "Communautaire").await?;
    let default_overwrites = vec![];

    let public_channels = [
        "annonce-serveur",
        "clown",
        "smash-or-pass",
        "général",
        "chat-intercontinental",
        "règles-casino",
    ];
    for name in public_channels {
        ensure_text_channel(ctx, guild_id, name, category.id, default_overwrites.clone()).await?;
    }

    let (chat_ia_channel, _) = ensure_text_channel(
        ctx,
        guild_id,
        "chat-ia",
        category.id,
        default_overwrites.clone(),
    )
    .await?;
    let (avatar_channel, _) = ensure_text_channel(
        ctx,
        guild_id,
        "avatar",
        category.id,
        default_overwrites.clone(),
    )
    .await?;
    let (mail_box_channel, _) = ensure_text_channel(
        ctx,
        guild_id,
        "mail-box",
        category.id,
        default_overwrites.clone(),
    )
    .await?;
    let (porte_monnaie_channel, _) = ensure_text_channel(
        ctx,
        guild_id,
        "porte-monnaie",
        category.id,
        default_overwrites.clone(),
    )
    .await?;
    let (casino_channel, _) = ensure_text_channel(
        ctx,
        guild_id,
        "casino",
        category.id,
        default_overwrites.clone(),
    )
    .await?;
    let (commandes_channel, _) = ensure_text_channel(
        ctx,
        guild_id,
        "commandes",
        category.id,
        default_overwrites.clone(),
    )
    .await?;
    let (contribuable_channel, _) = ensure_text_channel(
        ctx,
        guild_id,
        "contribuable",
        category.id,
        default_overwrites.clone(),
    )
    .await?;

    let owner_id = guild_id.to_partial_guild(&ctx.http).await?.owner_id;
    let owner_only = vec![
        PermissionOverwrite {
            allow: Permissions::empty(),
            deny: Permissions::VIEW_CHANNEL,
            kind: PermissionOverwriteType::Role(everyone_role),
        },
        PermissionOverwrite {
            allow: Permissions::VIEW_CHANNEL
                | Permissions::SEND_MESSAGES
                | Permissions::READ_MESSAGE_HISTORY,
            deny: Permissions::empty(),
            kind: PermissionOverwriteType::Member(owner_id),
        },
    ];
    let (help_channel, _) =
        ensure_text_channel(ctx, guild_id, "help", category.id, owner_only).await?;
    ensure_text_channel(ctx, guild_id, "fils", category.id, vec![]).await?;
    ensure_voice_channel(ctx, guild_id, "Vocal 1", category.id).await?;
    let attente_abus_channel =
        ensure_voice_channel(ctx, guild_id, "attente-abus", category.id).await?;

    Ok(CommunautaireSetup {
        help_channel: help_channel.id,
        chat_ia_channel: chat_ia_channel.id,
        avatar_channel: avatar_channel.id,
        mail_box_channel: mail_box_channel.id,
        porte_monnaie_channel: porte_monnaie_channel.id,
        casino_channel: casino_channel.id,
        commandes_channel: commandes_channel.id,
        contribuable_channel: contribuable_channel.id,
        attente_abus_channel: attente_abus_channel.id,
    })
}

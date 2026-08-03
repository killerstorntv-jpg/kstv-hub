use serenity::builder::{CreateChannel, EditChannel};
use serenity::model::channel::ChannelType;
use serenity::model::id::{ChannelId, GuildId};
use serenity::model::voice::VoiceState;
use serenity::prelude::*;

const HUB_NAME: &str = "attente-abus";
const SUPPORT_NAME: &str = "Support";

pub async fn handle_voice_state_update(ctx: &Context, old: Option<&VoiceState>, new: &VoiceState) {
    let Some(guild_id) = new.guild_id else { return };

    if let Some(channel_id) = new.channel_id {
        if is_hub(ctx, channel_id).await {
            spawn_or_join_support(ctx, guild_id, channel_id, new.user_id).await;
        }
    }

    if let Some(old_channel) = old.and_then(|s| s.channel_id) {
        if Some(old_channel) != new.channel_id {
            cleanup_if_empty(ctx, guild_id, old_channel).await;
        }
    }
}

async fn is_hub(ctx: &Context, channel_id: ChannelId) -> bool {
    ctx.http
        .get_channel(channel_id)
        .await
        .ok()
        .and_then(|c| c.guild())
        .map(|c| c.name == HUB_NAME)
        .unwrap_or(false)
}

async fn spawn_or_join_support(
    ctx: &Context,
    guild_id: GuildId,
    hub_id: ChannelId,
    user_id: serenity::model::id::UserId,
) {
    let Ok(hub) = ctx.http.get_channel(hub_id).await else {
        return;
    };
    let Some(hub) = hub.guild() else { return };

    let channels = guild_id.channels(&ctx.http).await.unwrap_or_default();
    let existing = channels.values().find(|c| {
        c.kind == ChannelType::Voice && c.name == SUPPORT_NAME && c.parent_id == hub.parent_id
    });

    let support_id = if let Some(existing) = existing {
        existing.id
    } else {
        let Ok(created) = guild_id
            .create_channel(
                &ctx.http,
                CreateChannel::new(SUPPORT_NAME)
                    .kind(ChannelType::Voice)
                    .category(hub.parent_id.unwrap_or(hub_id))
                    .user_limit(10),
            )
            .await
        else {
            return;
        };
        created.id
    };

    guild_id
        .move_member(&ctx.http, user_id, support_id)
        .await
        .ok();
}

async fn cleanup_if_empty(ctx: &Context, guild_id: GuildId, channel_id: ChannelId) {
    let Ok(channel) = ctx.http.get_channel(channel_id).await else {
        return;
    };
    let Some(channel) = channel.guild() else {
        return;
    };
    if channel.name != SUPPORT_NAME {
        return;
    }

    let count = ctx
        .cache
        .guild(guild_id)
        .map(|g| {
            g.voice_states
                .values()
                .filter(|vs| vs.channel_id == Some(channel_id))
                .count()
        })
        .unwrap_or(0);

    if count == 0 {
        channel_id.delete(&ctx.http).await.ok();
    }
}

/// Le hub attente-abus doit avoir une limite de 1 (affichage "0/1" du cahier des charges).
pub async fn apply_hub_limit(ctx: &Context, channel_id: ChannelId) {
    channel_id
        .edit(&ctx.http, EditChannel::new().user_limit(1))
        .await
        .ok();
}

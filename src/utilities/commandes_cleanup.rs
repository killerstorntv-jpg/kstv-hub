use serenity::model::channel::Message;
use serenity::prelude::*;
use std::time::Duration;

const PREFIXES: &[char] = &['!', '+', '-', '='];

pub async fn on_message(ctx: &Context, msg: &Message) {
    if msg.author.bot {
        return;
    }

    let Ok(channel) = ctx.http.get_channel(msg.channel_id).await else {
        return;
    };
    let Some(channel) = channel.guild() else {
        return;
    };
    if channel.name != "général" {
        return;
    }

    let looks_like_command = msg.content.starts_with('/')
        || msg
            .content
            .chars()
            .next()
            .map(|c| PREFIXES.contains(&c))
            .unwrap_or(false);
    if !looks_like_command {
        return;
    }

    msg.delete(&ctx.http).await.ok();

    if let Ok(notice) = msg
        .channel_id
        .say(
            &ctx.http,
            format!(
                "{} les commandes se tapent dans #commandes, pas ici.",
                msg.author.mention()
            ),
        )
        .await
    {
        let ctx_clone = ctx.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(6)).await;
            notice.delete(&ctx_clone.http).await.ok();
        });
    }
}

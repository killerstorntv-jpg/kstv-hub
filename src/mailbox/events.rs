use super::log;
use crate::AppState;
use serenity::model::channel::{Message, Reaction};
use serenity::model::event::MessageUpdateEvent;
use serenity::model::guild::Member;
use serenity::model::id::{ChannelId, MessageId};
use serenity::model::voice::VoiceState;
use serenity::prelude::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

static RECENT_MENTIONS: OnceLock<Mutex<HashMap<MessageId, (Vec<u64>, Instant, String)>>> =
    OnceLock::new();
static RECENT_MESSAGES: OnceLock<Mutex<HashMap<MessageId, (u64, String, Instant)>>> =
    OnceLock::new();

fn recent_mentions() -> &'static Mutex<HashMap<MessageId, (Vec<u64>, Instant, String)>> {
    RECENT_MENTIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn recent_messages() -> &'static Mutex<HashMap<MessageId, (u64, String, Instant)>> {
    RECENT_MESSAGES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub async fn on_message(_ctx: &Context, msg: &Message, state: &Arc<AppState>) {
    if msg.author.bot {
        return;
    }

    // Discord's delete event has no author. Keep a small in-memory index so
    // Mailbox can notify the author of a recently deleted message.
    {
        let mut messages = recent_messages().lock().unwrap();
        messages.retain(|_, (_, _, created)| created.elapsed() < Duration::from_secs(24 * 60 * 60));
        messages.insert(
            msg.id,
            (msg.author.id.get(), msg.author.name.clone(), Instant::now()),
        );
    }

    if msg.mentions.is_empty() {
        return;
    }

    let mentioned: Vec<u64> = msg
        .mentions
        .iter()
        .map(|u| u.id.get())
        .filter(|id| *id != msg.author.id.get())
        .collect();
    if mentioned.is_empty() {
        return;
    }

    recent_mentions().lock().unwrap().insert(
        msg.id,
        (mentioned.clone(), Instant::now(), msg.author.name.clone()),
    );

    for user_id in mentioned {
        log::log_event(
            &state.db,
            user_id as i64,
            "mention",
            &format!(
                "Mentionné par {} dans <#{}>",
                msg.author.name, msg.channel_id
            ),
        )
        .await
        .ok();
    }
}

pub async fn on_message_update(_ctx: &Context, event: &MessageUpdateEvent, state: &Arc<AppState>) {
    let Some(author) = &event.author else { return };
    if author.bot {
        return;
    }
    log::log_event(
        &state.db,
        author.id.get() as i64,
        "edit",
        &format!("Message édité dans <#{}>", event.channel_id),
    )
    .await
    .ok();
}

pub async fn on_message_delete(
    _ctx: &Context,
    channel_id: ChannelId,
    message_id: MessageId,
    state: &Arc<AppState>,
) {
    let ghost = recent_mentions().lock().unwrap().remove(&message_id);
    let deleted = recent_messages().lock().unwrap().remove(&message_id);

    if let Some((author_id, _author_name, created_at)) = deleted {
        if created_at.elapsed() < Duration::from_secs(24 * 60 * 60) {
            log::log_event(
                &state.db,
                author_id as i64,
                "delete",
                &format!("Ton message a été supprimé dans <#{channel_id}>"),
            )
            .await
            .ok();
        }
    }

    if let Some((mentioned, created_at, author_name)) = ghost {
        if created_at.elapsed() < Duration::from_secs(10) {
            for user_id in mentioned {
                log::log_event(
                    &state.db,
                    user_id as i64,
                    "ghost_ping",
                    &format!("Ghost ping de {author_name} dans <#{channel_id}>"),
                )
                .await
                .ok();
            }
        }
    }
}

pub async fn on_reaction(ctx: &Context, reaction: &Reaction, state: &Arc<AppState>) {
    let Some(reactor_id) = reaction.user_id else {
        return;
    };

    let Ok(message) = ctx
        .http
        .get_message(reaction.channel_id, reaction.message_id)
        .await
    else {
        return;
    };
    if message.author.bot || message.author.id == reactor_id {
        return;
    }

    let reactor_name = ctx
        .http
        .get_user(reactor_id)
        .await
        .map(|u| u.name)
        .unwrap_or_else(|_| "quelqu'un".to_string());

    log::log_event(
        &state.db,
        message.author.id.get() as i64,
        "reaction",
        &format!(
            "Réaction de {reactor_name} sur ton message dans <#{}>",
            reaction.channel_id
        ),
    )
    .await
    .ok();
}

pub async fn on_member_update(old: Option<&Member>, new: &Member, state: &Arc<AppState>) {
    let discord_id = new.user.id.get() as i64;

    if let Some(old) = old {
        if old.nick != new.nick {
            log::log_event(
                &state.db,
                discord_id,
                "pseudo",
                &format!("Pseudo changé : {:?} → {:?}", old.nick, new.nick),
            )
            .await
            .ok();
        }

        let added: Vec<_> = new
            .roles
            .iter()
            .filter(|r| !old.roles.contains(r))
            .collect();
        let removed: Vec<_> = old
            .roles
            .iter()
            .filter(|r| !new.roles.contains(r))
            .collect();

        for role in added {
            log::log_event(
                &state.db,
                discord_id,
                "role",
                &format!("Rôle ajouté : <@&{role}>"),
            )
            .await
            .ok();
        }
        for role in removed {
            log::log_event(
                &state.db,
                discord_id,
                "role",
                &format!("Rôle retiré : <@&{role}>"),
            )
            .await
            .ok();
        }
    }
}

pub async fn on_voice_state_update(
    old: Option<&VoiceState>,
    new: &VoiceState,
    state: &Arc<AppState>,
) {
    let discord_id = new.user_id.get() as i64;

    let was_in_voice = old.and_then(|s| s.channel_id).is_some();
    let now_in_voice = new.channel_id.is_some();

    let description = match (was_in_voice, now_in_voice) {
        (false, true) => Some("A rejoint un salon vocal".to_string()),
        (true, false) => Some("A quitté un salon vocal".to_string()),
        (true, true) if old.and_then(|s| s.channel_id) != new.channel_id => {
            Some("A changé de salon vocal".to_string())
        }
        _ => None,
    };

    if let Some(description) = description {
        log::log_event(&state.db, discord_id, "voice", &description)
            .await
            .ok();
    }
}

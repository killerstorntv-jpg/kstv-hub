use crate::games::config;
use crate::AppState;
use anyhow::Result;
use serenity::builder::{
    CreateActionRow, CreateAttachment, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption,
};
use serenity::model::application::{ComponentInteractionDataKind, Interaction};
use serenity::model::channel::{GuildChannel, Message};
use serenity::prelude::*;

const SELECT_ID: &str = "fils_game_select";

pub async fn on_thread_create(ctx: &Context, thread: &GuildChannel) {
    let Some(parent_id) = thread.parent_id else {
        return;
    };
    let Ok(parent) = ctx.http.get_channel(parent_id).await else {
        return;
    };
    let Some(parent) = parent.guild() else { return };
    if parent.name != "fils" {
        return;
    }

    let mut options: Vec<CreateSelectMenuOption> = config::GAMES
        .iter()
        .map(|g| CreateSelectMenuOption::new(g.label, g.key))
        .collect();
    options.push(CreateSelectMenuOption::new(
        config::GAKURAN_ONLY.1,
        config::GAKURAN_ONLY.0,
    ));

    let menu = CreateSelectMenu::new(SELECT_ID, CreateSelectMenuKind::String { options })
        .placeholder("Pour quel jeu est cette annonce ?");

    thread
        .send_message(
            &ctx.http,
            serenity::builder::CreateMessage::new()
                .content("Pour quel jeu est cette annonce ? Ton prochain message dans ce fil sera posté automatiquement dans le salon général du jeu choisi.")
                .components(vec![CreateActionRow::SelectMenu(menu)]),
        )
        .await
        .ok();
}

pub async fn handle_interaction(ctx: &Context, interaction: &Interaction) -> Result<()> {
    let Interaction::Component(component) = interaction else {
        return Ok(());
    };
    if component.data.custom_id != SELECT_ID {
        return Ok(());
    }
    let ComponentInteractionDataKind::StringSelect { values } = &component.data.kind else {
        return Ok(());
    };
    let Some(game_key) = values.first() else {
        return Ok(());
    };

    let data = ctx.data.read().await;
    let state = data
        .get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone();
    drop(data);

    sqlx::query(
        "INSERT INTO thread_announcements (thread_id, game_key, admin_id) VALUES ($1, $2, $3)
         ON CONFLICT (thread_id) DO UPDATE SET game_key = $2",
    )
    .bind(component.channel_id.get() as i64)
    .bind(game_key)
    .bind(component.user.id.get() as i64)
    .execute(&state.db)
    .await
    .ok();

    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content("Écris maintenant ton annonce, elle sera relayée automatiquement.")
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

pub async fn on_message(ctx: &Context, msg: &Message) {
    if msg.author.bot {
        return;
    }

    let data = ctx.data.read().await;
    let state = data
        .get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone();
    drop(data);

    let pending: Option<(String,)> = sqlx::query_as(
        "SELECT game_key FROM thread_announcements WHERE thread_id = $1 AND admin_id = $2",
    )
    .bind(msg.channel_id.get() as i64)
    .bind(msg.author.id.get() as i64)
    .fetch_optional(&state.db)
    .await
    .unwrap_or(None);

    let Some((game_key,)) = pending else { return };

    let target_label = if game_key == config::GAKURAN_ONLY.0 {
        Some(config::GAKURAN_ONLY.1)
    } else {
        config::find(&game_key).map(|g| g.label)
    };
    let Some(label) = target_label else { return };

    if let Some(guild_id) = msg.guild_id {
        if let Ok(channels) = guild_id.channels(&ctx.http).await {
            if let Some(category) = channels.values().find(|c| {
                c.kind == serenity::model::channel::ChannelType::Category && c.name == label
            }) {
                if let Some(target) = channels
                    .values()
                    .find(|c| c.name == "général-textuel" && c.parent_id == Some(category.id))
                {
                    // Récupère les médias (images, vidéos, fichiers...) du message source pour
                    // les recopier en pièces jointes du message relayé, en plus du texte.
                    let mut files = Vec::new();
                    for attachment in &msg.attachments {
                        match CreateAttachment::url(&ctx.http, &attachment.url).await {
                            Ok(file) => files.push(file),
                            Err(e) => {
                                tracing::warn!(
                                    "Impossible de récupérer le média {} pour l'annonce: {e:?}",
                                    attachment.url
                                );
                            }
                        }
                    }

                    let mut create_msg = CreateMessage::new()
                        .content(format!("📢 **Annonce {label}**\n\n{}", msg.content));
                    for file in files {
                        create_msg = create_msg.add_file(file);
                    }

                    target.id.send_message(&ctx.http, create_msg).await.ok();
                }
            }
        }
    }

    sqlx::query("DELETE FROM thread_announcements WHERE thread_id = $1")
        .bind(msg.channel_id.get() as i64)
        .execute(&state.db)
        .await
        .ok();
}

use crate::AppState;
use anyhow::Result;
use chrono::{Duration, Utc};
use rand::Rng;
use serenity::model::channel::{Message, PermissionOverwrite, PermissionOverwriteType};
use serenity::model::guild::Member;
use serenity::model::id::{ChannelId, GuildId};
use serenity::model::Permissions;
use serenity::prelude::*;
use std::sync::Arc;
use std::sync::OnceLock;
use std::time::Duration as StdDuration;
use tracing::{info, warn};

static EXPIRY_WORKER_STARTED: OnceLock<()> = OnceLock::new();

/// Expire les sessions abandonnées, même si aucun nouveau message n'arrive.
pub fn start_expiry_worker(ctx: &Context, state: Arc<AppState>) {
    if EXPIRY_WORKER_STARTED.set(()).is_err() {
        return;
    }

    let ctx = ctx.clone();
    tokio::spawn(async move {
        loop {
            if let Err(error) = expire_stale_sessions(&ctx, &state).await {
                warn!("Nettoyage des vérifications expirées impossible: {error:?}");
            }
            tokio::time::sleep(StdDuration::from_secs(60)).await;
        }
    });
}

/// Supprime les anciens salons de vérification dont la session a déjà disparu.
/// Cette réparation s'exécute au démarrage pour nettoyer les salons laissés par
/// les versions antérieures du bot.
pub async fn cleanup_orphan_channels(
    ctx: &Context,
    guild_id: GuildId,
    state: &Arc<AppState>,
) -> Result<()> {
    let active_channel_ids: Vec<i64> =
        sqlx::query_scalar("SELECT channel_id FROM verification_sessions")
            .fetch_all(&state.db)
            .await?;
    let channels = guild_id.channels(&ctx.http).await?;
    for channel in channels.values() {
        if channel.name.starts_with("verification-")
            && !active_channel_ids.contains(&(channel.id.get() as i64))
        {
            channel.delete(&ctx.http).await.ok();
        }
    }
    Ok(())
}

async fn expire_stale_sessions(ctx: &Context, state: &Arc<AppState>) -> Result<()> {
    let sessions = sqlx::query_as::<_, VerificationSession>(
        "SELECT id, discord_id, channel_id, expected_answer, attempts_used, max_attempts, expires_at
         FROM verification_sessions WHERE expires_at <= now()",
    )
    .fetch_all(&state.db)
    .await?;
    for session in sessions {
        expire_session(ctx, &session, state).await?;
    }
    Ok(())
}

/// Crée le salon privé de vérification pour un membre, ou le place en file
/// d'attente si la limite de vérifications simultanées (30, section 1.2) est atteinte.
pub async fn start_verification(
    ctx: &Context,
    member: &Member,
    state: &Arc<AppState>,
) -> Result<()> {
    // S'assure que le membre existe en base.
    sqlx::query(
        "INSERT INTO members (discord_id) VALUES ($1)
         ON CONFLICT (discord_id) DO NOTHING",
    )
    .bind(member.user.id.get() as i64)
    .execute(&state.db)
    .await?;

    let already_pending: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM verification_sessions WHERE discord_id = $1")
            .bind(member.user.id.get() as i64)
            .fetch_one(&state.db)
            .await?;
    if already_pending > 0 {
        return Ok(());
    }

    let active_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM verification_sessions")
        .fetch_one(&state.db)
        .await?;

    if active_count as u32 >= state.config.max_concurrent_verifications {
        // File d'attente : on prévient le membre en DM, un job périodique
        // (voir spawn_queue_processor) le fera avancer dès qu'une place se libère.
        let dm = member.user.create_dm_channel(ctx).await?;
        dm.id
            .say(
                &ctx.http,
                "Le nombre maximum de vérifications simultanées est atteint. \
             Tu es en file d'attente, ton salon de vérification sera créé \
             automatiquement dès qu'une place se libère.",
            )
            .await
            .ok();
        return Ok(());
    }

    create_verification_channel(ctx, member, state).await
}

async fn create_verification_channel(
    ctx: &Context,
    member: &Member,
    state: &Arc<AppState>,
) -> Result<()> {
    let guild_id = member.guild_id;

    // L'ID du rôle @everyone est toujours égal à l'ID du serveur.
    let everyone_role = serenity::model::id::RoleId::new(guild_id.get());

    let overwrites = vec![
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
            kind: PermissionOverwriteType::Member(member.user.id),
        },
    ];

    let channel = guild_id
        .create_channel(
            &ctx.http,
            serenity::builder::CreateChannel::new(format!("verification-{}", member.user.id.get()))
                .kind(serenity::model::channel::ChannelType::Text)
                .permissions(overwrites),
        )
        .await?;

    // Génère un calcul simple (addition/soustraction/multiplication de petits nombres).
    let (question, answer) = generate_math_question();

    channel
        .say(
            &ctx.http,
            format!(
                "Bienvenue {} !\n\nPour vérifier que tu n'es pas un robot, résous ce calcul \
                 et envoie simplement le résultat dans ce salon :\n\n**{}**\n\n\
                 Tu as **{} essais** et **{} minutes** pour répondre.",
                member.mention(),
                question,
                state.config.verification_max_attempts,
                state.config.verification_timeout_minutes,
            ),
        )
        .await?;

    let expires_at = Utc::now() + Duration::minutes(state.config.verification_timeout_minutes);

    sqlx::query(
        "INSERT INTO verification_sessions
            (discord_id, channel_id, expected_answer, max_attempts, expires_at)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(member.user.id.get() as i64)
    .bind(channel.id.get() as i64)
    .bind(answer)
    .bind(state.config.verification_max_attempts as i32)
    .bind(expires_at)
    .execute(&state.db)
    .await?;

    info!(
        "Salon de vérification créé pour {} ({})",
        member.user.name, channel.id
    );
    Ok(())
}

fn generate_math_question() -> (String, i32) {
    let mut rng = rand::thread_rng();
    let a = rng.gen_range(1..=20);
    let b = rng.gen_range(1..=20);
    match rng.gen_range(0..3) {
        0 => (format!("{a} + {b} = ?"), a + b),
        1 => (format!("{a} - {b} = ?"), a - b),
        _ => (format!("{a} x {b} = ?"), a * b),
    }
}

/// Traite un message envoyé dans un salon de vérification : compare la réponse,
/// gère les essais restants, et déclenche la suite du flow en cas de succès.
pub async fn handle_verification_message(
    ctx: &Context,
    msg: &Message,
    state: &Arc<AppState>,
) -> Result<bool> {
    let Some(session) = sqlx::query_as::<_, VerificationSession>(
        "SELECT id, discord_id, channel_id, expected_answer, attempts_used, max_attempts, expires_at
         FROM verification_sessions WHERE channel_id = $1",
    )
    .bind(msg.channel_id.get() as i64)
    .fetch_optional(&state.db)
    .await?
    else {
        return Ok(false); // Pas un salon de vérification.
    };

    if Utc::now() > session.expires_at {
        expire_session(ctx, &session, state).await?;
        return Ok(true);
    }

    let Ok(answer) = msg.content.trim().parse::<i32>() else {
        msg.reply(
            &ctx.http,
            "Merci d'envoyer uniquement le nombre résultat du calcul.",
        )
        .await
        .ok();
        return Ok(true);
    };

    if answer == session.expected_answer {
        complete_verification(ctx, &session, state).await?;
    } else {
        let attempts_used = session.attempts_used + 1;
        if attempts_used >= session.max_attempts {
            expire_session(ctx, &session, state).await?;
        } else {
            sqlx::query("UPDATE verification_sessions SET attempts_used = $1 WHERE id = $2")
                .bind(attempts_used)
                .bind(session.id)
                .execute(&state.db)
                .await?;
            let remaining = session.max_attempts - attempts_used;
            msg.reply(
                &ctx.http,
                format!("Mauvaise réponse. Il te reste **{remaining} essai(s)**."),
            )
            .await
            .ok();
        }
    }

    Ok(true)
}

async fn complete_verification(
    ctx: &Context,
    session: &VerificationSession,
    state: &Arc<AppState>,
) -> Result<()> {
    sqlx::query("UPDATE members SET verified = TRUE, verified_at = now() WHERE discord_id = $1")
        .bind(session.discord_id)
        .execute(&state.db)
        .await?;

    let channel_id = ChannelId::new(session.channel_id as u64);
    channel_id
        .say(
            &ctx.http,
            "Vérification réussie ! Passons à la personnalisation de ton profil.",
        )
        .await
        .ok();

    if let Ok(user) = ctx
        .http
        .get_user(serenity::model::id::UserId::new(session.discord_id as u64))
        .await
    {
        if let Ok(dm) = user.create_dm_channel(ctx).await {
            dm.id
                .say(&ctx.http, "Vérification réussie ! Bienvenue sur KSTV Hub.")
                .await
                .ok();
        }
    }

    sqlx::query("DELETE FROM verification_sessions WHERE id = $1")
        .bind(session.id)
        .execute(&state.db)
        .await?;

    // Enchaîne sur la sélection des plateformes (section 1.3) dans le même salon.
    super::platforms::send_platform_selection(ctx, channel_id).await?;

    // Nettoyage de secours pour un membre qui abandonne la personnalisation.
    schedule_channel_deletion(ctx, channel_id, StdDuration::from_secs(30 * 60));

    Ok(())
}

/// Échec de la vérification (essais épuisés ou délai dépassé) : le membre est
/// exclu du serveur ("expulsé ou réinvité", section 1.2 — on choisit l'expulsion,
/// il pourra revenir via le lien d'invitation permanent).
async fn expire_session(
    ctx: &Context,
    session: &VerificationSession,
    state: &Arc<AppState>,
) -> Result<()> {
    warn!(
        "Échec de vérification pour discord_id={}",
        session.discord_id
    );

    let channel_id = ChannelId::new(session.channel_id as u64);
    channel_id
        .say(
            &ctx.http,
            "Échec de la vérification (essais ou temps épuisés). Tu vas être retiré du serveur, \
             tu peux revenir avec le lien d'invitation.",
        )
        .await
        .ok();

    sqlx::query("DELETE FROM verification_sessions WHERE id = $1")
        .bind(session.id)
        .execute(&state.db)
        .await?;

    // Laisse un instant pour que le membre lise le message avant expulsion + suppression du salon.
    let ctx_clone = ctx.clone();
    let guild_id_result: Option<GuildId> = channel_id
        .to_channel(&ctx.http)
        .await
        .ok()
        .and_then(|c| c.guild())
        .map(|gc| gc.guild_id);
    let discord_id = session.discord_id;
    let channel_id_owned = channel_id;

    tokio::spawn(async move {
        tokio::time::sleep(StdDuration::from_secs(10)).await;
        if let Some(guild_id) = guild_id_result {
            let _ = guild_id
                .kick(
                    &ctx_clone.http,
                    serenity::model::id::UserId::new(discord_id as u64),
                )
                .await;
        }
        let _ = channel_id_owned.delete(&ctx_clone.http).await;
    });

    Ok(())
}

/// Planifie une suppression tolérante aux doublons : un second minuteur qui
/// rencontre un salon déjà supprimé n'a simplement rien à faire.
pub fn schedule_channel_deletion(ctx: &Context, channel_id: ChannelId, delay: StdDuration) {
    let ctx = ctx.clone();
    tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        let _ = channel_id.delete(&ctx.http).await;
    });
}

#[derive(sqlx::FromRow)]
struct VerificationSession {
    id: uuid::Uuid,
    discord_id: i64,
    channel_id: i64,
    expected_answer: i32,
    attempts_used: i32,
    max_attempts: i32,
    expires_at: chrono::DateTime<Utc>,
}

mod data;
mod finalize;
mod games;
mod interactions;
mod platforms;
mod verification;
mod welcome;

use crate::AppState;
use anyhow::Result;
use serenity::model::application::Interaction;
use serenity::model::channel::Message;
use serenity::model::guild::Member;
use serenity::prelude::*;

/// Démarre le flow d'onboarding pour un nouveau membre (sections 1.1 et 1.2) :
/// DM de bienvenue puis création du salon de vérification.
pub async fn start_onboarding(ctx: &Context, member: &Member) -> Result<()> {
    let state = get_state(ctx).await;

    welcome::send_welcome_dm(ctx, member).await?;
    verification::start_verification(ctx, member, &state).await?;

    Ok(())
}

/// Démarre les tâches qui doivent fonctionner même sans nouvel événement Discord.
pub async fn start_background_jobs(ctx: &Context) {
    verification::start_expiry_worker(ctx, get_state(ctx).await);
}

pub async fn cleanup_orphan_verification_channels(
    ctx: &Context,
    guild_id: serenity::model::id::GuildId,
) -> Result<()> {
    verification::cleanup_orphan_channels(ctx, guild_id, &get_state(ctx).await).await
}

/// Traite un message entrant : s'il s'agit d'une réponse à un calcul de
/// vérification, le module verification s'en occupe.
pub async fn handle_message(ctx: &Context, msg: &Message) -> Result<()> {
    if msg.author.bot {
        return Ok(());
    }
    let state = get_state(ctx).await;
    verification::handle_verification_message(ctx, msg, &state).await?;
    Ok(())
}

/// Route les interactions (menus déroulants, modals) liées à l'onboarding.
pub async fn handle_interaction(ctx: &Context, interaction: &Interaction) -> Result<()> {
    let state = get_state(ctx).await;

    match interaction {
        Interaction::Component(component) => {
            interactions::route_component(ctx, component, &state).await?;
        }
        Interaction::Modal(modal) => {
            interactions::route_modal(ctx, modal, &state).await?;
        }
        _ => {}
    }

    Ok(())
}

async fn get_state(ctx: &Context) -> std::sync::Arc<AppState> {
    let data = ctx.data.read().await;
    data.get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone()
}

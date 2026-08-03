use anyhow::Result;
use serenity::model::id::{ChannelId, GuildId, RoleId, UserId};
use serenity::prelude::*;
use std::time::Duration;

/// Termine l'onboarding : attribue le rôle "Vérifié" et prévient le membre.
///
/// Le rôle peut être configuré via l'ID de rôle `VERIFIED_ROLE_ID` dans le .env.
/// Si la variable n'est pas définie, on recherche le rôle par nom.
pub async fn finalize_onboarding(
    ctx: &Context,
    guild_id: GuildId,
    user_id: UserId,
    channel_id: ChannelId,
) -> Result<()> {
    const VERIFIED_ROLE_NAME: &str = "Vérifié";

    let roles = guild_id.roles(&ctx.http).await?;
    let verified_role_id = std::env::var("VERIFIED_ROLE_ID")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .map(RoleId::new)
        .or_else(|| {
            roles
                .iter()
                .find(|(_, r)| r.name == VERIFIED_ROLE_NAME)
                .map(|(id, _)| *id)
        });

    if let Some(role_id) = verified_role_id {
        guild_id
            .member(&ctx.http, user_id)
            .await?
            .add_role(&ctx.http, role_id)
            .await?;
    }

    channel_id
        .say(
            &ctx.http,
            "Ton profil est enregistré, bienvenue sur KSTV Hub ! Tu peux continuer à \
             renseigner tes pseudos ci-dessus si ce n'est pas déjà fait. Ce salon sera \
             nettoyé automatiquement dans quelques minutes.",
        )
        .await?;

    // Le membre peut lire le message, puis le salon privé disparaît.
    super::verification::schedule_channel_deletion(ctx, channel_id, Duration::from_secs(120));

    Ok(())
}

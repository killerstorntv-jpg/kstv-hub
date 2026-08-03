use anyhow::Result;
use serenity::model::guild::Member;
use serenity::prelude::*;

/// Envoie le DM de bienvenue au nouveau membre (section 1.1).
///
/// Note : si le membre a déjà fourni une clé Gemini par le passé (section 1.1,
/// "chat-ia"), on pourra ici l'utiliser pour personnaliser les réponses à ses
/// questions dans ce DM. Cette intégration IA sera ajoutée avec le module
/// chat-ia (section 2.1) — pour l'instant on envoie un message statique.
pub async fn send_welcome_dm(ctx: &Context, member: &Member) -> Result<()> {
    let dm_channel = member.user.create_dm_channel(ctx).await?;

    dm_channel
        .id
        .say(
            &ctx.http,
            format!(
                "Bienvenue sur **KSTV Hub**, {} !\n\n\
                Pour accéder au serveur, tu vas devoir répondre à un petit calcul de \
                vérification. Un salon privé vient d'être créé pour toi sur le serveur, \
                rends-toi y pour continuer.",
                member.user.name
            ),
        )
        .await?;

    Ok(())
}

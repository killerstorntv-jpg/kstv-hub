use crate::AppState;
use serenity::model::id::GuildId;
use serenity::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

pub async fn update_hierarchy(ctx: &Context, guild_id: GuildId, state: &Arc<AppState>) {
    let roles = guild_id.roles(&ctx.http).await.unwrap_or_default();
    let mut hierarchy: HashMap<String, Vec<String>> = HashMap::new();

    let tiers = vec![
        ("Modérateur test", 1),
        ("Modérateur", 2),
        ("Modérateur chef", 3),
        ("Administrateur", 4),
    ];

    let mut members = guild_id.members(&ctx.http, Some(1000), None).await.unwrap_or_default();

    members.retain(|m| !m.user.bot);

    for member in &members {
        let highest_tier = member.roles.iter()
            .filter_map(|r| roles.get(r))
            .filter_map(|r| {
                tiers.iter()
                    .find(|(name, _)| r.name == *name)
                    .map(|(_, tier)| tier)
            })
            .max();

        if let Some(tier) = highest_tier {
            let tier_name = tiers.iter().find(|(_, t)| t == tier).map(|(n, _)| *n).unwrap_or("Inconnu");
            hierarchy.entry(tier_name.to_string())
                .or_insert_with(Vec::new)
                .push(member.display_name().to_string());
        }
    }

    let channels = guild_id.channels(&ctx.http).await.unwrap_or_default();
    let Some(channel) = channels.values().find(|c| c.name == "hiérarchie") else { return };

    let content = {
        let empty: Vec<String> = Vec::new();
        format!("## Hiérarchie du staff\n\n{}", 
            tiers.iter().map(|(name, _)| {
                let names = hierarchy.get(*name).unwrap_or(&empty);
                format!("**{}** ({}):\n{}", name, names.len(), names.join(", "))
            }).collect::<Vec<_>>().join("\n\n")
        )
    };

    let current_user_id = ctx.http.get_current_user().await.map(|u| u.id).unwrap_or(0.into());
    let mut fetch = serenity::builder::GetMessages::default();
    fetch.limit(10);
    let messages = channel.id.messages(&ctx.http, fetch).await.unwrap_or_default();
    if let Some(mut existing) = messages.into_iter().find(|m| m.author.id == current_user_id) {
        let edit = serenity::builder::EditMessage::default().content(&content);
        let _ = existing.edit(&ctx.http, edit).await;
    } else {
        let _ = channel.id.say(&ctx.http, content).await;
    }
}

mod blr;
mod data;
mod teams;

use crate::setup::roles;
use crate::tickets::open_ticket;
use crate::AppState;
use anyhow::Result;
use serenity::builder::{
    CreateActionRow, CreateButton, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
};
use serenity::model::application::{ComponentInteraction, Interaction, ModalInteraction};
use serenity::model::id::ChannelId;
use serenity::model::Permissions;
use serenity::prelude::*;
use std::sync::Arc;

pub use blr::{handle_command, register_commands};

const TIERS: &[(&str, &str)] = &[
    ("perm", "Perm"),
    ("etoile", "Étoile"),
    ("diamant", "Diamant"),
    ("couronne", "Couronne / Galaxie"),
];

pub async fn send_panel(ctx: &Context, channel_id: ChannelId) -> Result<()> {
    let state = get_state(ctx).await;
    let mut rows = Vec::new();

    for (tier, label) in TIERS {
        let ranks = if *tier == "couronne" {
            let mut c = data::ranks_for_tier(&state.db, "couronne")
                .await
                .unwrap_or_default();
            c.extend(
                data::ranks_for_tier(&state.db, "galaxie")
                    .await
                    .unwrap_or_default(),
            );
            c
        } else {
            data::ranks_for_tier(&state.db, tier)
                .await
                .unwrap_or_default()
        };

        let options: Vec<CreateSelectMenuOption> = ranks
            .iter()
            .map(|r| {
                CreateSelectMenuOption::new(format!("{} — {} €", r.label, r.price_eur), &r.rank_key)
            })
            .collect();
        if options.is_empty() {
            continue;
        }

        let menu = CreateSelectMenu::new(
            format!("contrib_select_{tier}"),
            CreateSelectMenuKind::String { options },
        )
        .placeholder(format!("Rangs {label}"));
        rows.push(CreateActionRow::SelectMenu(menu));
    }

    // Bouton pour configurer sa Team (rangs Couronne/Galaxie/Diamant)
    let team_button = CreateButton::new("contrib_team_setup")
        .label("⚙️ Configurer ma Team")
        .style(serenity::all::ButtonStyle::Primary);
    rows.push(CreateActionRow::Buttons(vec![team_button]));

    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content("Postule à un rang contributeur ou configure ta Team existante.")
                .components(rows),
        )
        .await?;
    Ok(())
}

async fn get_state(ctx: &Context) -> Arc<AppState> {
    let data = ctx.data.read().await;
    data.get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone()
}

pub async fn handle_interaction(ctx: &Context, interaction: &Interaction) -> Result<()> {
    match interaction {
        Interaction::Component(component) => {
            let id = component.data.custom_id.as_str();
            let state = get_state(ctx).await;

            if id.starts_with("contrib_select_") {
                handle_rank_selected(ctx, component).await?;
            } else if let Some(rest) = id.strip_prefix("contrib_method_") {
                handle_method(ctx, component, rest).await?;
            } else if let Some(rest) = id.strip_prefix("contrib_validate_") {
                handle_validate(ctx, component, rest).await?;
            } else if id == "contrib_team_setup" {
                teams::handle_team_setup(ctx, component, &state).await?;
            }
        }
        Interaction::Modal(modal) => {
            let state = get_state(ctx).await;
            if modal.data.custom_id == "team_setup_modal" {
                teams::handle_team_modal(ctx, modal, &state).await?;
            }
        }
        _ => {}
    }
    Ok(())
}

async fn handle_rank_selected(ctx: &Context, interaction: &ComponentInteraction) -> Result<()> {
    let serenity::model::application::ComponentInteractionDataKind::StringSelect { values } =
        &interaction.data.kind
    else {
        return Ok(());
    };
    let Some(rank_key) = values.first() else {
        return Ok(());
    };
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };

    let state = get_state(ctx).await;
    let Some(rank) = data::get_rank(&state.db, rank_key).await? else {
        return Ok(());
    };

    let channel_name = format!("contrib-{}", interaction.user.name.to_lowercase());
    let intro = format!(
        "{} postule pour le rang **{}** ({} €). Choisis ton moyen de paiement ci-dessous.",
        interaction.user.mention(),
        rank.label,
        rank.price_eur
    );
    let channel_id = open_ticket(
        ctx,
        guild_id,
        interaction.user.id,
        "contribuable",
        &channel_name,
        &intro,
        &state,
    )
    .await?;

    let payment_id = data::create_payment(
        &state.db,
        interaction.user.id.get() as i64,
        rank_key,
        channel_id.get() as i64,
    )
    .await?;

    let buttons = vec![
        CreateButton::new(format!("contrib_method_{payment_id}_paysafecard")).label("Paysafecard"),
        CreateButton::new(format!("contrib_method_{payment_id}_paypal")).label("PayPal"),
    ];
    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new().components(vec![CreateActionRow::Buttons(buttons)]),
        )
        .await
        .ok();

    interaction
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!("Ton ticket : <#{channel_id}>"))
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

async fn handle_method(
    ctx: &Context,
    interaction: &ComponentInteraction,
    rest: &str,
) -> Result<()> {
    let Some((payment_id_str, method)) = rest.rsplit_once('_') else {
        return Ok(());
    };
    let Ok(payment_id) = payment_id_str.parse::<uuid::Uuid>() else {
        return Ok(());
    };

    let state = get_state(ctx).await;
    data::set_method(&state.db, payment_id, method).await?;

    let validate_button = CreateButton::new(format!("contrib_validate_{payment_id}"))
        .label("Valider le paiement (staff)");

    interaction
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!(
                        "Méthode choisie : **{method}**. Envoie la preuve de paiement ici, un membre du staff validera manuellement."
                    ))
                    .components(vec![CreateActionRow::Buttons(vec![validate_button])]),
            ),
        )
        .await?;
    Ok(())
}

async fn handle_validate(
    ctx: &Context,
    interaction: &ComponentInteraction,
    payment_id_str: &str,
) -> Result<()> {
    let Ok(payment_id) = payment_id_str.parse::<uuid::Uuid>() else {
        return Ok(());
    };

    if !has_staff_permission(ctx, interaction).await {
        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("Seul le staff (Administrateur ou rôle Gestion Contribuable) peut valider un paiement.")
                        .ephemeral(true),
                ),
            )
            .await
            .ok();
        return Ok(());
    }

    let state = get_state(ctx).await;
    let Some(payment) = data::get_payment(&state.db, payment_id).await? else {
        return Ok(());
    };
    let Some(rank) = data::get_rank(&state.db, &payment.rank_key).await? else {
        return Ok(());
    };
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };

    let role = roles::ensure_role(ctx, guild_id, &rank.label, data::tier_color(&rank.tier)).await?;
    guild_id
        .member(
            &ctx.http,
            serenity::model::id::UserId::new(payment.discord_id as u64),
        )
        .await?
        .add_role(&ctx.http, role.id)
        .await
        .ok();

    data::validate_payment(&state.db, payment_id).await?;
    data::set_current_rank(&state.db, payment.discord_id, Some(&payment.rank_key)).await?;

    // Si le rang est Couronne, Galaxie ou Diamant, on propose directement au contributeur de
    // choisir le nom de sa Team et de son salon vocal (au lieu de créer un espace au nom
    // générique automatiquement). C'est ce bouton qui ouvre le salon privé de gestion de la
    // Team, où l'on gère ensuite qui a accès au rôle.
    let is_team_eligible = matches!(rank.tier.as_str(), "couronne" | "galaxie" | "diamant");

    let extra_note = if is_team_eligible {
        "\n\nClique sur le bouton ci-dessous pour choisir le nom de ta Team et de son salon vocal."
    } else {
        ""
    };

    let mut response = CreateInteractionResponseMessage::new().content(format!(
        "Paiement validé, rôle **{}** attribué.{extra_note}",
        rank.label
    ));

    if is_team_eligible {
        let team_button = CreateButton::new("contrib_team_setup")
            .label("⚙️ Configurer ma Team")
            .style(serenity::all::ButtonStyle::Primary);
        response = response.components(vec![CreateActionRow::Buttons(vec![team_button])]);
    }

    interaction
        .create_response(&ctx.http, CreateInteractionResponse::Message(response))
        .await?;
    Ok(())
}

async fn has_staff_permission(ctx: &Context, interaction: &ComponentInteraction) -> bool {
    if let Some(member) = &interaction.member {
        if let Some(perms) = member.permissions {
            if perms.contains(Permissions::ADMINISTRATOR) {
                return true;
            }
        }
        if let Some(guild_id) = interaction.guild_id {
            if let Ok(roles) = guild_id.roles(&ctx.http).await {
                if let Some((role_id, _)) =
                    roles.iter().find(|(_, r)| r.name == "Gestion Contribuable")
                {
                    return member.roles.contains(role_id);
                }
            }
        }
    }
    false
}
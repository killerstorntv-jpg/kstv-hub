use super::data::games_for_platform;
use anyhow::Result;
use serenity::builder::{
    CreateActionRow, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
};

pub fn select_id_for(platform: &str) -> String {
    format!("onboarding_games_{platform}")
}

/// Construit le menu de sélection des jeux pour une plateforme donnée.
pub fn build_game_select_row(platform: &str) -> Result<CreateActionRow> {
    let games = games_for_platform(platform);
    let options: Vec<CreateSelectMenuOption> = games
        .iter()
        .map(|(key, label)| CreateSelectMenuOption::new(*label, *key))
        .collect();

    let menu = CreateSelectMenu::new(
        select_id_for(platform),
        CreateSelectMenuKind::String { options },
    )
    .placeholder(format!("Jeux {}", super::data::platform_label(platform)))
    .min_values(0)
    .max_values(games.len() as u8);

    Ok(CreateActionRow::SelectMenu(menu))
}

/// Un ticket de création peut être ouvert si un jeu n'est pas listé
/// (section 1.4) : `demande_creation_jeux_[plateforme]_[nom_du_jeu]`.
/// Le nom de salon correspondant, pour le module ticketSystem à venir.
pub fn creation_ticket_channel_name(platform: &str, game_name: &str) -> String {
    let slug = game_name
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>();
    format!("demande_creation_jeux_{platform}_{slug}")
}

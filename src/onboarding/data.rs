/// Plateformes proposées lors de l'onboarding (section 1.3).
pub const PLATFORMS: &[(&str, &str)] = &[
    ("steam", "Steam"),
    ("epic_games", "Epic Games"),
    ("roblox", "Roblox"),
    ("riot_games", "Riot Games"),
];

/// Jeux disponibles par plateforme (section 1.4).
/// Retourne la liste (clé interne, nom affiché) pour une plateforme donnée.
pub fn games_for_platform(platform: &str) -> &'static [(&'static str, &'static str)] {
    match platform {
        "steam" => &[
            ("lethal_company", "Lethal Company"),
            ("gta5_enhanced", "GTA5 Enhanced"),
            ("gta5_original", "GTA5 Original"),
        ],
        "epic_games" => &[("fortnite", "Fortnite"), ("rocket_league", "Rocket League")],
        "roblox" => &[
            ("the_strongest_battleground", "The Strongest Battleground"),
            ("gakuran", "Gakuran"),
            ("blox_fruit", "Blox Fruit"),
            ("creature_of_sonaria", "Creature of Sonaria"),
        ],
        "riot_games" => &[
            ("league_of_legends", "League of Legends"),
            ("valorant", "Valorant"),
        ],
        _ => &[],
    }
}

/// Le pseudo est-il obligatoire pour ce jeu ? (Roblox = obligatoire, section 1.5)
pub fn username_required(platform: &str) -> bool {
    platform == "roblox"
}

pub fn platform_label(platform: &str) -> &'static str {
    PLATFORMS
        .iter()
        .find(|(key, _)| *key == platform)
        .map(|(_, label)| *label)
        .unwrap_or("Inconnu")
}

pub fn game_label(platform: &str, game: &str) -> &'static str {
    games_for_platform(platform)
        .iter()
        .find(|(key, _)| *key == game)
        .map(|(_, label)| *label)
        .unwrap_or("Inconnu")
}

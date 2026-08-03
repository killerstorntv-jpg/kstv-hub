pub struct GameConfig {
    pub key: &'static str,
    pub label: &'static str,
    pub modes: &'static [&'static str],
    /// Si Some(mode), le choix des tiers n'apparaît que pour ce mode précis.
    /// Si None et tiers non vide, le tier est toujours demandé (simplification
    /// pour les jeux Roblox qui utilisent des tranches de niveau/kills).
    pub ranked_mode: Option<&'static str>,
    pub tiers: &'static [&'static str],
}

/// Simplification assumée : pour The Strongest Battleground et Blox Fruit, le
/// vrai système utilise des tranches dynamiques (kills/niveau par pas de 100
/// ou 500) redemandées régulièrement. Ici on utilise des tranches fixes pour
/// ce premier jet ; à affiner si besoin.
pub const GAMES: &[GameConfig] = &[
    GameConfig {
        key: "fortnite",
        label: "Fortnite",
        modes: &["Build", "No Build", "Ranked", "Lego", "Creative"],
        ranked_mode: Some("Ranked"),
        tiers: &[
            "Bronze", "Argent", "Or", "Platine", "Diamant", "Élite", "Champion", "Unreal",
        ],
    },
    GameConfig {
        key: "rocket_league",
        label: "Rocket League",
        modes: &["Casual", "Competitive", "Rumble", "Dropshot", "Snow Day"],
        ranked_mode: Some("Competitive"),
        tiers: &[
            "Bronze",
            "Argent",
            "Or",
            "Platine",
            "Diamant",
            "Champion",
            "Grand Champion",
            "SSL",
        ],
    },
    GameConfig {
        key: "lethal_company",
        label: "Lethal Company",
        modes: &["Vanilla", "Moddé"],
        ranked_mode: None,
        tiers: &["Débutant", "Intermédiaire", "Expert"],
    },
    GameConfig {
        key: "gta5_enhanced",
        label: "GTA5 Enhanced",
        modes: &["Braquage", "Course", "Deathmatch", "Mission", "RP"],
        ranked_mode: None,
        tiers: &[],
    },
    GameConfig {
        key: "gta5_original",
        label: "GTA5 Original",
        modes: &["Braquage", "Course", "Deathmatch", "Mission", "RP"],
        ranked_mode: None,
        tiers: &[],
    },
    GameConfig {
        key: "the_strongest_battleground",
        label: "The Strongest Battleground",
        modes: &["Classé"],
        ranked_mode: None,
        tiers: &[
            "0-99 kills",
            "100-199 kills",
            "200-299 kills",
            "300-399 kills",
            "400-499 kills",
            "500+ kills",
        ],
    },
    GameConfig {
        key: "blox_fruit",
        label: "Blox Fruit",
        modes: &["Farm", "Raid", "PvP"],
        ranked_mode: None,
        tiers: &["0-499", "500-999", "1000-1499", "1500-1999", "2000+"],
    },
    GameConfig {
        key: "creature_of_sonaria",
        label: "Creature of Sonaria",
        modes: &["Standard"],
        ranked_mode: None,
        tiers: &["Nouveau", "Intermédiaire", "Expert"],
    },
    GameConfig {
        key: "league_of_legends",
        label: "League of Legends",
        modes: &["Solo/Duo Ranked", "Flex", "ARAM", "TFT"],
        ranked_mode: Some("Solo/Duo Ranked"),
        tiers: &[
            "Fer",
            "Bronze",
            "Argent",
            "Or",
            "Platine",
            "Émeraude",
            "Diamant",
            "Maître",
            "Grand Maître",
            "Challenger",
        ],
    },
    GameConfig {
        key: "valorant",
        label: "Valorant",
        modes: &["Unrated", "Competitive", "Spike Rush", "Swiftplay"],
        ranked_mode: Some("Competitive"),
        tiers: &[
            "Fer",
            "Bronze",
            "Argent",
            "Or",
            "Platine",
            "Diamant",
            "Ascendant",
            "Immortel",
            "Radiant",
        ],
    },
];

/// Gakuran n'a pas de matchmaking dans le cahier des charges (c'est un système
/// de profil/gang à part, futur module dédié) : juste ses salons de base.
pub const GAKURAN_ONLY: (&str, &str) = ("gakuran", "Gakuran");

pub fn find(key: &str) -> Option<&'static GameConfig> {
    GAMES.iter().find(|g| g.key == key)
}

pub fn role_name(label: &str) -> String {
    format!("🎮 {label}")
}

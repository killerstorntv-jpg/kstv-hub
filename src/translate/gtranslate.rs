use anyhow::{anyhow, Result};

pub const FLAG_LANGUAGES: &[(&str, &str, &str)] = &[
    ("🇫🇷", "fr", "French (FR)"),
    ("🇬🇧", "en", "English (EN)"),
    ("🇺🇸", "en", "English (EN)"),
    ("🇪🇸", "es", "Spanish (ES)"),
    ("🇩🇪", "de", "German (DE)"),
    ("🇸🇦", "ar", "Arabic (AR)"),
];

pub fn language_for_flag(emoji: &str) -> Option<(&'static str, &'static str)> {
    FLAG_LANGUAGES
        .iter()
        .find(|(flag, _, _)| *flag == emoji)
        .map(|(_, code, label)| (*code, *label))
}

/// Utilise l'endpoint non-officiel de Google Translate (pas de clé requise).
/// Pas garanti dans la durée : si Google change quelque chose, on basculera
/// sur LibreTranslate ou DeepL (nécessite une clé API dans ce cas).
pub async fn translate(text: &str, target: &str) -> Result<String> {
    let client = reqwest::Client::new();
    let response = client
        .get("https://translate.googleapis.com/translate_a/single")
        .query(&[
            ("client", "gtx"),
            ("sl", "auto"),
            ("tl", target),
            ("dt", "t"),
            ("q", text),
        ])
        .send()
        .await?;

    let data: serde_json::Value = response.json().await?;
    let segments = data[0]
        .as_array()
        .ok_or_else(|| anyhow!("Réponse de traduction inattendue"))?;

    let translated: String = segments.iter().filter_map(|s| s[0].as_str()).collect();
    Ok(translated)
}

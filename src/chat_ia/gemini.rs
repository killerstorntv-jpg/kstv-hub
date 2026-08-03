use anyhow::{anyhow, Result};
use serde_json::json;

pub async fn ask(api_key: &str, prompt: &str) -> Result<String> {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-1.5-flash:generateContent?key={api_key}"
    );

    let body = json!({ "contents": [{ "parts": [{ "text": prompt }] }] });

    let client = reqwest::Client::new();
    let response = client.post(&url).json(&body).send().await?;

    if !response.status().is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(anyhow!("Erreur API Gemini : {text}"));
    }

    let data: serde_json::Value = response.json().await?;
    let text = data["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .unwrap_or("(réponse vide)")
        .to_string();

    Ok(text)
}

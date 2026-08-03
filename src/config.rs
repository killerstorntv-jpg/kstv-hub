use anyhow::{Context, Result};

/// Configuration globale du bot, chargée depuis les variables d'environnement (.env).
#[derive(Debug, Clone)]
pub struct Config {
    pub discord_token: String,
    pub database_url: String,
    /// Nombre maximum de vérifications simultanées (section 1.2 du cahier des charges).
    pub max_concurrent_verifications: u32,
    /// Temps maximum (en minutes) accordé pour la vérification.
    pub verification_timeout_minutes: i64,
    /// Nombre d'essais maximum pour le calcul de vérification.
    pub verification_max_attempts: u32,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            discord_token: std::env::var("DISCORD_TOKEN")
                .context("DISCORD_TOKEN manquant dans le .env")?,
            database_url: std::env::var("DATABASE_URL")
                .context("DATABASE_URL manquant dans le .env")?,
            max_concurrent_verifications: std::env::var("MAX_CONCURRENT_VERIFICATIONS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(30),
            verification_timeout_minutes: std::env::var("VERIFICATION_TIMEOUT_MINUTES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(60),
            verification_max_attempts: std::env::var("VERIFICATION_MAX_ATTEMPTS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(15),
        })
    }
}

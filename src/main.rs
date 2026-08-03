mod avatar;
mod casino;
mod chat_ia;
mod config;
mod contributor;
mod db;
mod dynamic_voice;
mod economy;
mod games;
mod hierarchy;
mod mailbox;
mod moderation;
mod onboarding;
mod royal;
mod setup;
mod tickets;
mod translate;
mod utilities;

use serenity::prelude::*;
use std::sync::Arc;
use tracing::{error, info};

pub struct AppState {
    pub db: sqlx::PgPool,
    pub config: config::Config,
}

impl TypeMapKey for AppState {
    type Value = Arc<AppState>;
}

struct Handler;

async fn get_state(ctx: &Context) -> Arc<AppState> {
    let data = ctx.data.read().await;
    data.get::<AppState>()
        .expect("AppState absent du TypeMap")
        .clone()
}

#[serenity::async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: serenity::model::gateway::Ready) {
        onboarding::start_background_jobs(&ctx).await;
        let state = get_state(&ctx).await;
        let ctx2 = ctx.clone();
        let state2 = state.clone();
        tokio::spawn(async move {
            moderation::start_mute_expiry_worker(ctx2, state2);
        });

        info!("Connecté en tant que {}", ready.user.name);

        for guild in &ready.guilds {
            if let Err(e) = setup::run_guild_setup(&ctx, guild.id).await {
                error!("Erreur setup guilde {}: {e:?}", guild.id);
            }
        }
    }

    async fn guild_member_addition(&self, ctx: Context, member: serenity::model::guild::Member) {
        if let Err(e) = onboarding::start_onboarding(&ctx, &member).await {
            error!("Erreur onboarding pour {}: {e:?}", member.user.name);
        }
    }

    async fn guild_member_update(
        &self,
        ctx: Context,
        old_if_available: Option<serenity::model::guild::Member>,
        new: Option<serenity::model::guild::Member>,
        _event: serenity::model::event::GuildMemberUpdateEvent,
    ) {
        if let Some(new) = new {
            let state = get_state(&ctx).await;
            mailbox::events::on_member_update(old_if_available.as_ref(), &new, &state).await;
            // Met à jour la hiérarchie du staff
            hierarchy::update_hierarchy(&ctx, new.guild_id, &state).await;
        }
    }

    async fn interaction_create(
        &self,
        ctx: Context,
        interaction: serenity::model::application::Interaction,
    ) {
        if let Err(e) = onboarding::handle_interaction(&ctx, &interaction).await {
            error!("Erreur onboarding interaction: {e:?}");
        }
        if let Err(e) = chat_ia::handle_interaction(&ctx, &interaction).await {
            error!("Erreur chat_ia interaction: {e:?}");
        }
        if let Err(e) = avatar::handle_interaction(&ctx, &interaction).await {
            error!("Erreur avatar interaction: {e:?}");
        }
        if let Err(e) = mailbox::handle_interaction(&ctx, &interaction).await {
            error!("Erreur mailbox interaction: {e:?}");
        }
        if let Err(e) = dynamic_voice::handle_interaction(&ctx, &interaction).await {
            error!("Erreur dynamic_voice interaction: {e:?}");
        }
        if let Err(e) = economy::handle_interaction(&ctx, &interaction).await {
            error!("Erreur economy interaction: {e:?}");
        }
        if let Err(e) = casino::handle_interaction(&ctx, &interaction).await {
            error!("Erreur casino interaction: {e:?}");
        }
        if let Err(e) = tickets::handle_interaction(&ctx, &interaction).await {
            error!("Erreur tickets interaction: {e:?}");
        }
        if let Err(e) = contributor::handle_interaction(&ctx, &interaction).await {
            error!("Erreur contributor interaction: {e:?}");
        }
        if let Err(e) = games::matchmaking::handle_interaction(&ctx, &interaction).await {
            error!("Erreur matchmaking interaction: {e:?}");
        }
        if let Err(e) = utilities::fils::handle_interaction(&ctx, &interaction).await {
            error!("Erreur fils interaction: {e:?}");
        }

        if let serenity::model::application::Interaction::Command(command) = &interaction {
            let state = get_state(&ctx).await;
            if let Err(e) = royal::handle_command(&ctx, command, &state).await {
                error!("Erreur royal: {e:?}");
            }
            if let Err(e) = moderation::handle_command(&ctx, command, &state).await {
                error!("Erreur modération: {e:?}");
            }
            if let Err(e) = contributor::handle_command(&ctx, command).await {
                error!("Erreur commande /{}: {e:?}", command.data.name);
            }
            if let Err(e) = utilities::handle_command(&ctx, command).await {
                error!("Erreur commande /{}: {e:?}", command.data.name);
            }
        }
    }

    async fn message(&self, ctx: Context, msg: serenity::model::channel::Message) {
        if let Err(e) = onboarding::handle_message(&ctx, &msg).await {
            error!("Erreur onboarding message: {e:?}");
        }
        if let Err(e) = chat_ia::handle_message(&ctx, &msg).await {
            error!("Erreur chat_ia message: {e:?}");
        }
        if let Err(e) = avatar::handle_message(&ctx, &msg).await {
            error!("Erreur avatar message: {e:?}");
        }
        utilities::fils::on_message(&ctx, &msg).await;
        utilities::commandes_cleanup::on_message(&ctx, &msg).await;

        let state = get_state(&ctx).await;
        mailbox::events::on_message(&ctx, &msg, &state).await;
    }

    async fn thread_create(&self, ctx: Context, thread: serenity::model::channel::GuildChannel) {
        utilities::fils::on_thread_create(&ctx, &thread).await;
    }

    async fn message_update(
        &self,
        ctx: Context,
        _old: Option<serenity::model::channel::Message>,
        _new: Option<serenity::model::channel::Message>,
        event: serenity::model::event::MessageUpdateEvent,
    ) {
        let state = get_state(&ctx).await;
        mailbox::events::on_message_update(&ctx, &event, &state).await;
    }

    async fn message_delete(
        &self,
        ctx: Context,
        channel_id: serenity::model::id::ChannelId,
        deleted_message_id: serenity::model::id::MessageId,
        _guild_id: Option<serenity::model::id::GuildId>,
    ) {
        let state = get_state(&ctx).await;
        mailbox::events::on_message_delete(&ctx, channel_id, deleted_message_id, &state).await;
    }

    async fn reaction_add(&self, ctx: Context, reaction: serenity::model::channel::Reaction) {
        if let Err(e) = translate::handle_reaction(&ctx, &reaction).await {
            error!("Erreur traduction par réaction: {e:?}");
        }
        let state = get_state(&ctx).await;
        mailbox::events::on_reaction(&ctx, &reaction, &state).await;
    }

    async fn voice_state_update(
        &self,
        ctx: Context,
        old: Option<serenity::model::voice::VoiceState>,
        new: serenity::model::voice::VoiceState,
    ) {
        let state = get_state(&ctx).await;
        mailbox::events::on_voice_state_update(old.as_ref(), &new, &state).await;
        dynamic_voice::handle_voice_state_update(&ctx, old.as_ref(), &new, &state).await;
        utilities::attente_abus::handle_voice_state_update(&ctx, old.as_ref(), &new).await;
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let config = config::Config::from_env()?;

    info!("Connexion à la base de données...");
    let db = db::connect(&config.database_url).await?;
    db::run_migrations(&db).await?;

    let intents = GatewayIntents::GUILDS
        | GatewayIntents::GUILD_MEMBERS
        | GatewayIntents::GUILD_MESSAGES
        | GatewayIntents::GUILD_MESSAGE_REACTIONS
        | GatewayIntents::GUILD_VOICE_STATES
        | GatewayIntents::MESSAGE_CONTENT
        | GatewayIntents::DIRECT_MESSAGES;

    let mut client = Client::builder(&config.discord_token, intents)
        .event_handler(Handler)
        .await?;

    let state = Arc::new(AppState { db, config });
    {
        let mut data = client.data.write().await;
        data.insert::<AppState>(state);
    }

    info!("Démarrage du bot KSTV Hub...");
    if let Err(e) = client.start().await {
        error!("Erreur client Discord: {e:?}");
    }

    Ok(())
}
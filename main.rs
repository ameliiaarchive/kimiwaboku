
mod api;
mod auth;
mod config;
mod db;
mod errors;
mod middleware;
mod models;
mod state;

use std::{
    error::Error,
    path::PathBuf,
};

use axum::{
    Router,
    extract::State,
    http::StatusCode,
    routing::get,
};

use teloxide::prelude::*;
use teloxide::types::{
    InlineKeyboardButton,
    InlineKeyboardMarkup,
    WebAppInfo,
};

use tower_http::services::{
    ServeDir,
    ServeFile,
};

use tracing_subscriber::{
    EnvFilter,
    fmt,
};

use crate::{
    config::Config,
    state::AppState,
};


// =====================================================
// HEALTH CHECK
// =====================================================

async fn health(
    State(state): State<AppState>,
) -> Result<&'static str, (StatusCode, &'static str)> {
    match sqlx::query("SELECT 1")
        .execute(&state.db_pool)
        .await
    {
        Ok(_) => Ok("us backend is running! PostgreSQL connected!"),

        Err(error) => {
            tracing::error!(
                error = %error,
                "Database health check failed"
            );

            Err((
                StatusCode::SERVICE_UNAVAILABLE,
                "Database connection error",
            ))
        }
    }
}


// =====================================================
// FRONTEND DIRECTORY
// =====================================================

fn frontend_directory() -> PathBuf {
    std::env::var_os("FRONTEND_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("frontend"))
}


// =====================================================
// TELEGRAM BOT
// =====================================================

async fn run_bot(
    bot: Bot,
    web_app_url: String,
    allowed_users: Vec<u64>,
) {
    tracing::info!("us Telegram bot is running!");

    let result = teloxide::repl(
        bot,
        move |bot: Bot, msg: Message| {
            let allowed_users = allowed_users.clone();
            let web_app_url = web_app_url.clone();

            async move {
                if let Some(text) = msg.text() {
                    let is_start = text == "/start"
                        || text.starts_with("/start ")
                        || text.starts_with("/start@");

                    if !is_start {
                        return Ok(());
                    }

                    let Some(user) = msg.from.as_ref() else {
                        return Ok(());
                    };

                    let telegram_id = user.id.0;

                    if !allowed_users.contains(&telegram_id) {
                        bot.send_message(
                            msg.chat.id,
                            "Access denied.",
                        )
                        .await?;

                        return Ok(());
                    }

                    let parsed_url = match web_app_url.parse() {
                        Ok(url) => url,

                        Err(error) => {
                            tracing::error!(
                                error = %error,
                                "Invalid Telegram Web App URL"
                            );

                            bot.send_message(
                                msg.chat.id,
                                "The application is temporarily unavailable.",
                            )
                            .await?;

                            return Ok(());
                        }
                    };

                    let keyboard = InlineKeyboardMarkup::new(
                        vec![
                            vec![
                                InlineKeyboardButton::web_app(
                                    "Open us",
                                    WebAppInfo {
                                        url: parsed_url,
                                    },
                                ),
                            ],
                        ],
                    );

                    bot.send_message(msg.chat.id, "<3")
                        .reply_markup(keyboard)
                        .await?;
                }

                Ok(())
            }
        },
    )
    .await;

    tracing::error!(
        "Telegram bot polling stopped: {:?}",
        result
    );
}


// =====================================================
// SHUTDOWN
// =====================================================

async fn shutdown_signal() {
    match tokio::signal::ctrl_c().await {
        Ok(()) => {
            tracing::info!("Shutdown signal received");
        }

        Err(error) => {
            tracing::error!(
                error = %error,
                "Failed to listen for shutdown signal"
            );
        }
    }
}


// =====================================================
// MAIN
// =====================================================

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // ---------------------------------
    // Logging
    // ---------------------------------

    fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    tracing::info!("Starting us...");


    // ---------------------------------
    // Configuration
    // ---------------------------------

    let config = Config::from_env()?;

    if config.bot_token.trim().is_empty() {
        return Err("BOT_TOKEN cannot be empty".into());
    }

    if config.web_app_url.trim().is_empty() {
        return Err("WEB_APP_URL cannot be empty".into());
    }

    if config.allowed_telegram_ids.is_empty() {
        tracing::warn!(
            "No Telegram users are configured in ALLOWED_TELEGRAM_IDS"
        );
    }


    // ---------------------------------
    // Database
    // ---------------------------------

    let db_pool = db::create_pool(
        &config.database_url,
    )
    .await?;

    sqlx::query("SELECT 1")
        .execute(&db_pool)
        .await?;

    tracing::info!("PostgreSQL connected");


    // ---------------------------------
    // Application state
    // ---------------------------------

    let app_state = AppState {
        db_pool: db_pool.clone(),
        config: config.clone(),
    };


    // ---------------------------------
    // Configuration information
    // ---------------------------------

    let fingerprint = auth::token_fingerprint(
        &config.bot_token,
    );

    tracing::info!(
        allowed_users = config.allowed_telegram_ids.len(),
        token_fp = %fingerprint.chars().take(12).collect::<String>(),
        "Configuration loaded"
    );


    // ---------------------------------
    // Telegram bot
    // ---------------------------------

    let bot = Bot::new(
        config.bot_token.clone(),
    );

    let bot_web_app_url = config.web_app_url.clone();

    let bot_allowed_users =
        config.allowed_telegram_ids.clone();

    tokio::spawn(async move {
        run_bot(
            bot,
            bot_web_app_url,
            bot_allowed_users,
        )
        .await;
    });


    // ---------------------------------
    // Frontend
    // ---------------------------------

    let frontend_dir = frontend_directory();

    let index_file = frontend_dir.join("index.html");

    if !frontend_dir.exists() {
        return Err(
            format!(
                "Frontend directory does not exist: {}",
                frontend_dir.display()
            )
            .into(),
        );
    }

    if !index_file.exists() {
        return Err(
            format!(
                "Frontend index.html does not exist: {}",
                index_file.display()
            )
            .into(),
        );
    }

    tracing::info!(
        frontend = %frontend_dir.display(),
        "Frontend directory loaded"
    );

    let static_service = ServeDir::new(&frontend_dir)
        .not_found_service(
            ServeFile::new(index_file),
        );


    // ---------------------------------
    // API + Frontend router
    // ---------------------------------

    let app = Router::new()
        .route("/health", get(health))
        .nest(
            "/api/v1",
            api::routes::router(),
        )
        .fallback_service(static_service)
        .with_state(app_state);


    // ---------------------------------
    // HTTP server
    // ---------------------------------

    let address = format!(
        "{}:{}",
        config.host,
        config.port
    );

    let listener = tokio::net::TcpListener::bind(
        &address,
    )
    .await?;

    tracing::info!(
        address = %address,
        "us backend is running"
    );


    // ---------------------------------
    // Start server
    // ---------------------------------

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("us backend stopped");

    Ok(())
}

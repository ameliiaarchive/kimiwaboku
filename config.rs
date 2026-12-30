use std::{collections::HashSet, env, error::Error};

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub bot_token: String,
    pub allowed_telegram_ids: HashSet<u64>,
    pub web_app_url: String,
    pub host: String,
    pub port: u16,
}

impl Config {
    pub fn from_env() -> Result<Self, Box<dyn Error>> {
        dotenvy::dotenv().ok();

        let database_url = env::var("DATABASE_URL")?;
        let bot_token = env::var("TELOXIDE_TOKEN")?;
        let web_app_url = env::var("WEB_APP_URL")?;
        let host = env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let port: u16 = env::var("PORT")
            .unwrap_or_else(|_| "3000".to_string())
            .parse()?;

        let allowed_telegram_ids = parse_allowed_users()?;

        Ok(Self {
            database_url,
            bot_token,
            allowed_telegram_ids,
            web_app_url,
            host,
            port,
        })
    }
}

fn parse_allowed_users() -> Result<HashSet<u64>, Box<dyn Error>> {
    let ids = env::var("ALLOWED_TELEGRAM_IDS")?;
    let mut users = HashSet::new();

    for (index, id) in ids.split(',').enumerate() {
        let cleaned = id.trim();
        let user_id = cleaned
            .parse::<u64>()
            .map_err(|_| format!("Invalid Telegram ID at position {}", index + 1))?;
        users.insert(user_id);
    }

    if users.len() != 2 {
        return Err("Exactly two unique Telegram IDs are required.".into());
    }

    Ok(users)
}

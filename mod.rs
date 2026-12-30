
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;


// =====================================
// AUTH
// =====================================

#[derive(Debug, Deserialize)]
pub struct AuthTelegramRequest {
    pub init_data: String,
}

#[derive(Debug, Serialize)]
pub struct AuthTelegramResponse {
    pub user: User,
}


// =====================================
// USER
// =====================================

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct User {
    pub id: i64,
    pub telegram_id: i64,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub photo_file_id: Option<String>,
    pub created_at: DateTime<Utc>,
}


// =====================================
// EMOTIONS
// =====================================

#[derive(Debug, Deserialize)]
pub struct CreateEmotionRequest {
    pub love: i16,
    pub thoughts: i16,
    pub miss: i16,
    pub meet: i16,
    pub happiness: i16,
}

#[derive(Debug, Serialize, FromRow)]
pub struct EmotionEntry {
    pub id: i64,
    pub user_id: i64,
    pub love: i16,
    pub thoughts: i16,
    pub miss: i16,
    pub meet: i16,
    pub happiness: i16,
    pub created_at: DateTime<Utc>,
}


// =====================================
// LINE
// =====================================

#[derive(Debug, Deserialize)]
pub struct MarketQuery {
    pub indicator: Option<String>,
    pub period: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct MarketPoint {
    pub timestamp: DateTime<Utc>,
    pub value: i16,
}

#[derive(Debug, Serialize)]
pub struct MarketResponse {
    pub indicator: String,
    pub period: String,
    pub mine: Vec<MarketPoint>,
    pub partner: Vec<MarketPoint>,
}


// =====================================
// COMMENTS
// =====================================

#[derive(Debug, Serialize, FromRow)]
pub struct Comment {
    pub id: i64,
    pub user_id: i64,
    pub content: String,
    pub created_at: DateTime<Utc>,
}


// =====================================
// NOTES
// =====================================

#[derive(Debug, Deserialize)]
pub struct CreateTextRequest {
    pub content: String,
    pub visibility: Option<bool>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PersonalNote {
    pub id: i64,
    pub user_id: i64,
    pub visibility: bool,
    pub content: String,
    pub created_at: DateTime<Utc>,
}


// =====================================
// SETTINGS
// =====================================

#[derive(Debug, Serialize, FromRow)]
pub struct UserSettings {
    pub id: i64,
    pub user_id: i64,
    pub theme: String,
    pub language: String,
    pub timezone: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSettingsRequest {
    pub theme: Option<String>,
    pub language: Option<String>,
    pub timezone: Option<String>,
}

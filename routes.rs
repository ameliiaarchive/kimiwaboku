
use axum::{
    extract::{Query, State},
    routing::{get, post},
    Json, Router,
};

use chrono::{DateTime, Duration, Utc};

use crate::{
    auth::verify_init_data,
    errors::AppError,
    middleware::auth::{upsert_user_and_settings, AuthenticatedUser},
    models::{
        AuthTelegramRequest,
        AuthTelegramResponse,
        Comment,
        CreateEmotionRequest,
        CreateTextRequest,
        EmotionEntry,
        MarketQuery,
        MarketPoint,
        MarketResponse,
        PersonalNote,
        UpdateSettingsRequest,
        User,
        UserSettings,
    },
    state::AppState,
};

const INIT_DATA_MAX_AGE_SECS: i64 = 86_400;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/telegram", post(auth_telegram))
        .route("/users/me", get(get_me))
        .route("/users/partner", get(get_partner))
        .route("/emotions", post(create_emotion))
        .route("/emotions/history", get(emotions_history))
        .route("/line", get(get_line))
        .route("/comments", get(list_comments).post(create_comment))
        .route("/notes", get(list_notes).post(create_note))
        .route("/settings", get(get_settings).patch(update_settings))
}


// =====================================================
// COUPLE HELPERS
// =====================================================

async fn get_couple_id(
    state: &AppState,
    user_id: i64,
) -> Result<i64, AppError> {
    let couple_id = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT couple_id
        FROM couple_members
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(&state.db_pool)
    .await?
    .ok_or_else(|| {
        AppError::NotFound("You are not connected to a couple".to_string())
    })?;

    Ok(couple_id)
}


async fn get_partner_id(
    state: &AppState,
    couple_id: i64,
    user_id: i64,
) -> Result<i64, AppError> {
    let partner_id = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT user_id
        FROM couple_members
        WHERE couple_id = $1
          AND user_id <> $2
        LIMIT 1
        "#,
    )
    .bind(couple_id)
    .bind(user_id)
    .fetch_optional(&state.db_pool)
    .await?
    .ok_or_else(|| {
        AppError::NotFound("Partner not found".to_string())
    })?;

    Ok(partner_id)
}


// =====================================================
// AUTHENTICATION
// =====================================================

async fn auth_telegram(
    State(state): State<AppState>,
    Json(payload): Json<AuthTelegramRequest>,
) -> Result<Json<AuthTelegramResponse>, AppError> {
    let tg_user = verify_init_data(
        &payload.init_data,
        &state.config.bot_token,
        INIT_DATA_MAX_AGE_SECS,
    )?;

    let tg_id = u64::try_from(tg_user.id)
        .map_err(|_| {
            AppError::Forbidden("Invalid Telegram user ID".to_string())
        })?;

    if !state.config.allowed_telegram_ids.contains(&tg_id) {
        return Err(AppError::Forbidden(
            "Telegram user is not allowed".to_string(),
        ));
    }

    let user = upsert_user_and_settings(
        &state.db_pool,
        &tg_user,
    )
    .await?;

    Ok(Json(AuthTelegramResponse { user }))
}


// =====================================================
// USERS
// =====================================================

async fn get_me(
    auth: AuthenticatedUser,
) -> Result<Json<User>, AppError> {
    Ok(Json(auth.user))
}


async fn get_partner(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<User>, AppError> {
    let couple_id = get_couple_id(
        &state,
        auth.user.id,
    )
    .await?;

    let partner_id = get_partner_id(
        &state,
        couple_id,
        auth.user.id,
    )
    .await?;

    let partner = sqlx::query_as::<_, User>(
        r#"
        SELECT
            id,
            telegram_id,
            username,
            first_name,
            photo_file_id,
            created_at
        FROM users
        WHERE id = $1
        "#,
    )
    .bind(partner_id)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(partner))
}


// =====================================================
// EMOTIONS
// =====================================================

fn validate_score(
    name: &str,
    value: i16,
) -> Result<(), AppError> {
    if !(1..=10).contains(&value) {
        return Err(AppError::BadRequest(
            format!("{name} must be between 1 and 10"),
        ));
    }

    Ok(())
}


async fn create_emotion(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateEmotionRequest>,
) -> Result<Json<EmotionEntry>, AppError> {
    validate_score("love", payload.love)?;
    validate_score("thoughts", payload.thoughts)?;
    validate_score("miss", payload.miss)?;
    validate_score("meet", payload.meet)?;
    validate_score("happiness", payload.happiness)?;

    let couple_id = get_couple_id(
        &state,
        auth.user.id,
    )
    .await?;

    let entry = sqlx::query_as::<_, EmotionEntry>(
        r#"
        INSERT INTO emotional_entries (
            couple_id,
            user_id,
            love,
            thoughts,
            miss,
            meet,
            happiness
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING
            id,
            user_id,
            love,
            thoughts,
            miss,
            meet,
            happiness,
            created_at
        "#,
    )
    .bind(couple_id)
    .bind(auth.user.id)
    .bind(payload.love)
    .bind(payload.thoughts)
    .bind(payload.miss)
    .bind(payload.meet)
    .bind(payload.happiness)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(entry))
}


async fn emotions_history(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<EmotionEntry>>, AppError> {
    let couple_id = get_couple_id(
        &state,
        auth.user.id,
    )
    .await?;

    let entries = sqlx::query_as::<_, EmotionEntry>(
        r#"
        SELECT
            id,
            user_id,
            love,
            thoughts,
            miss,
            meet,
            happiness,
            created_at
        FROM emotional_entries
        WHERE couple_id = $1
          AND user_id = $2
        ORDER BY created_at DESC
        LIMIT 100
        "#,
    )
    .bind(couple_id)
    .bind(auth.user.id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(entries))
}


// =====================================================
// LINE INDICATOR
// =====================================================

fn normalize_indicator(
    raw: Option<String>,
) -> Result<(&'static str, &'static str), AppError> {
    let value = raw
        .unwrap_or_else(|| "LOVE".to_string())
        .to_uppercase();

    match value.as_str() {
        "LOVE" => Ok(("LOVE", "love")),
        "THOUGHTS" => Ok(("THOUGHTS", "thoughts")),
        "MISS" => Ok(("MISS", "miss")),
        "MEET" => Ok(("MEET", "meet")),
        "HAPPINESS" => Ok(("HAPPINESS", "happiness")),

        _ => Err(AppError::BadRequest(
            "Unsupported indicator".to_string(),
        )),
    }
}


// =====================================================
// LINE PERIOD
// =====================================================

fn period_start(
    raw: Option<String>,
) -> Result<(String, Option<DateTime<Utc>>), AppError> {
    let period = raw
        .unwrap_or_else(|| "1D".to_string())
        .to_uppercase();

    let now = Utc::now();

    let start = match period.as_str() {
        "1D" => Some(now - Duration::hours(24)),
        "1W" => Some(now - Duration::days(7)),
        "1M" => Some(now - Duration::days(30)),
        "6M" => Some(now - Duration::days(180)),
        "ALL" => None,

        _ => {
            return Err(AppError::BadRequest(
                "Unsupported period".to_string(),
            ));
        }
    };

    Ok((period, start))
}


// =====================================================
// LINE SERIES
// =====================================================

async fn fetch_series(
    state: &AppState,
    couple_id: i64,
    user_id: i64,
    column: &str,
    start: Option<DateTime<Utc>>,
) -> Result<Vec<MarketPoint>, AppError> {
    // Only allow predefined database columns.
    // Never use arbitrary user input in SQL identifiers.

    let allowed_column = match column {
        "love" => "love",
        "thoughts" => "thoughts",
        "miss" => "miss",
        "meet" => "meet",
        "happiness" => "happiness",

        _ => {
            return Err(AppError::BadRequest(
                "Unsupported indicator".to_string(),
            ));
        }
    };

    let sql = if start.is_some() {
        format!(
            r#"
            SELECT
                created_at AS timestamp,
                {allowed_column} AS value
            FROM emotional_entries
            WHERE couple_id = $1
              AND user_id = $2
              AND created_at >= $3
            ORDER BY created_at ASC
            "#
        )
    } else {
        format!(
            r#"
            SELECT
                created_at AS timestamp,
                {allowed_column} AS value
            FROM emotional_entries
            WHERE couple_id = $1
              AND user_id = $2
            ORDER BY created_at ASC
            "#
        )
    };

    let rows: Vec<(DateTime<Utc>, i16)> =
        if let Some(since) = start {
            sqlx::query_as(&sql)
                .bind(couple_id)
                .bind(user_id)
                .bind(since)
                .fetch_all(&state.db_pool)
                .await?
        } else {
            sqlx::query_as(&sql)
                .bind(couple_id)
                .bind(user_id)
                .fetch_all(&state.db_pool)
                .await?
        };

    Ok(
        rows.into_iter()
            .map(|(timestamp, value)| {
                MarketPoint {
                    timestamp,
                    value,
                }
            })
            .collect()
    )
}


// =====================================================
// GET LINE
// =====================================================

async fn get_line(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Query(query): Query<MarketQuery>,
) -> Result<Json<MarketResponse>, AppError> {
    let (indicator, column) =
        normalize_indicator(query.indicator)?;

    let (period, start) =
        period_start(query.period)?;

    let couple_id = get_couple_id(
        &state,
        auth.user.id,
    )
    .await?;

    let partner_id = get_partner_id(
        &state,
        couple_id,
        auth.user.id,
    )
    .await?;

    let mine = fetch_series(
        &state,
        couple_id,
        auth.user.id,
        column,
        start,
    )
    .await?;

    let partner = fetch_series(
        &state,
        couple_id,
        partner_id,
        column,
        start,
    )
    .await?;

    Ok(Json(MarketResponse {
        indicator: indicator.to_string(),
        period,
        mine,
        partner,
    }))
}


// =====================================================
// COMMENTS
// =====================================================

async fn list_comments(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<Comment>>, AppError> {
    let couple_id = get_couple_id(
        &state,
        auth.user.id,
    )
    .await?;

    let rows = sqlx::query_as::<_, Comment>(
        r#"
        SELECT
            id,
            user_id,
            content,
            created_at
        FROM comments
        WHERE couple_id = $1
        ORDER BY created_at DESC
        LIMIT 100
        "#,
    )
    .bind(couple_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(rows))
}


async fn create_comment(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateTextRequest>,
) -> Result<Json<Comment>, AppError> {
    let content = payload.content.trim();

    if content.is_empty() {
        return Err(AppError::BadRequest(
            "Comment cannot be empty".to_string(),
        ));
    }

    if content.len() > 2000 {
        return Err(AppError::BadRequest(
            "Comment is too long".to_string(),
        ));
    }

    let couple_id = get_couple_id(
        &state,
        auth.user.id,
    )
    .await?;

    let row = sqlx::query_as::<_, Comment>(
        r#"
        INSERT INTO comments (
            couple_id,
            user_id,
            content
        )
        VALUES ($1, $2, $3)
        RETURNING
            id,
            user_id,
            content,
            created_at
        "#,
    )
    .bind(couple_id)
    .bind(auth.user.id)
    .bind(content)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(row))
}


// =====================================================
// PERSONAL NOTES
// =====================================================

async fn list_notes(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<PersonalNote>>, AppError> {
    let couple_id = get_couple_id(
        &state,
        auth.user.id,
    )
    .await?;

    let rows = sqlx::query_as::<_, PersonalNote>(
        r#"
        SELECT
            id,
            user_id,
            visibility,
            content,
            created_at
        FROM personal_notes
        WHERE couple_id = $1
          AND (
              user_id = $2
              OR visibility = TRUE
          )
        ORDER BY created_at DESC
        LIMIT 100
        "#,
    )
    .bind(couple_id)
    .bind(auth.user.id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(rows))
}


async fn create_note(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateTextRequest>,
) -> Result<Json<PersonalNote>, AppError> {
    let content = payload.content.trim();

    if content.is_empty() {
        return Err(AppError::BadRequest(
            "Note cannot be empty".to_string(),
        ));
    }

    if content.len() > 10_000 {
        return Err(AppError::BadRequest(
            "Note is too long".to_string(),
        ));
    }

    let visibility = payload.visibility.unwrap_or(false);

    let couple_id = get_couple_id(
        &state,
        auth.user.id,
    )
    .await?;

    let row = sqlx::query_as::<_, PersonalNote>(
        r#"
        INSERT INTO personal_notes (
            couple_id,
            user_id,
            visibility,
            content
        )
        VALUES ($1, $2, $3, $4)
        RETURNING
            id,
            user_id,
            visibility,
            content,
            created_at
        "#,
    )
    .bind(couple_id)
    .bind(auth.user.id)
    .bind(visibility)
    .bind(content)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(row))
}


// =====================================================
// SETTINGS
// =====================================================

async fn get_settings(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<UserSettings>, AppError> {
    let settings = sqlx::query_as::<_, UserSettings>(
        r#"
        SELECT
            id,
            user_id,
            theme,
            language,
            timezone
        FROM user_settings
        WHERE user_id = $1
        "#,
    )
    .bind(auth.user.id)
    .fetch_optional(&state.db_pool)
    .await?
    .ok_or_else(|| {
        AppError::NotFound("Settings not found".to_string())
    })?;

    Ok(Json(settings))
}


async fn update_settings(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<UpdateSettingsRequest>,
) -> Result<Json<UserSettings>, AppError> {
    let updated = sqlx::query_as::<_, UserSettings>(
        r#"
        UPDATE user_settings
        SET
            theme = COALESCE($2, theme),
            language = COALESCE($3, language),
            timezone = COALESCE($4, timezone)
        WHERE user_id = $1
        RETURNING
            id,
            user_id,
            theme,
            language,
            timezone
        "#,
    )
    .bind(auth.user.id)
    .bind(payload.theme)
    .bind(payload.language)
    .bind(payload.timezone)
    .fetch_optional(&state.db_pool)
    .await?
    .ok_or_else(|| {
        AppError::NotFound("Settings not found".to_string())
    })?;

    Ok(Json(updated))
}

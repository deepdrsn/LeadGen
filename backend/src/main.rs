mod api;
mod auth;
mod db;
mod hunt;
mod matching;
mod models;
mod scraper;

use axum::http::{header, HeaderValue, Method};
use tower_http::cors::{Any, CorsLayer};

/// Checks each registered account's configured interval and enabled source list.
/// Only sources allowed for automated access are passed to the scraper.
async fn auto_discovery_loop(users_db: db::Db) {
    use std::time::Duration;
    tracing::info!("auto-discovery worker started");
    loop {
        let usernames = match users_db.list_users() {
            Ok(usernames) => usernames,
            Err(error) => {
                tracing::error!("auto-discovery could not list accounts: {error}");
                tokio::time::sleep(Duration::from_secs(30)).await;
                continue;
            }
        };
        for username in usernames {
            let user_db = db::user_db_for(&username);
            if !user_db.auto_pull_enabled() {
                continue;
            }
            let interval = user_db.auto_pull_interval_mins().max(10);
            let now = chrono::Utc::now().naive_utc();
            if !auto_pull_is_due(user_db.get_last_auto_pull().as_deref(), now, interval) {
                continue;
            }
            let configured_sources = user_db.get_setting("sources");
            let sources = scraper::configured_automated_sources(configured_sources.as_deref());
            let keywords = user_db.get_keywords();
            if sources.is_empty() {
                tracing::info!(
                    "auto-discovery skipped for {username}: no automated sources enabled"
                );
                continue;
            }
            if keywords.is_empty() {
                tracing::warn!("auto-discovery skipped for {username}: no keywords configured");
                continue;
            }
            tracing::info!(
                "auto-discovery pull starting for {username} (every {}m, sources: {})",
                interval,
                sources.join(",")
            );
            let result = scraper::run_scrape(user_db.clone(), &sources, &keywords, 100).await;
            if let Err(error) =
                user_db.set_last_auto_pull(&chrono::Utc::now().naive_utc().to_string())
            {
                tracing::error!("auto-discovery could not save last pull for {username}: {error}");
            }
            tracing::info!(
                "auto-discovery done for {username}: inserted={} errors={}",
                result.inserted,
                result.errors.len()
            );
        }
        tokio::time::sleep(Duration::from_secs(30)).await;
    }
}

fn auto_pull_is_due(
    last_pull: Option<&str>,
    now: chrono::NaiveDateTime,
    interval_mins: u64,
) -> bool {
    let Some(last_pull) = last_pull else {
        return true;
    };
    let last_pull = chrono::DateTime::parse_from_rfc3339(last_pull)
        .map(|date| date.naive_utc())
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(last_pull, "%Y-%m-%d %H:%M:%S%.f"))
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(last_pull, "%Y-%m-%d %H:%M:%S"));
    let Ok(last_pull) = last_pull else {
        return true;
    };
    let interval_mins = interval_mins.max(10).min(i64::MAX as u64) as i64;
    now.signed_duration_since(last_pull) >= chrono::Duration::minutes(interval_mins)
}

#[cfg(test)]
mod tests {
    use super::auto_pull_is_due;
    use chrono::{NaiveDate, NaiveDateTime};

    fn at(hour: u32, minute: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 5, 1)
            .unwrap()
            .and_hms_opt(hour, minute, 0)
            .unwrap()
    }

    #[test]
    fn auto_discovery_respects_interval_and_first_run() {
        assert!(auto_pull_is_due(None, at(12, 0), 30));
        assert!(!auto_pull_is_due(
            Some("2026-05-01 11:31:00"),
            at(12, 0),
            30
        ));
        assert!(auto_pull_is_due(Some("2026-05-01 11:30:00"), at(12, 0), 30));
        assert!(!auto_pull_is_due(
            Some("2026-05-01 11:55:00"),
            at(12, 0),
            10
        ));
        assert!(auto_pull_is_due(Some("not a timestamp"), at(12, 0), 10));
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "leadgen=info,axum=info".into()),
        )
        .init();

    let db_path = std::env::var("DATABASE_PATH").unwrap_or_else(|_| "leadgen.db".into());

    // Per-user data files live alongside the account registry database so they
    // are covered by the same volume/persistence.
    let user_dir = std::path::Path::new(&db_path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".to_string());
    db::set_user_data_dir(&user_dir);

    // Render injects PORT; local dev can set BIND or fall back to 8080.
    let bind = std::env::var("BIND").unwrap_or_else(|_| {
        std::env::var("PORT")
            .map(|p| format!("0.0.0.0:{p}"))
            .unwrap_or_else(|_| "0.0.0.0:8080".into())
    });

    let db = db::Db::new(&db_path).expect("failed to open database");
    db.ensure_auth_rate_limits_schema()
        .expect("failed to initialize authentication rate limits");
    db.migrate_user_data_files()
        .expect("failed to migrate per-user database filenames");

    if let Ok(configured_admin) = std::env::var("LEADGEN_ADMIN_USER") {
        let configured_admin = configured_admin.trim();
        if !configured_admin.is_empty() {
            match db
                .promote_configured_admin_if_none(configured_admin)
                .expect("failed to check configured administrator")
            {
                db::AdminBootstrapOutcome::Promoted => {
                    tracing::info!("configured administrator account was enabled");
                }
                db::AdminBootstrapOutcome::UserNotFound => {
                    tracing::warn!("LEADGEN_ADMIN_USER did not match an existing account");
                }
                db::AdminBootstrapOutcome::AlreadyConfigured => {}
            }
        }
    }

    // Kick off the scheduled auto-discovery worker with a cloned handle.
    tokio::spawn(auto_discovery_loop(db.clone()));

    // In production, restrict CORS to the frontend origin(s) via CORS_ORIGIN
    // (comma-separated). Defaults to allowing any origin for local dev.
    let cors = match std::env::var("CORS_ORIGIN") {
        Ok(value) if !value.trim().is_empty() => {
            let origins: Vec<HeaderValue> = value
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .filter_map(|s| HeaderValue::from_str(&s).ok())
                .collect();
            CorsLayer::new()
                .allow_origin(origins)
                .allow_methods([
                    Method::GET,
                    Method::POST,
                    Method::PUT,
                    Method::PATCH,
                    Method::DELETE,
                    Method::OPTIONS,
                ])
                .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
        }
        _ => CorsLayer::new()
            .allow_origin(Any)
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::PATCH,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION]),
    };

    let app = api::router(db)
        .layer(cors)
        .layer(tower_http::trace::TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(&bind).await.unwrap();
    tracing::info!("leadgen backend listening on {}", bind);
    axum::serve(listener, app).await.unwrap();
}

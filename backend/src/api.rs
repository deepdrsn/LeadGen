use crate::auth;
use crate::db::Db;
use crate::hunt;
use crate::models::*;
use crate::scraper;
use axum::extract::{Extension, Multipart, Path, Query, Request, State};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use serde::Deserialize;

const MAX_RESUME_BYTES: usize = 10 * 1024 * 1024;
const MAX_RESUME_MULTIPART_OVERHEAD: usize = 64 * 1024;

/// Build the application router. `db` is the central account registry (users
/// table). Each authenticated request is routed to its own isolated per-user
/// data database via the auth middleware, which injects that user's `Db` as a
/// request `Extension` for the protected handlers.
pub fn router(db: Db) -> Router {
    // Public routes: health check, account registration, login, status, logout, recovery.
    let public = Router::new()
        .route("/health", get(health))
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/auth/logout", post(logout))
        .route("/auth/status", get(auth_status))
        .route("/auth/recover-password", post(recover_password));

    // Everything else requires a valid bearer token.
    let protected = Router::new()
        .route("/auth/refresh", post(refresh_session))
        .route("/auth/change-password", post(change_password))
        .route("/auth/recovery-key", post(create_recovery_key))
        .route("/stats", get(stats))
        .route("/leads", get(list_leads).post(add_lead))
        .route("/leads/import", post(import_lead_url))
        .route("/leads/rescore", post(rescore_leads))
        .route("/leads/queue", get(lead_queue))
        .route("/leads/freshness", get(list_opportunity_freshness))
        .route(
            "/leads/:id",
            get(get_lead).put(update_lead).delete(remove_lead),
        )
        .route("/leads/:id/status", patch(update_status))
        .route("/leads/:id/notes", patch(update_notes))
        .route("/leads/:id/freshness", put(update_opportunity_freshness))
        .route("/leads/:id/outreach", get(lead_outreach))
        .route("/leads/:id/apply", get(lead_apply_kit))
        .route("/leads/:id/match", get(lead_match))
        .route("/leads/:id/skill-gap", get(lead_skill_gap))
        .route("/skill-gap/summary", get(skill_gap_summary))
        .route("/recommendations/evaluate", get(evaluate_recommendations))
        .route(
            "/leads/:id/metadata",
            get(get_opportunity_metadata).put(update_opportunity_metadata),
        )
        .route("/leads/duplicates", get(list_opportunity_duplicates))
        .route(
            "/leads/duplicates/detect",
            post(detect_opportunity_duplicates),
        )
        .route("/leads/duplicates/:id", put(resolve_opportunity_duplicate))
        .route("/leads/:id/to-client", post(to_client))
        .route("/clients", get(list_clients).post(add_client))
        .route(
            "/clients/:id",
            get(get_client).put(update_client).delete(remove_client),
        )
        .route(
            "/applications",
            get(list_applications).post(add_application),
        )
        .route("/applications/due", get(applications_due))
        .route("/applications/:id/history", get(application_history))
        .route(
            "/applications/:id",
            get(get_application)
                .patch(update_application)
                .delete(delete_application),
        )
        .route("/profile", get(get_profile).put(put_profile))
        .route(
            "/resumes",
            get(list_resumes)
                .post(upload_resume)
                .layer(axum::extract::DefaultBodyLimit::max(
                    MAX_RESUME_BYTES + MAX_RESUME_MULTIPART_OVERHEAD,
                )),
        )
        .route("/resumes/:id", get(get_resume).delete(delete_resume))
        .route("/resumes/:id/review", put(review_resume))
        .route(
            "/resumes/:id/apply-to-profile",
            post(apply_resume_to_profile),
        )
        .route("/linkedin/auth-url", get(linkedin_auth_url))
        .route("/linkedin/callback", post(linkedin_callback))
        .route("/linkedin/status", get(linkedin_status))
        .route("/settings/keywords", get(get_keywords).put(put_keywords))
        .route("/settings/sources", get(get_sources).put(put_sources))
        .route(
            "/settings/linkedin",
            get(get_linkedin_settings).put(put_linkedin_settings),
        )
        .route(
            "/settings/auto-update",
            get(get_auto_update_settings).put(put_auto_update_settings),
        )
        .route("/scrape", post(scrape))
        .layer(middleware::from_fn_with_state(db.clone(), auth_middleware));

    let admin = Router::new()
        .route("/admin/users", get(list_admin_users))
        .route("/admin/users/:username/role", put(update_admin_role))
        .route(
            "/admin/users/:username",
            axum::routing::delete(delete_admin_user),
        )
        .layer(middleware::from_fn_with_state(db.clone(), admin_middleware));

    public.merge(protected).merge(admin).with_state(db)
}

/// Reject requests that do not carry a valid bearer token. Preflight (CORS)
/// and the public routes are let through. For valid tokens, resolve the
/// authenticated user's username and inject their isolated data `Db` into the
/// request so downstream handlers operate only on that user's data.
#[derive(Clone)]
pub struct CurrentUsername(pub String);

async fn auth_middleware(State(db): State<Db>, req: Request, next: Next) -> Response {
    let method = req.method().clone();
    if method == axum::http::Method::OPTIONS {
        return next.run(req).await;
    }
    let token = req
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_owned);
    let Some(token) = token else {
        return (StatusCode::UNAUTHORIZED, "unauthorized".to_string()).into_response();
    };
    let Some(username) = auth::username_for_token(&db, &token) else {
        return (StatusCode::UNAUTHORIZED, "unauthorized".to_string()).into_response();
    };

    let user_db = crate::db::user_db_for(&username);
    if auth::username_for_token(&db, &token).as_deref() != Some(username.as_str()) {
        return (StatusCode::UNAUTHORIZED, "unauthorized".to_string()).into_response();
    }

    let mut req = req;
    req.extensions_mut().insert(CurrentUsername(username));
    req.extensions_mut().insert(user_db);
    next.run(req).await
}

async fn admin_middleware(State(db): State<Db>, req: Request, next: Next) -> Response {
    let username = req
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .and_then(|token| auth::username_for_token(&db, token));
    let Some(username) = username else {
        return (StatusCode::UNAUTHORIZED, "unauthorized".to_string()).into_response();
    };
    if db.user_role(&username).as_deref() != Some("admin") {
        return (
            StatusCode::FORBIDDEN,
            "administrator access required".to_string(),
        )
            .into_response();
    }
    let mut req = req;
    req.extensions_mut().insert(db);
    next.run(req).await
}

#[derive(Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub password: String,
}

/// Validate a username (trimmed) for account registration. Returns an error
/// message, or `None` when the username is acceptable.
fn username_error(username: &str) -> Option<&'static str> {
    let name = username.trim();
    if name.len() < 3 || name.len() > 64 {
        return Some("username must be 3-64 characters");
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Some("username may only contain letters, digits, _ - .");
    }
    None
}

/// Validate a password for account registration.
fn password_error(password: &str) -> Option<&'static str> {
    if password.len() < 8 {
        return Some("password must be at least 8 characters");
    }
    if password.len() > 128 {
        return Some("password must be at most 128 characters");
    }
    None
}

/// Create a new account and return an authenticated session. The user's data is
/// stored in an isolated database created here, so each account is fully
/// independent (no shared leads/profile/settings).
async fn register(
    State(db): State<Db>,
    Json(req): Json<RegisterRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if let Some(msg) = username_error(&req.username) {
        return Err((StatusCode::BAD_REQUEST, msg.into()));
    }
    if let Some(msg) = password_error(&req.password) {
        return Err((StatusCode::BAD_REQUEST, msg.into()));
    }
    let username = req.username.trim().to_string();
    let now = chrono::Utc::now().timestamp();
    // Rate-limit registration: max 5 attempts per 15-minute window per username.
    if !auth::LoginThrottle::try_begin_attempt(&db, "register", username.as_str(), now)
        .map_err(rusqlite_err)?
    {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "too many registration attempts; try again in 15 minutes".into(),
        ));
    }
    if db.user_exists(&username) {
        return Err((StatusCode::CONFLICT, "username already taken".into()));
    }
    let hash = auth::hash_password(&req.password);
    let role = db
        .register_user_with_bootstrap_role(&username, &hash)
        .map_err(|error| {
            if matches!(
                &error,
                rusqlite::Error::SqliteFailure(code, _)
                    if code.code == rusqlite::ErrorCode::ConstraintViolation
            ) {
                (StatusCode::CONFLICT, "username already taken".into())
            } else {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("failed to register: {error}"),
                )
            }
        })?;
    // Create this user's isolated data database (full schema + default settings).
    db.create_user_data(&username).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "failed to initialize account data".into(),
        )
    })?;
    let token =
        auth::create_session(&db, &username).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(serde_json::json!({
        "message": "account created",
        "token": token,
        "username": username,
        "role": role,
    })))
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct AdminRoleRequest {
    pub role: String,
}

#[derive(Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Deserialize)]
pub struct RecoverPasswordRequest {
    pub username: String,
    pub recovery_key: String,
    pub new_password: String,
}

async fn login(
    State(db): State<Db>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if req.username.trim().is_empty() || req.password.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "username and password are required".into(),
        ));
    }
    let username = req.username.trim();
    let now = chrono::Utc::now().timestamp();
    let stored = db.user_password_hash(username);
    match stored {
        Some(hash) => {
            if !auth::LoginThrottle::try_begin_attempt(&db, "login", username, now)
                .map_err(rusqlite_err)?
            {
                return Err((
                    StatusCode::TOO_MANY_REQUESTS,
                    "too many failed login attempts; try again in 15 minutes".into(),
                ));
            }
            if auth::verify_password(&req.password, &hash) {
                auth::LoginThrottle::reset(&db, "login", username).map_err(rusqlite_err)?;
                let token = auth::create_session(&db, username)
                    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
                let role = db.user_role(username).unwrap_or_else(|| "user".to_string());
                Ok(Json(
                    serde_json::json!({ "token": token, "username": username, "role": role }),
                ))
            } else {
                Err((
                    StatusCode::UNAUTHORIZED,
                    "invalid username or password".into(),
                ))
            }
        }
        None => Err((
            StatusCode::UNAUTHORIZED,
            "invalid username or password".into(),
        )),
    }
}

async fn refresh_session(
    State(db): State<Db>,
    req: Request,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let token = req
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or((StatusCode::UNAUTHORIZED, "unauthorized".to_string()))?;
    let expires_at = auth::renew_session(&db, token)
        .ok_or((StatusCode::UNAUTHORIZED, "session expired".to_string()))?;
    Ok(Json(
        serde_json::json!({ "message": "session renewed", "expires_at": expires_at }),
    ))
}

async fn create_recovery_key(
    State(db): State<Db>,
    Extension(CurrentUsername(username)): Extension<CurrentUsername>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let key = auth::generate_recovery_key();
    let hash = auth::hash_password(&key);
    db.set_recovery_key_hash(&username, Some(&hash))
        .map_err(rusqlite_err)?;
    Ok(Json(serde_json::json!({
        "recovery_key": key,
        "message": "Save this recovery key offline. It can be used once to reset a forgotten password."
    })))
}

async fn change_password(
    State(db): State<Db>,
    Extension(CurrentUsername(username)): Extension<CurrentUsername>,
    Json(req): Json<ChangePasswordRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if let Some(msg) = password_error(&req.new_password) {
        return Err((StatusCode::BAD_REQUEST, msg.into()));
    }
    let stored = db
        .user_password_hash(&username)
        .ok_or((StatusCode::NOT_FOUND, "user not found".to_string()))?;
    if !auth::verify_password(&req.current_password, &stored) {
        return Err((
            StatusCode::FORBIDDEN,
            "current password is incorrect".into(),
        ));
    }
    let new_hash = auth::hash_password(&req.new_password);
    let token = auth::generate_session_token();
    let changed = db
        .change_password_and_rotate_sessions(
            &username,
            &stored,
            &new_hash,
            &token,
            chrono::Utc::now().timestamp(),
        )
        .map_err(rusqlite_err)?;
    if !changed {
        return Err((
            StatusCode::CONFLICT,
            "password changed concurrently; please authenticate again".into(),
        ));
    }
    Ok(Json(serde_json::json!({
        "message": "password updated",
        "token": token,
    })))
}

async fn recover_password(
    State(db): State<Db>,
    Json(req): Json<RecoverPasswordRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let username = req.username.trim();
    if username.is_empty() || req.recovery_key.trim().is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "username and recovery key are required".into(),
        ));
    }
    if let Some(msg) = password_error(&req.new_password) {
        return Err((StatusCode::BAD_REQUEST, msg.into()));
    }
    let now = chrono::Utc::now().timestamp();
    let stored_recovery = db.user_recovery_key_hash(username);
    match stored_recovery {
        Some(hash) => {
            if !auth::LoginThrottle::try_begin_attempt(&db, "recovery", username, now)
                .map_err(rusqlite_err)?
            {
                return Err((
                    StatusCode::TOO_MANY_REQUESTS,
                    "too many recovery attempts; try again in 15 minutes".into(),
                ));
            }
            if auth::verify_password(req.recovery_key.trim(), &hash) {
                let new_hash = auth::hash_password(&req.new_password);
                let token = auth::generate_session_token();
                let changed = db
                    .recover_password_and_rotate_sessions(
                        username,
                        &hash,
                        &new_hash,
                        &token,
                        now,
                        &auth::LoginThrottle::subject_hash("recovery", username),
                    )
                    .map_err(rusqlite_err)?;
                if !changed {
                    return Err((
                        StatusCode::UNAUTHORIZED,
                        "invalid username or recovery key".into(),
                    ));
                }
                auth::LoginThrottle::reset(&db, "login", username).map_err(rusqlite_err)?;
                let role = db.user_role(username).unwrap_or_else(|| "user".to_string());
                Ok(Json(serde_json::json!({
                    "message": "password reset successful",
                    "token": token,
                    "username": username,
                    "role": role,
                })))
            } else {
                Err((
                    StatusCode::UNAUTHORIZED,
                    "invalid username or recovery key".into(),
                ))
            }
        }
        None => Err((
            StatusCode::UNAUTHORIZED,
            "invalid username or recovery key".into(),
        )),
    }
}

async fn auth_status(State(db): State<Db>, req: Request) -> Json<serde_json::Value> {
    let authenticated = req
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .and_then(|token| auth::username_for_token(&db, token));
    let role = authenticated
        .as_deref()
        .and_then(|username| db.user_role(username));
    Json(serde_json::json!({
        "authenticated": authenticated.is_some(),
        "username": authenticated,
        "role": role,
    }))
}

async fn logout(State(db): State<Db>, req: Request) -> Response {
    if let Some(tok) = req
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    {
        auth::revoke_session(&db, tok);
    }
    (StatusCode::OK, "logged out").into_response()
}

async fn list_admin_users(
    State(db): State<Db>,
) -> Result<Json<Vec<serde_json::Value>>, (StatusCode, String)> {
    db.list_users_with_roles().map(Json).map_err(rusqlite_err)
}

async fn update_admin_role(
    State(db): State<Db>,
    Path(username): Path<String>,
    Json(request): Json<AdminRoleRequest>,
) -> Result<Json<ApiMessage>, (StatusCode, String)> {
    if request.role != "user" && request.role != "admin" {
        return Err((StatusCode::BAD_REQUEST, "role must be user or admin".into()));
    }
    match db
        .set_user_role_preserving_admin(&username, &request.role)
        .map_err(rusqlite_err)?
    {
        crate::db::AdminUpdateOutcome::Updated => Ok(Json(ApiMessage {
            message: "user role updated".into(),
        })),
        crate::db::AdminUpdateOutcome::NotFound => {
            Err((StatusCode::NOT_FOUND, "user not found".into()))
        }
        crate::db::AdminUpdateOutcome::LastAdmin => Err((
            StatusCode::CONFLICT,
            "cannot remove or demote the last administrator".into(),
        )),
    }
}

async fn delete_admin_user(
    State(db): State<Db>,
    Path(username): Path<String>,
) -> Result<Json<ApiMessage>, (StatusCode, String)> {
    match db
        .delete_user_account_preserving_admin(&username)
        .map_err(rusqlite_err)?
    {
        crate::db::AdminUpdateOutcome::Updated => Ok(Json(ApiMessage {
            message: "user access removed; personal data archived locally".into(),
        })),
        crate::db::AdminUpdateOutcome::NotFound => {
            Err((StatusCode::NOT_FOUND, "user not found".into()))
        }
        crate::db::AdminUpdateOutcome::LastAdmin => Err((
            StatusCode::CONFLICT,
            "cannot delete the last administrator".into(),
        )),
    }
}

async fn health() -> &'static str {
    "ok"
}

async fn stats(Extension(db): Extension<Db>) -> Json<Stats> {
    Json(db.stats().unwrap_or_else(|_e| Stats {
        total_leads: 0,
        new_leads: 0,
        applied_leads: 0,
        won_leads: 0,
        total_clients: 0,
        active_clients: 0,
        total_applications: 0,
        interviewed: 0,
        hired: 0,
        by_source: vec![],
        top_technologies: vec![],
        due_applications: 0,
        status_distribution: vec![],
        application_trend: vec![],
    }))
}

#[derive(Deserialize)]
pub struct LeadQuery {
    pub source: Option<String>,
    pub status: Option<String>,
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub location_scope: Option<String>,
    pub location: Option<String>,
    pub employment_type: Option<String>,
    pub verification_status: Option<String>,
    pub min_score: Option<i64>,
}

#[derive(Deserialize)]
pub struct OpportunityMetadataRequest {
    pub employment_type: Option<String>,
    pub location_scope: Option<String>,
    pub expiry_date: Option<String>,
    pub verification_status: Option<String>,
    pub original_source_url: Option<String>,
}

#[derive(Deserialize)]
struct FreshnessCheckRequest {
    availability_status: String,
}

#[derive(Deserialize)]
struct DuplicateReviewRequest {
    review_status: String,
}

async fn list_leads(
    Extension(db): Extension<Db>,
    Query(q): Query<LeadQuery>,
) -> Result<Json<Vec<Lead>>, (axum::http::StatusCode, String)> {
    if q.location_scope.as_deref().is_some_and(|scope| {
        !["nepal", "remote", "international"].contains(&scope.to_lowercase().as_str())
    }) {
        return Err((StatusCode::BAD_REQUEST, "invalid location_scope".into()));
    }
    if q.min_score.is_some_and(|score| !(0..=100).contains(&score)) {
        return Err((
            StatusCode::BAD_REQUEST,
            "min_score must be between 0 and 100".into(),
        ));
    }
    let limit = q.limit.unwrap_or(200).clamp(1, 1000);
    db.list_leads_filtered(&LeadFilters {
        source: q.source.as_deref(),
        status: q.status.as_deref(),
        query: q.q.as_deref(),
        location_scope: q.location_scope.as_deref(),
        location: q.location.as_deref(),
        employment_type: q.employment_type.as_deref(),
        verification_status: q.verification_status.as_deref(),
        min_score: q.min_score,
        limit,
    })
    .map(Json)
    .map_err(rusqlite_err)
}

async fn get_lead(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<Lead>, (axum::http::StatusCode, String)> {
    db.get_lead(id)
        .map_err(rusqlite_err)?
        .map(Json)
        .ok_or((axum::http::StatusCode::NOT_FOUND, "lead not found".into()))
}

async fn lead_match(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<hunt::MatchExplanation>, (StatusCode, String)> {
    let lead = db
        .get_lead(id)
        .map_err(rusqlite_err)?
        .ok_or((StatusCode::NOT_FOUND, "lead not found".into()))?;
    let profile = hunt::Profile::from_db(&db);
    let metadata = db.get_opportunity_metadata_record(id);
    let all_leads = db.list_leads(None, None, None, 1000).unwrap_or_default();
    let docs: Vec<String> = all_leads
        .iter()
        .map(crate::matching::lead_semantic_text)
        .collect();
    let idf = crate::matching::build_idf(&docs);
    Ok(Json(hunt::explain_match_with_context(
        &lead,
        &profile,
        metadata.as_ref(),
        Some(&idf),
    )))
}

async fn lead_skill_gap(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<crate::matching::SkillGapReport>, (StatusCode, String)> {
    let lead = db
        .get_lead(id)
        .map_err(rusqlite_err)?
        .ok_or((StatusCode::NOT_FOUND, "lead not found".into()))?;
    let profile = hunt::Profile::from_db(&db);
    Ok(Json(crate::matching::analyze_skill_gap(
        &[lead],
        &profile,
        "single_opportunity",
    )))
}

async fn skill_gap_summary(
    Extension(db): Extension<Db>,
) -> Result<Json<crate::matching::SkillGapReport>, (StatusCode, String)> {
    let leads = db.list_leads(None, None, None, 200).map_err(rusqlite_err)?;
    let profile = hunt::Profile::from_db(&db);
    Ok(Json(crate::matching::analyze_skill_gap(
        &leads,
        &profile,
        "portfolio_opportunities",
    )))
}

async fn evaluate_recommendations() -> Json<serde_json::Value> {
    use crate::matching::{
        build_idf, lead_semantic_text, HybridSemanticMatcher, KeywordBaselineMatcher,
        OpportunityMatcher, WeightedExplainableMatcher,
    };
    #[derive(serde::Deserialize)]
    struct EvalDataset {
        description: String,
        k: usize,
        profiles: Vec<EvalProfile>,
        opportunities: Vec<EvalOpp>,
        labels: Vec<EvalLabel>,
    }
    #[derive(serde::Deserialize)]
    struct EvalProfile {
        id: String,
        title: Option<String>,
        skills: Vec<String>,
        location: Option<String>,
        experience: Option<String>,
        education: Option<String>,
        #[serde(default)]
        preferred_categories: Vec<String>,
        #[serde(default)]
        preferred_employment_types: Vec<String>,
        #[serde(default)]
        preferred_locations: Vec<String>,
        remote_preference: Option<String>,
        #[serde(default)]
        entry_level_ok: bool,
    }
    #[derive(serde::Deserialize)]
    struct EvalOpp {
        id: String,
        title: String,
        description: String,
        technologies: String,
        location: Option<String>,
        employment_type: Option<String>,
    }
    #[derive(serde::Deserialize)]
    struct EvalLabel {
        profile_id: String,
        opportunity_id: String,
        relevant: bool,
    }

    let dataset: EvalDataset =
        serde_json::from_str(include_str!("../tests/fixtures/recommendation_eval.json"))
            .expect("valid recommendation_eval.json fixture");

    let pairs: Vec<(&EvalOpp, Lead, OpportunityMetadata)> = dataset
        .opportunities
        .iter()
        .map(|o| {
            let lead = Lead {
                id: 0,
                source: "synthetic-evaluation".into(),
                title: o.title.clone(),
                description: o.description.clone(),
                url: format!("synthetic://{}", o.id),
                budget: None,
                budget_min: None,
                budget_max: None,
                currency: None,
                location: o.location.clone(),
                technologies: Some(o.technologies.clone()),
                client_name: None,
                posted_date: None,
                status: "new".into(),
                score: 0,
                notes: None,
                created_at: String::new(),
            };
            let meta = OpportunityMetadata {
                lead_id: 0,
                employment_type: o.employment_type.clone(),
                location_scope: None,
                expiry_date: None,
                last_checked_at: None,
                verification_status: "unverified".into(),
                original_source_url: None,
                duplicate_of: None,
                review_status: "active".into(),
                availability_override: None,
            };
            (o, lead, meta)
        })
        .collect();
    let docs: Vec<String> = pairs
        .iter()
        .map(|(_, l, _)| lead_semantic_text(l))
        .collect();
    let idf = build_idf(&docs);

    let run = |matcher: &dyn OpportunityMatcher| -> serde_json::Value {
        let mut hits = 0usize;
        let mut rel_total = 0usize;
        let mut selected = 0usize;
        let mut mrr_sum = 0.0f64;
        for c in &dataset.profiles {
            let p = hunt::Profile {
                name: None,
                title: c.title.clone(),
                email: None,
                location: c.location.clone(),
                rate: None,
                skills: c.skills.clone(),
                experience: c.experience.clone(),
                availability: None,
                bio: None,
                portfolio: None,
                linkedin: None,
                github: None,
                upwork: None,
                fiverr: None,
                freelancer: None,
                twitter: None,
                website: None,
                education: c.education.clone(),
                certifications: None,
                preferred_categories: c.preferred_categories.clone(),
                preferred_employment_types: c.preferred_employment_types.clone(),
                preferred_locations: c.preferred_locations.clone(),
                remote_preference: c.remote_preference.clone(),
                entry_level_ok: c.entry_level_ok,
            };
            let mut ranked: Vec<(&EvalOpp, i64)> = pairs
                .iter()
                .map(|(o, l, m)| (*o, matcher.explain(l, &p, Some(m), Some(&idf)).score))
                .collect();
            ranked.sort_by(|(a, sa), (b, sb)| sb.cmp(sa).then_with(|| a.id.cmp(&b.id)));
            let relevance: Vec<bool> = ranked
                .iter()
                .map(|(o, _)| {
                    dataset.labels.iter().any(|lbl| {
                        lbl.profile_id == c.id && lbl.opportunity_id == o.id && lbl.relevant
                    })
                })
                .collect();
            hits += relevance.iter().take(dataset.k).filter(|&&r| r).count();
            rel_total += relevance.iter().filter(|&&r| r).count();
            selected += dataset.k;
            mrr_sum += relevance
                .iter()
                .position(|&r| r)
                .map(|i| 1.0 / (i as f64 + 1.0))
                .unwrap_or(0.0);
        }
        let p = hits as f64 / selected.max(1) as f64;
        let r = hits as f64 / rel_total.max(1) as f64;
        let f1 = if p + r == 0.0 {
            0.0
        } else {
            2.0 * p * r / (p + r)
        };
        let mrr = mrr_sum / dataset.profiles.len().max(1) as f64;
        serde_json::json!({
            "algorithm": matcher.name(),
            "precision_at_k": (p * 1000.0).round() / 1000.0,
            "recall_at_k": (r * 1000.0).round() / 1000.0,
            "f1_at_k": (f1 * 1000.0).round() / 1000.0,
            "mrr": (mrr * 1000.0).round() / 1000.0,
        })
    };

    Json(serde_json::json!({
        "dataset_note": dataset.description,
        "k": dataset.k,
        "profiles": dataset.profiles.len(),
        "opportunities": dataset.opportunities.len(),
        "labels": dataset.labels.len(),
        "results": [
            run(&KeywordBaselineMatcher),
            run(&WeightedExplainableMatcher),
            run(&HybridSemanticMatcher),
        ]
    }))
}

async fn get_opportunity_metadata(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if db.get_lead(id).map_err(rusqlite_err)?.is_none() {
        return Err((StatusCode::NOT_FOUND, "lead not found".into()));
    }
    db.get_opportunity_metadata(id)
        .map(Json)
        .map_err(rusqlite_err)
}

async fn update_opportunity_metadata(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
    Json(request): Json<OpportunityMetadataRequest>,
) -> Result<Json<ApiMessage>, (StatusCode, String)> {
    if db.get_lead(id).map_err(rusqlite_err)?.is_none() {
        return Err((StatusCode::NOT_FOUND, "lead not found".into()));
    }
    let allowed = ["unverified", "source_verified", "needs_review"];
    let verification = request
        .verification_status
        .as_deref()
        .unwrap_or("unverified");
    if !allowed.contains(&verification) {
        return Err((
            StatusCode::BAD_REQUEST,
            "invalid verification_status".into(),
        ));
    }
    let location_scope = request
        .location_scope
        .as_deref()
        .map(str::trim)
        .filter(|scope| !scope.is_empty())
        .map(str::to_ascii_lowercase);
    if location_scope
        .as_deref()
        .is_some_and(|scope| !["nepal", "remote", "international"].contains(&scope))
    {
        return Err((StatusCode::BAD_REQUEST, "invalid location_scope".into()));
    }
    let employment_type = request
        .employment_type
        .as_deref()
        .map(normalize_employment_type)
        .transpose()
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let expiry_date = request
        .expiry_date
        .as_deref()
        .map(str::trim)
        .filter(|date| !date.is_empty())
        .map(str::to_string);
    if expiry_date
        .as_deref()
        .is_some_and(|date| chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err())
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "expiry_date must use YYYY-MM-DD".into(),
        ));
    }
    let original_source_url = match request
        .original_source_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
    {
        Some(url) => Some(
            hunt::normalize_opportunity_url(url)
                .map_err(|error| (StatusCode::BAD_REQUEST, error))?,
        ),
        None => None,
    };
    db.set_opportunity_metadata(
        id,
        employment_type.as_deref(),
        location_scope.as_deref(),
        expiry_date.as_deref(),
        verification,
        original_source_url.as_deref(),
    )
    .map_err(rusqlite_err)?;
    let profile = hunt::Profile::from_db(&db);
    hunt::rescore_leads(&db, &profile, db.auto_queue_threshold()).map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "opportunity metadata updated".into(),
    }))
}

fn normalize_employment_type(value: &str) -> Result<String, String> {
    let normalized = value
        .trim()
        .to_ascii_lowercase()
        .replace(' ', "_")
        .replace('-', "_");
    let normalized = match normalized.as_str() {
        "fulltime" => "full_time",
        "parttime" => "part_time",
        "intern" => "internship",
        "contractor" => "contract",
        "junior" => "entry_level",
        other => other,
    };
    if matches!(
        normalized,
        "full_time"
            | "part_time"
            | "internship"
            | "freelance"
            | "contract"
            | "temporary"
            | "entry_level"
    ) {
        Ok(normalized.to_string())
    } else {
        Err("invalid employment_type".into())
    }
}

async fn list_opportunity_freshness(
    Extension(db): Extension<Db>,
) -> Result<Json<Vec<crate::models::OpportunityFreshness>>, (StatusCode, String)> {
    db.list_opportunity_freshness()
        .map(Json)
        .map_err(rusqlite_err)
}

async fn update_opportunity_freshness(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
    Json(request): Json<FreshnessCheckRequest>,
) -> Result<Json<ApiMessage>, (StatusCode, String)> {
    if db.get_lead(id).map_err(rusqlite_err)?.is_none() {
        return Err((StatusCode::NOT_FOUND, "lead not found".into()));
    }
    if !matches!(
        request.availability_status.as_str(),
        "active" | "expired" | "needs_review"
    ) {
        return Err((
            StatusCode::BAD_REQUEST,
            "status must be active, expired, or needs_review".into(),
        ));
    }
    db.update_freshness_check(id, &request.availability_status)
        .map_err(rusqlite_err)?;
    let profile = hunt::Profile::from_db(&db);
    hunt::rescore_leads(&db, &profile, db.auto_queue_threshold()).map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "opportunity freshness check recorded".into(),
    }))
}

async fn detect_opportunity_duplicates(
    Extension(db): Extension<Db>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let stored = db.detect_duplicates().map_err(rusqlite_err)?;
    Ok(Json(serde_json::json!({
        "stored": stored,
        "message": "duplicate review candidates detected"
    })))
}

async fn list_opportunity_duplicates(
    Extension(db): Extension<Db>,
) -> Result<Json<Vec<serde_json::Value>>, (StatusCode, String)> {
    db.list_duplicates().map(Json).map_err(rusqlite_err)
}

async fn resolve_opportunity_duplicate(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
    Json(request): Json<DuplicateReviewRequest>,
) -> Result<Json<ApiMessage>, (StatusCode, String)> {
    if !matches!(
        request.review_status.as_str(),
        "confirmed_duplicate" | "dismissed"
    ) {
        return Err((
            StatusCode::BAD_REQUEST,
            "review_status must be confirmed_duplicate or dismissed".into(),
        ));
    }
    if !db
        .resolve_duplicate(id, &request.review_status)
        .map_err(rusqlite_err)?
    {
        return Err((
            StatusCode::NOT_FOUND,
            "duplicate candidate not found".into(),
        ));
    }
    Ok(Json(ApiMessage {
        message: "duplicate review saved".into(),
    }))
}

/// Generate personalized outreach drafts (proposal / message / email) for a lead
/// using the user's saved profile.
async fn lead_outreach(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<hunt::OutreachDraft>>, (axum::http::StatusCode, String)> {
    let lead = db
        .get_lead(id)
        .map_err(rusqlite_err)?
        .ok_or((axum::http::StatusCode::NOT_FOUND, "lead not found".into()))?;
    let profile = hunt::Profile::from_db(&db);
    Ok(Json(hunt::generate_outreach(&lead, &profile)))
}

async fn add_lead(
    Extension(db): Extension<Db>,
    Json(mut l): Json<NewLead>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    if l.source.trim().is_empty() {
        l.source = "manual".into();
    }
    if l.title.trim().is_empty() {
        return Err((axum::http::StatusCode::BAD_REQUEST, "title required".into()));
    }
    if l.url.trim().is_empty() {
        l.url = format!("manual://{}", rand::random::<u64>());
    }
    hunt::normalize_new_lead(&mut l).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    if !db.insert_lead(&l).map_err(rusqlite_err)? {
        return Err((
            StatusCode::CONFLICT,
            "an opportunity with this URL already exists".into(),
        ));
    }
    Ok(Json(ApiMessage {
        message: "lead added".into(),
    }))
}

async fn update_lead(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
    Json(mut update): Json<UpdateLead>,
) -> Result<Json<ApiMessage>, (StatusCode, String)> {
    let existing = db
        .get_lead(id)
        .map_err(rusqlite_err)?
        .ok_or((StatusCode::NOT_FOUND, "lead not found".into()))?;
    update.title = update
        .title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if update.title.is_empty() || update.title.len() > 300 {
        return Err((
            StatusCode::BAD_REQUEST,
            "title must contain between 1 and 300 characters".into(),
        ));
    }
    update.description = update.description.trim().to_string();
    if update.description.len() > 100_000 {
        return Err((
            StatusCode::BAD_REQUEST,
            "description must not exceed 100000 bytes".into(),
        ));
    }
    update.url = if existing.source == "manual" && update.url.trim().starts_with("manual://") {
        update.url.trim().to_string()
    } else {
        hunt::normalize_opportunity_url(&update.url)
            .map_err(|error| (StatusCode::BAD_REQUEST, error))?
    };
    if db
        .lead_id_by_url(&update.url)
        .map_err(rusqlite_err)?
        .is_some_and(|existing_id| existing_id != id)
    {
        return Err((
            StatusCode::CONFLICT,
            "an opportunity with this URL already exists".into(),
        ));
    }
    update.location = update.location.take().and_then(|value| {
        let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
        (!value.is_empty()).then_some(value)
    });
    update.client_name = update.client_name.take().and_then(|value| {
        let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
        (!value.is_empty()).then_some(value)
    });
    update.budget = update.budget.take().and_then(|value| {
        let value = value.trim().to_string();
        (!value.is_empty()).then_some(value)
    });
    update.technologies = update.technologies.take().and_then(|value| {
        let mut seen = std::collections::HashSet::new();
        let values: Vec<String> = value
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .filter(|value| seen.insert(value.to_ascii_lowercase()))
            .map(str::to_string)
            .collect();
        (!values.is_empty()).then(|| values.join(", "))
    });
    update.posted_date = update.posted_date.take().and_then(|value| {
        let value = value.trim().to_string();
        (!value.is_empty()).then_some(value)
    });
    if !db.update_lead(id, &update).map_err(rusqlite_err)? {
        return Err((StatusCode::NOT_FOUND, "lead not found".into()));
    }
    let profile = hunt::Profile::from_db(&db);
    hunt::rescore_leads(&db, &profile, db.auto_queue_threshold()).map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "lead updated".into(),
    }))
}

#[derive(Deserialize)]
pub struct ImportRequest {
    pub url: String,
}

/// Import a job/gig/client URL pasted by the user. Because job sites block
/// logged-out scraping, we store the URL with a source guess and mark it for
/// review rather than failing.
async fn import_lead_url(
    Extension(db): Extension<Db>,
    Json(req): Json<ImportRequest>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    if req.url.trim().is_empty() {
        return Err((axum::http::StatusCode::BAD_REQUEST, "url required".into()));
    }
    let url = hunt::normalize_opportunity_url(&req.url)
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let mut lead = hunt::lead_from_url(&url);
    hunt::normalize_new_lead(&mut lead).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    if !db.insert_lead(&lead).map_err(rusqlite_err)? {
        return Err((
            StatusCode::CONFLICT,
            "an opportunity with this URL already exists".into(),
        ));
    }
    Ok(Json(ApiMessage {
        message: "lead imported from URL — add details and run scoring".into(),
    }))
}

/// Recompute every lead's fit score from the current lead/profile data.
async fn rescore_leads(
    Extension(db): Extension<Db>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let profile = hunt::Profile::from_db(&db);
    let threshold = db.auto_queue_threshold();
    let updated = hunt::rescore_leads(&db, &profile, threshold).map_err(rusqlite_err)?;
    Ok(Json(
        serde_json::json!({ "message": "leads rescored", "updated": updated }),
    ))
}

async fn remove_lead(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    db.delete_lead(id).map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "lead deleted".into(),
    }))
}

async fn update_status(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
    Json(s): Json<StatusUpdate>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    let valid = [
        "new",
        "shortlisted",
        "applied",
        "responded",
        "won",
        "lost",
        "archived",
    ];
    if !valid.contains(&s.status.as_str()) {
        return Err((axum::http::StatusCode::BAD_REQUEST, "invalid status".into()));
    }
    if db.get_lead(id).map_err(rusqlite_err)?.is_none() {
        return Err((axum::http::StatusCode::NOT_FOUND, "lead not found".into()));
    }
    db.update_lead_status(id, &s.status).map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "status updated".into(),
    }))
}

async fn update_notes(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
    Json(n): Json<serde_json::Value>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    let notes = n.get("notes").and_then(|v| v.as_str()).unwrap_or("");
    db.update_lead_notes(id, notes).map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "notes updated".into(),
    }))
}

async fn to_client(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    if db.get_lead(id).map_err(rusqlite_err)?.is_none() {
        return Err((axum::http::StatusCode::NOT_FOUND, "lead not found".into()));
    }
    db.client_from_lead(id).map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "converted to client".into(),
    }))
}

async fn list_clients(
    Extension(db): Extension<Db>,
    Query(q): Query<LeadQuery>,
) -> Result<Json<Vec<Client>>, (axum::http::StatusCode, String)> {
    db.list_clients(q.status.as_deref())
        .map(Json)
        .map_err(rusqlite_err)
}

async fn get_client(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<Client>, (axum::http::StatusCode, String)> {
    db.get_client(id)
        .map_err(rusqlite_err)?
        .map(Json)
        .ok_or((axum::http::StatusCode::NOT_FOUND, "client not found".into()))
}

async fn add_client(
    Extension(db): Extension<Db>,
    Json(c): Json<NewClient>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    if c.name.trim().is_empty() {
        return Err((axum::http::StatusCode::BAD_REQUEST, "name required".into()));
    }
    db.insert_client(&c).map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "client added".into(),
    }))
}

async fn update_client(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
    Json(mut c): Json<Client>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    if c.name.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "name required".into()));
    }
    if !matches!(c.status.as_str(), "active" | "inactive" | "blacklisted") {
        return Err((StatusCode::BAD_REQUEST, "invalid client status".into()));
    }
    c.id = id;
    if !db.update_client(&c).map_err(rusqlite_err)? {
        return Err((StatusCode::NOT_FOUND, "client not found".into()));
    }
    Ok(Json(ApiMessage {
        message: "client updated".into(),
    }))
}

async fn remove_client(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    if !db.delete_client(id).map_err(rusqlite_err)? {
        return Err((StatusCode::NOT_FOUND, "client not found".into()));
    }
    Ok(Json(ApiMessage {
        message: "client deleted".into(),
    }))
}

// Applications (job-application pipeline)

async fn list_applications(
    Extension(db): Extension<Db>,
) -> Result<Json<Vec<Application>>, (axum::http::StatusCode, String)> {
    db.list_applications().map(Json).map_err(rusqlite_err)
}

async fn application_history(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<crate::models::ApplicationHistoryEvent>>, (StatusCode, String)> {
    if db.get_application(id).map_err(rusqlite_err)?.is_none() {
        return Err((StatusCode::NOT_FOUND, "application not found".into()));
    }
    db.list_application_history(id)
        .map(Json)
        .map_err(rusqlite_err)
}

async fn get_application(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<Application>, (axum::http::StatusCode, String)> {
    db.get_application(id)
        .map_err(rusqlite_err)?
        .map(Json)
        .ok_or((
            axum::http::StatusCode::NOT_FOUND,
            "application not found".into(),
        ))
}

async fn add_application(
    Extension(db): Extension<Db>,
    Json(a): Json<NewApplication>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    if db.get_lead(a.lead_id).map_err(rusqlite_err)?.is_none() {
        return Err((axum::http::StatusCode::BAD_REQUEST, "unknown lead".into()));
    }
    if a.status
        .as_deref()
        .is_some_and(|status| !valid_application_status(status))
    {
        return Err((StatusCode::BAD_REQUEST, "invalid application status".into()));
    }
    db.add_application(&a).map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "application tracked".into(),
    }))
}

fn valid_application_status(status: &str) -> bool {
    matches!(
        status,
        "saved"
            | "applied"
            | "replied"
            | "interviewed"
            | "offered"
            | "hired"
            | "rejected"
            | "closed"
    )
}

async fn update_application(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
    Json(mut u): Json<ApplicationUpdate>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    if db.get_application(id).map_err(rusqlite_err)?.is_none() {
        return Err((
            axum::http::StatusCode::NOT_FOUND,
            "application not found".into(),
        ));
    }
    if u.status
        .as_deref()
        .is_some_and(|status| !valid_application_status(status))
    {
        return Err((StatusCode::BAD_REQUEST, "invalid application status".into()));
    }
    for (field, value) in [
        ("applied_at", &mut u.applied_at),
        ("replied_at", &mut u.replied_at),
        ("interviewed_at", &mut u.interviewed_at),
        ("offered_at", &mut u.offered_at),
        ("hired_at", &mut u.hired_at),
        ("next_scheduled", &mut u.next_scheduled),
        ("interview_date", &mut u.interview_date),
    ] {
        normalize_application_date(field, value)
            .map_err(|message| (StatusCode::BAD_REQUEST, message))?;
    }
    db.update_application(id, &u).map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "application updated".into(),
    }))
}

fn normalize_application_date(field: &str, value: &mut Option<String>) -> Result<(), String> {
    let Some(raw) = value.as_deref() else {
        return Ok(());
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(());
    }
    if let Ok(date) = chrono::DateTime::parse_from_rfc3339(raw) {
        *value = Some(date.naive_utc().to_string());
        return Ok(());
    }
    for format in [
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
    ] {
        if let Ok(date) = chrono::NaiveDateTime::parse_from_str(raw, format) {
            *value = Some(date.to_string());
            return Ok(());
        }
    }
    if let Ok(date) = chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
        *value = Some(date.to_string());
        return Ok(());
    }
    Err(format!("{field} must be a valid ISO date or date-time"))
}

async fn delete_application(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    db.delete_application(id).map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "application deleted".into(),
    }))
}

// Profile

async fn get_profile(Extension(db): Extension<Db>) -> Json<hunt::Profile> {
    Json(hunt::Profile::from_db(&db))
}

async fn put_profile(
    Extension(db): Extension<Db>,
    Json(p): Json<hunt::Profile>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    p.save(&db).map_err(rusqlite_err)?;
    // Save location with the profile. prefix so it's isolated per-user in the
    // per-user settings table (same convention as Profile::from_db reads).
    db.set_setting("profile.location", p.location.as_deref().unwrap_or(""))
        .map_err(rusqlite_err)?;
    hunt::rescore_leads(&db, &p, db.auto_queue_threshold()).map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "profile saved".into(),
    }))
}

#[allow(clippy::never_loop)]
async fn upload_resume(
    Extension(db): Extension<Db>,
    mut multipart: Multipart,
) -> Result<Json<Resume>, (StatusCode, String)> {
    while let Some(field) = multipart.next_field().await.map_err(|error| {
        (
            error.status(),
            format!("invalid upload: {}", error.body_text()),
        )
    })? {
        if field.name() != Some("resume") {
            return Err((
                StatusCode::BAD_REQUEST,
                "only the resume field is accepted".into(),
            ));
        }
        let filename = field.file_name().unwrap_or("resume").to_string();
        let mime_type = field
            .content_type()
            .map(str::to_string)
            .unwrap_or_else(|| "application/octet-stream".into());
        let content = field
            .bytes()
            .await
            .map_err(|error| {
                (
                    error.status(),
                    format!("could not read upload: {}", error.body_text()),
                )
            })?
            .to_vec();
        if content.len() > MAX_RESUME_BYTES {
            return Err((
                StatusCode::PAYLOAD_TOO_LARGE,
                "resume exceeds the 10 MB size limit".into(),
            ));
        }
        if content.is_empty() {
            return Err((StatusCode::BAD_REQUEST, "resume file is empty".into()));
        }

        let text = hunt::extract_resume_text(&mime_type, &filename, &content)
            .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))?;
        let structured = hunt::structure_resume_text(&text);
        let id = db
            .insert_resume(&filename, &mime_type, &content, &text, &structured)
            .map_err(rusqlite_err)?;
        return db.get_resume(id).map_err(rusqlite_err)?.map(Json).ok_or((
            StatusCode::INTERNAL_SERVER_ERROR,
            "resume was not stored".into(),
        ));
    }

    Err((StatusCode::BAD_REQUEST, "resume field is required".into()))
}

async fn list_resumes(
    Extension(db): Extension<Db>,
) -> Result<Json<Vec<Resume>>, (StatusCode, String)> {
    db.list_resumes().map(Json).map_err(rusqlite_err)
}

async fn get_resume(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<Resume>, (StatusCode, String)> {
    db.get_resume(id)
        .map_err(rusqlite_err)?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "resume not found".into()))
}

async fn delete_resume(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<ApiMessage>, (StatusCode, String)> {
    if !db.delete_resume(id).map_err(rusqlite_err)? {
        return Err((StatusCode::NOT_FOUND, "resume not found".into()));
    }
    Ok(Json(ApiMessage {
        message: "resume deleted".into(),
    }))
}

#[derive(Deserialize)]
pub struct ResumeReviewRequest {
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub education: Vec<String>,
    #[serde(default)]
    pub experience: Vec<String>,
    #[serde(default)]
    pub certifications: Vec<String>,
    #[serde(default)]
    pub projects: Vec<String>,
    pub summary: Option<String>,
    #[serde(default)]
    pub confirmed: bool,
}

async fn review_resume(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
    Json(req): Json<ResumeReviewRequest>,
) -> Result<Json<Resume>, (StatusCode, String)> {
    let _existing = db
        .get_resume(id)
        .map_err(rusqlite_err)?
        .ok_or((StatusCode::NOT_FOUND, "resume not found".into()))?;
    let clean_list = |items: Vec<String>| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for item in items {
            let trimmed = item.trim().to_string();
            if !trimmed.is_empty() && !out.iter().any(|x| x.eq_ignore_ascii_case(&trimmed)) {
                out.push(trimmed);
            }
        }
        out
    };
    let status = if req.confirmed {
        "confirmed"
    } else {
        "reviewed"
    };
    let payload = serde_json::json!({
        "skills": clean_list(req.skills),
        "education": clean_list(req.education),
        "experience": clean_list(req.experience),
        "certifications": clean_list(req.certifications),
        "projects": clean_list(req.projects),
        "summary": req.summary.unwrap_or_default().trim().to_string(),
        "review_required": !req.confirmed,
    });
    db.update_resume_review(id, status, &payload)
        .map_err(rusqlite_err)?;
    db.get_resume(id)
        .map_err(rusqlite_err)?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "resume not found".into()))
}

#[derive(Deserialize, Default)]
pub struct ApplyResumeRequest {
    #[serde(default)]
    pub overwrite: bool,
}

async fn apply_resume_to_profile(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
    body: Option<Json<ApplyResumeRequest>>,
) -> Result<Json<hunt::Profile>, (StatusCode, String)> {
    let overwrite = body.map(|b| b.0.overwrite).unwrap_or(false);
    let resume = db
        .get_resume(id)
        .map_err(rusqlite_err)?
        .ok_or((StatusCode::NOT_FOUND, "resume not found".into()))?;
    let extracted = resume.extracted_json.ok_or((
        StatusCode::BAD_REQUEST,
        "resume has no extracted data".into(),
    ))?;
    if resume.status != "confirmed"
        || extracted
            .get("review_required")
            .and_then(serde_json::Value::as_bool)
            != Some(false)
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "resume must be reviewed and confirmed before applying extracted data".into(),
        ));
    }
    let mut profile = hunt::Profile::from_db(&db);

    if let Some(skills) = extracted.get("skills").and_then(|v| v.as_array()) {
        if overwrite {
            profile.skills.clear();
        }
        for s in skills.iter().filter_map(|v| v.as_str()) {
            let trimmed = s.trim();
            if !trimmed.is_empty()
                && !profile
                    .skills
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(trimmed))
            {
                profile.skills.push(trimmed.to_string());
            }
        }
    }
    let join_lines = |key: &str| -> Option<String> {
        let items: Vec<String> = extracted
            .get(key)
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        if items.is_empty() {
            None
        } else {
            Some(items.join("; "))
        }
    };
    if overwrite || profile.education.as_deref().unwrap_or("").trim().is_empty() {
        if let Some(ed) = join_lines("education") {
            profile.education = Some(ed);
        }
    }
    if overwrite
        || profile
            .experience
            .as_deref()
            .unwrap_or("")
            .trim()
            .is_empty()
    {
        if let Some(exp) = join_lines("experience") {
            profile.experience = Some(exp);
        }
    }
    if overwrite
        || profile
            .certifications
            .as_deref()
            .unwrap_or("")
            .trim()
            .is_empty()
    {
        if let Some(cert) = join_lines("certifications") {
            profile.certifications = Some(cert);
        }
    }
    if overwrite || profile.bio.as_deref().unwrap_or("").trim().is_empty() {
        if let Some(summary) = extracted.get("summary").and_then(|v| v.as_str()) {
            if !summary.trim().is_empty() {
                profile.bio = Some(summary.trim().to_string());
            }
        }
    }
    profile.save(&db).map_err(rusqlite_err)?;
    hunt::rescore_leads(&db, &profile, db.auto_queue_threshold()).map_err(rusqlite_err)?;
    Ok(Json(profile))
}

// LinkedIn OAuth

#[derive(Deserialize)]
pub struct LinkedinUrlQuery {
    pub redirect_uri: Option<String>,
}

async fn linkedin_auth_url(
    Extension(db): Extension<Db>,
    Query(q): Query<LinkedinUrlQuery>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let client_id = db.get_setting("linkedin.client_id").unwrap_or_default();
    if client_id.is_empty() {
        return Err((
            axum::http::StatusCode::BAD_REQUEST,
            "LinkedIn app not configured. Set client id/secret and redirect in Settings, or see SETUP.md.".into(),
        ));
    }
    let redirect_uri = q
        .redirect_uri
        .or_else(|| db.get_setting("linkedin.redirect_uri"))
        .unwrap_or_else(|| "http://localhost:5173/linkedin/callback".into());
    let state = format!("{:x}", rand::random::<u64>());
    db.set_setting("linkedin.oauth_state", &state)
        .map_err(rusqlite_err)?;
    let scope = "openid profile email";
    let url = hunt::linkedin_auth_url(&client_id, &redirect_uri, &state, scope);
    Ok(Json(serde_json::json!({ "url": url, "state": state })))
}

#[derive(Deserialize)]
pub struct LinkedinCallback {
    pub code: String,
    pub state: Option<String>,
    pub redirect_uri: Option<String>,
}

async fn linkedin_callback(
    Extension(db): Extension<Db>,
    Json(body): Json<LinkedinCallback>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let client_id = db.get_setting("linkedin.client_id").unwrap_or_default();
    let client_secret = db.get_setting("linkedin.client_secret").unwrap_or_default();
    if client_id.is_empty() || client_secret.is_empty() {
        return Err((
            axum::http::StatusCode::BAD_REQUEST,
            "linkedin app not configured".into(),
        ));
    }
    let redirect_uri = body
        .redirect_uri
        .clone()
        .or_else(|| db.get_setting("linkedin.redirect_uri"))
        .unwrap_or_else(|| "http://localhost:5173/linkedin/callback".into());

    // Validate CSRF state if provided.
    if let Some(state) = &body.state {
        let stored = db.get_setting("linkedin.oauth_state");
        if let Some(stored) = stored {
            if stored != *state {
                return Err((axum::http::StatusCode::BAD_REQUEST, "state mismatch".into()));
            }
        }
    }

    let result = hunt::connect_linkedin(&db, &client_id, &client_secret, &redirect_uri, &body.code)
        .await
        .map_err(|e| (axum::http::StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(result))
}

async fn linkedin_status(Extension(db): Extension<Db>) -> Json<serde_json::Value> {
    let has_token = db
        .get_setting("linkedin.access_token")
        .map(|t| !t.is_empty())
        .unwrap_or(false);
    let name = db.get_setting("linkedin.member_name").unwrap_or_default();
    let configured = db
        .get_setting("linkedin.client_id")
        .map(|c| !c.is_empty())
        .unwrap_or(false);
    Json(serde_json::json!({
        "connected": has_token,
        "configured": configured,
        "member_name": name,
        "client_id": db.get_setting("linkedin.client_id").unwrap_or_default(),
    }))
}

async fn get_keywords(Extension(db): Extension<Db>) -> Json<KeywordSetting> {
    Json(KeywordSetting {
        keywords: db.get_keywords(),
    })
}

async fn put_keywords(
    Extension(db): Extension<Db>,
    Json(k): Json<KeywordSetting>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    let cleaned: Vec<String> = k
        .keywords
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    db.set_setting("keywords", &cleaned.join(", "))
        .map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "keywords saved".into(),
    }))
}

async fn get_sources(Extension(db): Extension<Db>) -> Json<KeywordSetting> {
    let raw = db
        .get_setting("sources")
        .unwrap_or_else(|| "indeed,remotive,weworkremotely,remoteok".into());
    Json(KeywordSetting {
        keywords: raw
            .split(',')
            .map(str::trim)
            .filter(|source| scraper::is_automated_source_allowed(source))
            .map(str::to_string)
            .collect(),
    })
}

async fn put_sources(
    Extension(db): Extension<Db>,
    Json(k): Json<KeywordSetting>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    let cleaned: Vec<String> = k
        .keywords
        .into_iter()
        .map(|source| source.trim().to_ascii_lowercase())
        .filter(|source| !source.is_empty())
        .collect();
    if cleaned
        .iter()
        .any(|source| !scraper::is_automated_source_allowed(source))
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "automatic discovery supports only Indeed RSS, Remotive, We Work Remotely RSS, and RemoteOK; import other listings manually".into(),
        ));
    }
    db.set_setting("sources", &cleaned.join(","))
        .map_err(rusqlite_err)?;
    Ok(Json(ApiMessage {
        message: "sources saved".into(),
    }))
}

#[derive(Deserialize)]
pub struct LinkedinSettings {
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub redirect_uri: Option<String>,
}

async fn get_linkedin_settings(Extension(db): Extension<Db>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "client_id": db.get_setting("linkedin.client_id").unwrap_or_default(),
        // Never return the secret in full.
        "client_secret_set": db.get_setting("linkedin.client_secret").map(|s| !s.is_empty()).unwrap_or(false),
        "redirect_uri": db.get_setting("linkedin.redirect_uri").unwrap_or_else(|| "http://localhost:5173/linkedin/callback".into()),
    }))
}

async fn put_linkedin_settings(
    Extension(db): Extension<Db>,
    Json(s): Json<LinkedinSettings>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    if let Some(id) = &s.client_id {
        db.set_setting("linkedin.client_id", id)
            .map_err(rusqlite_err)?;
    }
    if let Some(secret) = &s.client_secret {
        if !secret.trim().is_empty() {
            db.set_setting("linkedin.client_secret", secret)
                .map_err(rusqlite_err)?;
        }
    }
    if let Some(uri) = &s.redirect_uri {
        if !uri.trim().is_empty() {
            db.set_setting("linkedin.redirect_uri", uri)
                .map_err(rusqlite_err)?;
        }
    }
    Ok(Json(ApiMessage {
        message: "linkedin app settings saved".into(),
    }))
}

async fn scrape(
    Extension(db): Extension<Db>,
    Json(req): Json<ScrapeRequest>,
) -> Result<Json<ScrapeResponse>, (axum::http::StatusCode, String)> {
    let max_per_run: usize = db
        .get_setting("max_leads_per_run")
        .and_then(|s| s.parse().ok())
        .unwrap_or(100);
    let sources = match req.sources {
        Some(s) if !s.is_empty() => s,
        _ => db
            .get_setting("sources")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
    };
    let keywords = match req.keywords {
        Some(k) if !k.is_empty() => k,
        _ => db.get_keywords(),
    };
    if keywords.is_empty() {
        return Err((
            axum::http::StatusCode::BAD_REQUEST,
            "no keywords configured".into(),
        ));
    }
    let result = scraper::run_scrape(db, &sources, &keywords, max_per_run).await;
    Ok(Json(result))
}

#[derive(Deserialize)]
struct AutoUpdateSettings {
    enabled: Option<bool>,
    interval_mins: Option<u64>,
    threshold: Option<i64>,
}

/// High-fit auto-queue: freshly discovered leads that matched your profile and
/// were auto-added for a quick, tailored application.
async fn lead_queue(
    Extension(db): Extension<Db>,
) -> Result<Json<Vec<Lead>>, (axum::http::StatusCode, String)> {
    db.list_queued_leads().map(Json).map_err(rusqlite_err)
}

/// One-click tailored application kit (legal *review-and-confirm*). Returns the
/// real source URL to open plus the outreach copy pre-drafted from your profile.
/// You review and submit on the source site — nothing is auto-submitted.
async fn lead_apply_kit(
    Extension(db): Extension<Db>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let lead = db
        .get_lead(id)
        .map_err(rusqlite_err)?
        .ok_or((axum::http::StatusCode::NOT_FOUND, "lead not found".into()))?;
    let profile = hunt::Profile::from_db(&db);
    let outreach = hunt::generate_outreach(&lead, &profile);
    Ok(Json(serde_json::json!({
        "lead": lead,
        "apply_url": lead.url,
        "source": lead.source,
        "outreach": outreach,
        "contact": {
            "name": profile.name,
            "email": profile.email,
            "portfolio": profile.portfolio,
            "github": profile.github,
            "linkedin": profile.linkedin,
        },
    })))
}

/// Applications in the live pipeline that need a nudge right now, so you know
/// exactly who to follow up with today.
async fn applications_due(
    Extension(db): Extension<Db>,
) -> Result<Json<Vec<Application>>, (axum::http::StatusCode, String)> {
    db.list_applications_due().map(Json).map_err(rusqlite_err)
}

async fn get_auto_update_settings(Extension(db): Extension<Db>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "enabled": db.auto_pull_enabled(),
        "interval_mins": db.auto_pull_interval_mins(),
        "threshold": db.auto_queue_threshold(),
        "last_pull": db.get_last_auto_pull(),
    }))
}

async fn put_auto_update_settings(
    Extension(db): Extension<Db>,
    Json(s): Json<AutoUpdateSettings>,
) -> Result<Json<ApiMessage>, (axum::http::StatusCode, String)> {
    if let Some(enabled) = s.enabled {
        db.set_setting("auto_pull_enabled", if enabled { "1" } else { "0" })
            .map_err(rusqlite_err)?;
    }
    if let Some(mins) = s.interval_mins {
        if mins < 10 {
            return Err((
                axum::http::StatusCode::BAD_REQUEST,
                "interval must be at least 10 minutes".into(),
            ));
        }
        db.set_setting("auto_pull_interval_mins", &mins.to_string())
            .map_err(rusqlite_err)?;
    }
    if let Some(threshold) = s.threshold {
        if !(0..=100).contains(&threshold) {
            return Err((
                StatusCode::BAD_REQUEST,
                "threshold must be between 0 and 100".into(),
            ));
        }
        db.set_setting("auto_queue_threshold", &threshold.to_string())
            .map_err(rusqlite_err)?;
    }
    Ok(Json(ApiMessage {
        message: "auto-discovery settings saved".into(),
    }))
}

fn rusqlite_err(e: rusqlite::Error) -> (axum::http::StatusCode, String) {
    (
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        format!("database error: {}", e),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{to_bytes, Body};
    use axum::http::{Method, Request};
    use std::io::Write;
    use tower::ServiceExt;

    fn http_request(
        method: Method,
        uri: &str,
        token: Option<&str>,
        content_type: Option<&str>,
        body: Body,
    ) -> Request<Body> {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            builder = builder.header(axum::http::header::AUTHORIZATION, format!("Bearer {token}"));
        }
        if let Some(content_type) = content_type {
            builder = builder.header(axum::http::header::CONTENT_TYPE, content_type);
        }
        builder.body(body).unwrap()
    }

    fn create_http_test_account(db: &Db, username: &str, role: &str) -> String {
        db.register_user_with_role(username, "$test-hash", role)
            .unwrap();
        db.create_user_data(username).unwrap();
        auth::create_session(db, username).unwrap()
    }

    fn docx_with_text(text: &str) -> Vec<u8> {
        let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        archive
            .start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        write!(
            archive,
            "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:body></w:document>"
        )
        .unwrap();
        archive.finish().unwrap().into_inner()
    }

    fn multipart_resume(boundary: &str, content: &[u8]) -> Vec<u8> {
        let mut body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"resume\"; filename=\"resume.docx\"\r\nContent-Type: application/vnd.openxmlformats-officedocument.wordprocessingml.document\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(content);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        body
    }

    #[test]
    fn username_validation_accepts_good_names() {
        assert_eq!(username_error("alice"), None);
        assert_eq!(username_error("alice123"), None);
        assert_eq!(username_error("a_b-c.d"), None);
        assert_eq!(username_error("  alice  "), None);
    }

    #[test]
    fn username_validation_rejects_bad_names() {
        assert!(username_error("").is_some());
        assert!(username_error("ab").is_some());
        assert!(username_error(&"a".repeat(65)).is_some());
        assert!(username_error("al!ce").is_some());
        assert!(username_error("al ice").is_some());
        assert!(username_error("🚀").is_some());
    }

    #[test]
    fn password_validation_checks_length() {
        assert!(!password_error("password").is_some());
        assert!(password_error("short").is_some());
        assert!(password_error(&"a".repeat(129)).is_some());
    }

    #[tokio::test]
    async fn rescore_is_stable_and_refreshes_the_high_fit_queue() {
        let db = Db::new(":memory:").unwrap();
        let profile = hunt::Profile {
            name: None,
            title: None,
            email: None,
            location: None,
            rate: None,
            skills: vec!["React".into()],
            experience: None,
            availability: None,
            bio: None,
            portfolio: None,
            linkedin: None,
            github: None,
            upwork: None,
            fiverr: None,
            freelancer: None,
            twitter: None,
            website: None,
            education: None,
            certifications: None,
            preferred_categories: vec![],
            preferred_employment_types: vec![],
            preferred_locations: vec![],
            remote_preference: None,
            entry_level_ok: false,
        };
        profile.save(&db).unwrap();
        db.set_setting("auto_queue_threshold", "75").unwrap();
        let lead = NewLead {
            source: "manual".into(),
            title: "React developer".into(),
            description: "Build React applications".into(),
            url: "https://example.com/react-job".into(),
            budget: None,
            budget_min: None,
            budget_max: None,
            currency: None,
            location: None,
            technologies: Some("React".into()),
            client_name: None,
            posted_date: None,
        };
        db.insert_lead(&lead).unwrap();
        let lead_id = db.lead_id_by_url(&lead.url).unwrap().unwrap();

        let first = rescore_leads(Extension(db.clone())).await.unwrap();
        assert_eq!(first.0["updated"], 1);
        assert_eq!(db.get_lead(lead_id).unwrap().unwrap().score, 75);
        assert_eq!(db.list_queued_leads().unwrap()[0].id, lead_id);

        let second = rescore_leads(Extension(db.clone())).await.unwrap();
        assert_eq!(second.0["updated"], 0);
        assert_eq!(db.get_lead(lead_id).unwrap().unwrap().score, 75);
        assert_eq!(db.list_queued_leads().unwrap()[0].id, lead_id);

        let changed_profile = hunt::Profile {
            skills: vec![],
            ..profile
        };
        let _updated = put_profile(Extension(db.clone()), Json(changed_profile))
            .await
            .unwrap();
        assert!(db.get_lead(lead_id).unwrap().unwrap().score < 75);
        assert!(db.list_queued_leads().unwrap().is_empty());
    }

    #[tokio::test]
    async fn manual_import_validates_urls_and_reports_duplicates() {
        let db = Db::new(":memory:").unwrap();
        let invalid = import_lead_url(
            Extension(db.clone()),
            Json(ImportRequest {
                url: "javascript:alert(1)".into(),
            }),
        )
        .await
        .unwrap_err();
        assert_eq!(invalid.0, StatusCode::BAD_REQUEST);

        let request = || {
            Json(ImportRequest {
                url: " HTTPS://Example.com/jobs/1#details ".into(),
            })
        };
        assert!(import_lead_url(Extension(db.clone()), request())
            .await
            .is_ok());
        let duplicate = import_lead_url(Extension(db), request()).await.unwrap_err();
        assert_eq!(duplicate.0, StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn automatic_source_settings_reject_manual_only_sources() {
        let db = Db::new(":memory:").unwrap();
        let error = put_sources(
            Extension(db),
            Json(KeywordSetting {
                keywords: vec!["indeed".into(), "fiverr".into()],
            }),
        )
        .await
        .unwrap_err();
        assert_eq!(error.0, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn lead_edit_validates_urls_and_prevents_duplicate_urls() {
        let db = Db::new(":memory:").unwrap();
        let lead = NewLead {
            source: "manual".into(),
            title: "React developer".into(),
            description: "Build React applications".into(),
            url: "https://example.com/react-job".into(),
            budget: None,
            budget_min: None,
            budget_max: None,
            currency: None,
            location: None,
            technologies: Some("React".into()),
            client_name: None,
            posted_date: None,
        };
        db.insert_lead(&lead).unwrap();
        let lead_id = db.lead_id_by_url(&lead.url).unwrap().unwrap();
        let mut other = lead.clone();
        other.url = "https://example.com/other-job".into();
        db.insert_lead(&other).unwrap();

        let update = UpdateLead {
            title: "  Updated   React Engineer ".into(),
            description: "  Build and maintain interfaces ".into(),
            url: "https://example.com/other-job".into(),
            budget: None,
            location: None,
            technologies: None,
            client_name: None,
            posted_date: None,
        };
        let duplicate = update_lead(Extension(db.clone()), Path(lead_id), Json(update.clone()))
            .await
            .unwrap_err();
        assert_eq!(duplicate.0, StatusCode::CONFLICT);

        let invalid = UpdateLead {
            url: "javascript:alert(1)".into(),
            ..update.clone()
        };
        let invalid = update_lead(Extension(db.clone()), Path(lead_id), Json(invalid))
            .await
            .unwrap_err();
        assert_eq!(invalid.0, StatusCode::BAD_REQUEST);

        let valid = UpdateLead {
            url: "https://example.com/updated-job#details".into(),
            ..update
        };
        let _ = update_lead(Extension(db.clone()), Path(lead_id), Json(valid))
            .await
            .unwrap();
        let stored = db.get_lead(lead_id).unwrap().unwrap();
        assert_eq!(stored.title, "Updated React Engineer");
        assert_eq!(stored.url, "https://example.com/updated-job");
    }

    #[tokio::test]
    async fn metadata_normalizes_employment_and_freshness_controls_the_queue() {
        let db = Db::new(":memory:").unwrap();
        let profile = hunt::Profile {
            skills: vec!["React".into()],
            ..hunt::Profile::from_db(&db)
        };
        profile.save(&db).unwrap();
        db.set_setting("auto_queue_threshold", "75").unwrap();
        let lead = NewLead {
            source: "manual".into(),
            title: "React developer".into(),
            description: "Build React applications".into(),
            url: "https://example.com/react-job".into(),
            budget: None,
            budget_min: None,
            budget_max: None,
            currency: None,
            location: Some("Remote".into()),
            technologies: Some("React".into()),
            client_name: None,
            posted_date: None,
        };
        db.insert_lead(&lead).unwrap();
        let lead_id = db.lead_id_by_url(&lead.url).unwrap().unwrap();
        hunt::rescore_leads(&db, &profile, 75).unwrap();
        assert_eq!(db.list_queued_leads().unwrap().len(), 1);

        let _ = update_opportunity_metadata(
            Extension(db.clone()),
            Path(lead_id),
            Json(OpportunityMetadataRequest {
                employment_type: Some("Full Time".into()),
                location_scope: Some("REMOTE".into()),
                expiry_date: None,
                verification_status: Some("source_verified".into()),
                original_source_url: None,
            }),
        )
        .await
        .unwrap();
        let metadata = db.get_opportunity_metadata_record(lead_id).unwrap();
        assert_eq!(metadata.employment_type.as_deref(), Some("full_time"));
        assert_eq!(metadata.location_scope.as_deref(), Some("remote"));
        assert_eq!(metadata.verification_status, "source_verified");

        let _ = update_opportunity_freshness(
            Extension(db.clone()),
            Path(lead_id),
            Json(FreshnessCheckRequest {
                availability_status: "expired".into(),
            }),
        )
        .await
        .unwrap();
        assert!(db.list_queued_leads().unwrap().is_empty());
        let metadata = db.get_opportunity_metadata_record(lead_id).unwrap();
        assert_eq!(metadata.verification_status, "source_verified");
        assert_eq!(metadata.review_status, "active");
        assert_eq!(metadata.availability_override.as_deref(), Some("expired"));

        let invalid = update_opportunity_metadata(
            Extension(db),
            Path(lead_id),
            Json(OpportunityMetadataRequest {
                employment_type: Some("made up".into()),
                location_scope: None,
                expiry_date: None,
                verification_status: None,
                original_source_url: None,
            }),
        )
        .await
        .unwrap_err();
        assert_eq!(invalid.0, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn application_status_and_history_endpoints_are_validated() {
        let db = Db::new(":memory:").unwrap();
        let lead = NewLead {
            source: "manual".into(),
            title: "React developer".into(),
            description: "Build React applications".into(),
            url: "https://example.com/react-job".into(),
            budget: None,
            budget_min: None,
            budget_max: None,
            currency: None,
            location: None,
            technologies: Some("React".into()),
            client_name: None,
            posted_date: None,
        };
        db.insert_lead(&lead).unwrap();
        let lead_id = db.lead_id_by_url(&lead.url).unwrap().unwrap();
        let app_id = db
            .add_application(&NewApplication {
                lead_id,
                client_id: None,
                company: None,
                contact: None,
                notes: None,
                status: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            })
            .unwrap();
        let invalid = update_application(
            Extension(db.clone()),
            Path(app_id),
            Json(ApplicationUpdate {
                status: Some("made_up".into()),
                applied_at: None,
                replied_at: None,
                interviewed_at: None,
                offered_at: None,
                hired_at: None,
                company: None,
                contact: None,
                next_scheduled: None,
                notes: None,
                follow_up: false,
                interview_date: None,
                outcome: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            }),
        )
        .await
        .unwrap_err();
        assert_eq!(invalid.0, StatusCode::BAD_REQUEST);
        let history = application_history(Extension(db), Path(app_id))
            .await
            .unwrap();
        assert_eq!(history.0.len(), 1);
        assert_eq!(history.0[0].event_type, "created");
    }

    #[tokio::test]
    async fn follow_up_dates_are_validated_and_normalized() {
        let db = Db::new(":memory:").unwrap();
        let lead = NewLead {
            source: "manual".into(),
            title: "React developer".into(),
            description: "Build React applications".into(),
            url: "https://example.com/follow-up-date".into(),
            budget: None,
            budget_min: None,
            budget_max: None,
            currency: None,
            location: None,
            technologies: None,
            client_name: None,
            posted_date: None,
        };
        db.insert_lead(&lead).unwrap();
        let lead_id = db.lead_id_by_url(&lead.url).unwrap().unwrap();
        let app_id = db
            .add_application(&NewApplication {
                lead_id,
                client_id: None,
                company: None,
                contact: None,
                notes: None,
                status: Some("applied".into()),
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            })
            .unwrap();
        let invalid = update_application(
            Extension(db.clone()),
            Path(app_id),
            Json(ApplicationUpdate {
                status: None,
                applied_at: None,
                replied_at: None,
                interviewed_at: None,
                offered_at: None,
                hired_at: None,
                company: None,
                contact: None,
                next_scheduled: Some("next Friday".into()),
                notes: None,
                follow_up: false,
                interview_date: None,
                outcome: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            }),
        )
        .await
        .unwrap_err();
        assert_eq!(invalid.0, StatusCode::BAD_REQUEST);

        let _ = update_application(
            Extension(db.clone()),
            Path(app_id),
            Json(ApplicationUpdate {
                status: None,
                applied_at: None,
                replied_at: None,
                interviewed_at: None,
                offered_at: None,
                hired_at: None,
                company: None,
                contact: None,
                next_scheduled: Some("2026-07-14T09:30".into()),
                notes: None,
                follow_up: false,
                interview_date: None,
                outcome: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            }),
        )
        .await
        .unwrap();
        assert_eq!(
            db.get_application(app_id)
                .unwrap()
                .unwrap()
                .next_scheduled
                .as_deref(),
            Some("2026-07-14 09:30:00")
        );
    }

    #[tokio::test]
    async fn converting_a_lead_to_a_client_marks_it_won_idempotently() {
        let db = Db::new(":memory:").unwrap();
        let lead = NewLead {
            source: "manual".into(),
            title: "React developer".into(),
            description: "Build React applications".into(),
            url: "https://example.com/client-conversion".into(),
            budget: None,
            budget_min: None,
            budget_max: None,
            currency: None,
            location: None,
            technologies: Some("React".into()),
            client_name: Some("Acme".into()),
            posted_date: None,
        };
        db.insert_lead(&lead).unwrap();
        let lead_id = db.lead_id_by_url(&lead.url).unwrap().unwrap();

        let _ = to_client(Extension(db.clone()), Path(lead_id))
            .await
            .unwrap();
        let _ = to_client(Extension(db.clone()), Path(lead_id))
            .await
            .unwrap();

        assert_eq!(db.get_lead(lead_id).unwrap().unwrap().status, "won");
        let clients = db.list_clients(None).unwrap();
        assert_eq!(clients.len(), 1);
        assert_eq!(clients[0].lead_id, Some(lead_id));
    }

    #[tokio::test]
    async fn client_crud_reports_missing_records_and_preserves_updates() {
        let db = Db::new(":memory:").unwrap();
        let _ = add_client(
            Extension(db.clone()),
            Json(NewClient {
                lead_id: None,
                name: "Acme".into(),
                email: None,
                company: Some("Acme Ltd".into()),
                country: None,
                website: None,
                whatsapp: None,
                source: Some("manual".into()),
                linkedin: None,
                past_work: None,
                preferences: None,
            }),
        )
        .await
        .unwrap();
        let client = db.list_clients(None).unwrap().remove(0);
        assert_eq!(
            get_client(Extension(db.clone()), Path(client.id))
                .await
                .unwrap()
                .0
                .name,
            "Acme"
        );

        let mut updated = client;
        updated.name = "Acme Updated".into();
        let _ = update_client(
            Extension(db.clone()),
            Path(updated.id),
            Json(updated.clone()),
        )
        .await
        .unwrap();
        assert_eq!(
            db.get_client(updated.id).unwrap().unwrap().name,
            "Acme Updated"
        );

        let _ = remove_client(Extension(db.clone()), Path(updated.id))
            .await
            .unwrap();
        assert!(get_client(Extension(db.clone()), Path(updated.id))
            .await
            .is_err());
        assert_eq!(
            remove_client(Extension(db), Path(updated.id))
                .await
                .unwrap_err()
                .0,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn list_leads_applies_opportunity_filters() {
        let db = Db::new(":memory:").unwrap();
        let remote = NewLead {
            source: "manual".into(),
            title: "Remote freelance Python developer".into(),
            description: "Build Python APIs".into(),
            url: "https://example.com/remote-python".into(),
            budget: None,
            budget_min: None,
            budget_max: None,
            currency: None,
            location: Some("Remote".into()),
            technologies: Some("Python".into()),
            client_name: None,
            posted_date: None,
        };
        db.insert_lead(&remote).unwrap();
        let remote_id = db.lead_id_by_url(&remote.url).unwrap().unwrap();
        db.update_lead_score(remote_id, 85).unwrap();
        db.set_opportunity_metadata(
            remote_id,
            Some("freelance"),
            Some("remote"),
            None,
            "source_verified",
            None,
        )
        .unwrap();

        let local = NewLead {
            url: "https://example.com/local-python".into(),
            location: Some("Kathmandu".into()),
            title: "Python developer".into(),
            ..remote.clone()
        };
        db.insert_lead(&local).unwrap();
        let results = list_leads(
            Extension(db.clone()),
            Query(LeadQuery {
                source: None,
                status: None,
                q: None,
                limit: None,
                location_scope: Some("remote".into()),
                location: Some("remote".into()),
                employment_type: Some("freelance".into()),
                verification_status: Some("source_verified".into()),
                min_score: Some(80),
            }),
        )
        .await
        .unwrap();
        assert_eq!(results.0.len(), 1);
        assert_eq!(results.0[0].id, remote_id);

        let invalid_scope = list_leads(
            Extension(db),
            Query(LeadQuery {
                source: None,
                status: None,
                q: None,
                limit: None,
                location_scope: Some("moon".into()),
                location: None,
                employment_type: None,
                verification_status: None,
                min_score: None,
            }),
        )
        .await;
        assert!(matches!(invalid_scope, Err((StatusCode::BAD_REQUEST, _))));
    }

    #[tokio::test]
    async fn http_auth_and_user_data_are_isolated() {
        let id = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
        let dir = std::env::temp_dir().join(format!("leadgen-http-isolation-{id}"));
        std::fs::create_dir_all(&dir).unwrap();
        crate::db::set_user_data_dir(dir.to_str().unwrap());
        let db = Db::new(dir.join("central.db").to_str().unwrap()).unwrap();
        let admin_name = format!("admin-{id}");
        let alice_name = format!("candidate.name-{id}");
        let bob_name = format!("candidate_name-{id}");
        let admin_token = create_http_test_account(&db, &admin_name, "admin");
        let alice_token = create_http_test_account(&db, &alice_name, "user");
        let bob_token = create_http_test_account(&db, &bob_name, "user");
        let app = router(db);

        let unauthenticated = app
            .clone()
            .oneshot(http_request(
                Method::GET,
                "/leads",
                None,
                None,
                Body::empty(),
            ))
            .await
            .unwrap();
        assert_eq!(unauthenticated.status(), StatusCode::UNAUTHORIZED);

        let admin_request = app
            .clone()
            .oneshot(http_request(
                Method::GET,
                "/admin/users",
                Some(&alice_token),
                None,
                Body::empty(),
            ))
            .await
            .unwrap();
        assert_eq!(admin_request.status(), StatusCode::FORBIDDEN);

        let admin_request = app
            .clone()
            .oneshot(http_request(
                Method::GET,
                "/admin/users",
                Some(&admin_token),
                None,
                Body::empty(),
            ))
            .await
            .unwrap();
        assert_eq!(admin_request.status(), StatusCode::OK);

        let last_admin = app
            .clone()
            .oneshot(http_request(
                Method::PUT,
                &format!("/admin/users/{admin_name}/role"),
                Some(&admin_token),
                Some("application/json"),
                Body::from(r#"{"role":"user"}"#),
            ))
            .await
            .unwrap();
        assert_eq!(last_admin.status(), StatusCode::CONFLICT);

        let lead = serde_json::json!({
            "source": "manual",
            "title": "Private Alice opportunity",
            "description": "A Rust role visible only to Alice",
            "url": format!("https://example.com/{id}"),
            "budget": null,
            "budget_min": null,
            "budget_max": null,
            "currency": null,
            "location": null,
            "technologies": "Rust",
            "client_name": null,
            "posted_date": null
        });
        let inserted = app
            .clone()
            .oneshot(http_request(
                Method::POST,
                "/leads",
                Some(&alice_token),
                Some("application/json"),
                Body::from(lead.to_string()),
            ))
            .await
            .unwrap();
        assert!(inserted.status().is_success());

        let alice_leads = app
            .clone()
            .oneshot(http_request(
                Method::GET,
                "/leads",
                Some(&alice_token),
                None,
                Body::empty(),
            ))
            .await
            .unwrap();
        let alice_bytes = to_bytes(alice_leads.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let alice_leads: Vec<Lead> = serde_json::from_slice(&alice_bytes).unwrap();
        assert_eq!(alice_leads.len(), 1);
        assert_eq!(alice_leads[0].title, "Private Alice opportunity");

        let profile = serde_json::json!({
            "name": "Candidate",
            "title": "Rust developer",
            "skills": ["Rust"],
            "preferred_categories": ["Software"],
            "preferred_employment_types": ["full_time"],
            "preferred_locations": [],
            "remote_preference": "remote",
            "entry_level_ok": false
        });
        let saved_profile = app
            .clone()
            .oneshot(http_request(
                Method::PUT,
                "/profile",
                Some(&alice_token),
                Some("application/json"),
                Body::from(profile.to_string()),
            ))
            .await
            .unwrap();
        assert_eq!(saved_profile.status(), StatusCode::OK);
        let loaded_profile = app
            .clone()
            .oneshot(http_request(
                Method::GET,
                "/profile",
                Some(&alice_token),
                None,
                Body::empty(),
            ))
            .await
            .unwrap();
        let loaded_profile = to_bytes(loaded_profile.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let loaded_profile: serde_json::Value = serde_json::from_slice(&loaded_profile).unwrap();
        assert_eq!(loaded_profile["skills"], serde_json::json!(["Rust"]));

        let recommendation = app
            .clone()
            .oneshot(http_request(
                Method::GET,
                &format!("/leads/{}/match", alice_leads[0].id),
                Some(&alice_token),
                None,
                Body::empty(),
            ))
            .await
            .unwrap();
        assert_eq!(recommendation.status(), StatusCode::OK);

        let application = serde_json::json!({
            "lead_id": alice_leads[0].id,
            "company": "Example employer",
            "notes": "Tracked through the HTTP workflow"
        });
        let added_application = app
            .clone()
            .oneshot(http_request(
                Method::POST,
                "/applications",
                Some(&alice_token),
                Some("application/json"),
                Body::from(application.to_string()),
            ))
            .await
            .unwrap();
        assert_eq!(added_application.status(), StatusCode::OK);
        let alice_applications = app
            .clone()
            .oneshot(http_request(
                Method::GET,
                "/applications",
                Some(&alice_token),
                None,
                Body::empty(),
            ))
            .await
            .unwrap();
        let alice_applications = to_bytes(alice_applications.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let alice_applications: Vec<Application> =
            serde_json::from_slice(&alice_applications).unwrap();
        assert_eq!(alice_applications.len(), 1);
        let alice_history = app
            .clone()
            .oneshot(http_request(
                Method::GET,
                &format!("/applications/{}/history", alice_applications[0].id),
                Some(&alice_token),
                None,
                Body::empty(),
            ))
            .await
            .unwrap();
        assert_eq!(alice_history.status(), StatusCode::OK);

        let bob_leads = app
            .clone()
            .oneshot(http_request(
                Method::GET,
                "/leads",
                Some(&bob_token),
                None,
                Body::empty(),
            ))
            .await
            .unwrap();
        let bob_bytes = to_bytes(bob_leads.into_body(), 1024 * 1024).await.unwrap();
        let bob_leads: Vec<Lead> = serde_json::from_slice(&bob_bytes).unwrap();
        assert!(bob_leads.is_empty());

        let bob_applications = app
            .clone()
            .oneshot(http_request(
                Method::GET,
                "/applications",
                Some(&bob_token),
                None,
                Body::empty(),
            ))
            .await
            .unwrap();
        let bob_applications = to_bytes(bob_applications.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let bob_applications: Vec<Application> = serde_json::from_slice(&bob_applications).unwrap();
        assert!(bob_applications.is_empty());
        let other_user_history = app
            .oneshot(http_request(
                Method::GET,
                &format!("/applications/{}/history", alice_applications[0].id),
                Some(&bob_token),
                None,
                Body::empty(),
            ))
            .await
            .unwrap();
        assert_eq!(other_user_history.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn resume_upload_limits_and_review_workflow_are_enforced_over_http() {
        let id = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
        let dir = std::env::temp_dir().join(format!("leadgen-http-resume-{id}"));
        std::fs::create_dir_all(&dir).unwrap();
        crate::db::set_user_data_dir(dir.to_str().unwrap());
        let db = Db::new(dir.join("central.db").to_str().unwrap()).unwrap();
        let token = create_http_test_account(&db, &format!("resume-{id}"), "user");
        let app = router(db);
        let boundary = "leadgen-test-boundary";
        let content_type = format!("multipart/form-data; boundary={boundary}");

        let uploaded = app
            .clone()
            .oneshot(http_request(
                Method::POST,
                "/resumes",
                Some(&token),
                Some(&content_type),
                Body::from(multipart_resume(boundary, &docx_with_text("Rust React"))),
            ))
            .await
            .unwrap();
        assert_eq!(uploaded.status(), StatusCode::OK);
        let uploaded_bytes = to_bytes(uploaded.into_body(), 1024 * 1024).await.unwrap();
        let resume: Resume = serde_json::from_slice(&uploaded_bytes).unwrap();

        let applied_before_confirmation = app
            .clone()
            .oneshot(http_request(
                Method::POST,
                &format!("/resumes/{}/apply-to-profile", resume.id),
                Some(&token),
                Some("application/json"),
                Body::from("{}"),
            ))
            .await
            .unwrap();
        assert_eq!(
            applied_before_confirmation.status(),
            StatusCode::BAD_REQUEST
        );

        let review = serde_json::json!({
            "skills": ["Rust", "React"],
            "confirmed": false
        });
        let reviewed = app
            .clone()
            .oneshot(http_request(
                Method::PUT,
                &format!("/resumes/{}/review", resume.id),
                Some(&token),
                Some("application/json"),
                Body::from(review.to_string()),
            ))
            .await
            .unwrap();
        assert_eq!(reviewed.status(), StatusCode::OK);

        let confirmation = serde_json::json!({
            "skills": ["Rust", "React"],
            "confirmed": true
        });
        let confirmed = app
            .clone()
            .oneshot(http_request(
                Method::PUT,
                &format!("/resumes/{}/review", resume.id),
                Some(&token),
                Some("application/json"),
                Body::from(confirmation.to_string()),
            ))
            .await
            .unwrap();
        assert_eq!(confirmed.status(), StatusCode::OK);
        let applied = app
            .clone()
            .oneshot(http_request(
                Method::POST,
                &format!("/resumes/{}/apply-to-profile", resume.id),
                Some(&token),
                Some("application/json"),
                Body::from("{}"),
            ))
            .await
            .unwrap();
        assert_eq!(applied.status(), StatusCode::OK);

        let malformed = app
            .clone()
            .oneshot(http_request(
                Method::POST,
                "/resumes",
                Some(&token),
                Some(&content_type),
                Body::from(multipart_resume(boundary, b"not a DOCX archive")),
            ))
            .await
            .unwrap();
        assert_eq!(malformed.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let oversized_file = vec![b'x'; MAX_RESUME_BYTES + 1];
        let oversized_upload = app
            .clone()
            .oneshot(http_request(
                Method::POST,
                "/resumes",
                Some(&token),
                Some(&content_type),
                Body::from(multipart_resume(boundary, &oversized_file)),
            ))
            .await
            .unwrap();
        assert_eq!(oversized_upload.status(), StatusCode::PAYLOAD_TOO_LARGE);

        let oversized_request = vec![b'x'; MAX_RESUME_BYTES + MAX_RESUME_MULTIPART_OVERHEAD + 1];
        let oversized_body = app
            .oneshot(http_request(
                Method::POST,
                "/resumes",
                Some(&token),
                Some(&content_type),
                Body::from(multipart_resume(boundary, &oversized_request)),
            ))
            .await
            .unwrap();
        assert_eq!(oversized_body.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[tokio::test]
    async fn register_first_user_admin_and_recovery_flow() {
        let dir = std::env::temp_dir().join(format!(
            "leadgen-api-auth-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        crate::db::set_user_data_dir(dir.to_str().unwrap());
        let central_path = dir.join("central.db");
        let legacy_login_hash = auth::LoginThrottle::subject_hash("login", "legacy-subject");
        {
            let conn = rusqlite::Connection::open(&central_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE auth_failures (
                     scope TEXT NOT NULL CHECK(scope IN ('login', 'recovery')),
                     subject_hash TEXT NOT NULL,
                     attempted_at INTEGER NOT NULL
                 );
                 CREATE INDEX idx_auth_failures_subject_time
                     ON auth_failures(scope, subject_hash, attempted_at);
                 CREATE INDEX idx_auth_failures_time ON auth_failures(attempted_at);",
            )
            .unwrap();
            conn.execute(
                "INSERT INTO auth_failures (scope, subject_hash, attempted_at)
                 VALUES ('login', ?1, ?2)",
                rusqlite::params![legacy_login_hash, chrono::Utc::now().timestamp()],
            )
            .unwrap();
        }
        let db = Db::new(central_path.to_str().unwrap()).unwrap();

        let first = register(
            State(db.clone()),
            Json(RegisterRequest {
                username: "admin1".into(),
                password: "password123".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(first.0["role"], "admin");
        assert_eq!(
            db.count_auth_failures(
                "login",
                &legacy_login_hash,
                chrono::Utc::now().timestamp() - 900,
            )
            .unwrap(),
            1
        );
        assert_eq!(
            db.count_auth_failures(
                "register",
                &auth::LoginThrottle::subject_hash("register", "admin1"),
                chrono::Utc::now().timestamp() - 900,
            )
            .unwrap(),
            1
        );

        let second = register(
            State(db.clone()),
            Json(RegisterRequest {
                username: "member1".into(),
                password: "password123".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(second.0["role"], "user");

        for _ in 0..12 {
            let unknown = login(
                State(db.clone()),
                Json(LoginRequest {
                    username: "unknown-account".into(),
                    password: "wrong-password".into(),
                }),
            )
            .await;
            assert!(matches!(unknown, Err((StatusCode::UNAUTHORIZED, _))));
        }
        assert_eq!(
            db.count_auth_failures(
                "login",
                &auth::LoginThrottle::subject_hash("login", "unknown-account"),
                chrono::Utc::now().timestamp() - 900,
            )
            .unwrap(),
            0
        );

        for _ in 0..10 {
            let failed = login(
                State(db.clone()),
                Json(LoginRequest {
                    username: "member1".into(),
                    password: "wrong-password".into(),
                }),
            )
            .await;
            assert!(matches!(failed, Err((StatusCode::UNAUTHORIZED, _))));
        }
        let blocked = login(
            State(db.clone()),
            Json(LoginRequest {
                username: "member1".into(),
                password: "password123".into(),
            }),
        )
        .await;
        assert!(matches!(blocked, Err((StatusCode::TOO_MANY_REQUESTS, _))));
        auth::LoginThrottle::reset(&db, "login", "member1").unwrap();
        let successful_login = login(
            State(db.clone()),
            Json(LoginRequest {
                username: "member1".into(),
                password: "password123".into(),
            }),
        )
        .await
        .unwrap();
        let original_token = second.0["token"].as_str().unwrap().to_string();
        let successful_login_token = successful_login.0["token"].as_str().unwrap().to_string();
        assert!(!auth::LoginThrottle::is_blocked(
            &db,
            "login",
            "member1",
            chrono::Utc::now().timestamp(),
        )
        .unwrap());

        let another_old_token = auth::create_session(&db, "member1").unwrap();
        let incorrect_current_password = change_password(
            State(db.clone()),
            Extension(CurrentUsername("member1".into())),
            Json(ChangePasswordRequest {
                current_password: "incorrect-password".into(),
                new_password: "changed-password".into(),
            }),
        )
        .await;
        assert!(matches!(
            incorrect_current_password,
            Err((StatusCode::FORBIDDEN, _))
        ));
        assert_eq!(
            auth::username_for_token(&db, &original_token).as_deref(),
            Some("member1")
        );
        let changed = change_password(
            State(db.clone()),
            Extension(CurrentUsername("member1".into())),
            Json(ChangePasswordRequest {
                current_password: "password123".into(),
                new_password: "changed-password".into(),
            }),
        )
        .await
        .unwrap();
        let replacement_token = changed.0["token"].as_str().unwrap().to_string();
        assert!(db.session_username(&original_token).is_none());
        assert!(db.session_username(&successful_login_token).is_none());
        assert!(db.session_username(&another_old_token).is_none());
        assert_eq!(
            auth::username_for_token(&db, &replacement_token).as_deref(),
            Some("member1")
        );

        // Generate a recovery key and verify password reset also rotates sessions.
        let rec = create_recovery_key(
            State(db.clone()),
            Extension(CurrentUsername("member1".into())),
        )
        .await
        .unwrap();
        let key = rec.0["recovery_key"].as_str().unwrap().to_string();
        for _ in 0..10 {
            let failed_recovery = recover_password(
                State(db.clone()),
                Json(RecoverPasswordRequest {
                    username: "member1".into(),
                    recovery_key: "invalid-recovery-key".into(),
                    new_password: "newpassword123".into(),
                }),
            )
            .await;
            assert!(matches!(
                failed_recovery,
                Err((StatusCode::UNAUTHORIZED, _))
            ));
        }
        let blocked_recovery = recover_password(
            State(db.clone()),
            Json(RecoverPasswordRequest {
                username: "member1".into(),
                recovery_key: key.clone(),
                new_password: "newpassword123".into(),
            }),
        )
        .await;
        assert!(matches!(
            blocked_recovery,
            Err((StatusCode::TOO_MANY_REQUESTS, _))
        ));
        auth::LoginThrottle::reset(&db, "recovery", "member1").unwrap();

        let recovered = recover_password(
            State(db.clone()),
            Json(RecoverPasswordRequest {
                username: "member1".into(),
                recovery_key: key.clone(),
                new_password: "newpassword123".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(recovered.0["username"], "member1");
        let recovery_token = recovered.0["token"].as_str().unwrap().to_string();
        assert!(db.session_username(&replacement_token).is_none());
        assert_eq!(
            auth::username_for_token(&db, &recovery_token).as_deref(),
            Some("member1")
        );

        // Recovery key is single-use
        assert!(recover_password(
            State(db.clone()),
            Json(RecoverPasswordRequest {
                username: "member1".into(),
                recovery_key: key,
                new_password: "anotherpassword".into(),
            }),
        )
        .await
        .is_err());

        // Login works with the password set by the recovery flow.
        assert!(login(
            State(db.clone()),
            Json(LoginRequest {
                username: "member1".into(),
                password: "changed-password".into(),
            }),
        )
        .await
        .is_err());
        let logged = login(
            State(db.clone()),
            Json(LoginRequest {
                username: "member1".into(),
                password: "newpassword123".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(logged.0["role"], "user");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn resume_application_requires_confirmed_review() {
        let db = Db::new(":memory:").unwrap();
        let mut lead = hunt::lead_from_url("https://example.com/rust-job");
        lead.title = "Rust developer".into();
        lead.description = "Build Rust services".into();
        lead.technologies = Some("Rust".into());
        db.insert_lead(&lead).unwrap();
        let lead_id = db.lead_id_by_url(&lead.url).unwrap().unwrap();

        let extracted = serde_json::json!({
            "skills": ["Rust"],
            "review_required": true
        });
        let id = db
            .insert_resume(
                "candidate.pdf",
                "application/pdf",
                b"%PDF-1.4",
                "Rust",
                &extracted,
            )
            .unwrap();

        for status in ["extracted", "reviewed", "rejected"] {
            db.update_resume_review(id, status, &extracted).unwrap();
            let result = apply_resume_to_profile(Extension(db.clone()), Path(id), None).await;
            assert!(
                matches!(result, Err((StatusCode::BAD_REQUEST, _))),
                "resume status {status} must not be applied"
            );
            assert!(hunt::Profile::from_db(&db).skills.is_empty());
        }

        let confirmed = serde_json::json!({
            "skills": ["Rust"],
            "review_required": false
        });
        db.update_resume_review(id, "confirmed", &confirmed)
            .unwrap();
        let applied = apply_resume_to_profile(Extension(db.clone()), Path(id), None)
            .await
            .unwrap();
        assert_eq!(applied.0.skills, vec!["Rust"]);
        assert!(db.get_lead(lead_id).unwrap().unwrap().score > 0);
    }

    #[tokio::test]
    async fn resume_review_and_apply_to_profile_preserves_existing_data() {
        let db = Db::new(":memory:").unwrap();
        let initial = hunt::Profile {
            name: Some("Sita".into()),
            title: None,
            email: None,
            location: Some("Kathmandu".into()),
            rate: None,
            skills: vec!["Rust".into()],
            experience: None,
            availability: None,
            bio: None,
            portfolio: None,
            linkedin: None,
            github: None,
            upwork: None,
            fiverr: None,
            freelancer: None,
            twitter: None,
            website: None,
            education: Some("BCA, Tribhuvan University".into()),
            certifications: None,
            preferred_categories: vec!["Backend".into()],
            preferred_employment_types: vec!["full_time".into()],
            preferred_locations: vec!["Kathmandu".into(), "Remote".into()],
            remote_preference: Some("hybrid".into()),
            entry_level_ok: true,
        };
        initial.save(&db).unwrap();

        let extracted = hunt::structure_resume_text(
            "Sita Rai\nBCA Student\nBuilt LeadGen project in Python and React\nAWS Certified",
        );
        let id = db
            .insert_resume("cv.pdf", "application/pdf", b"%PDF-1.4", "text", &extracted)
            .unwrap();

        let reviewed = review_resume(
            Extension(db.clone()),
            Path(id),
            Json(ResumeReviewRequest {
                skills: vec!["Python".into(), "React".into(), "rust".into()],
                education: vec!["Bachelor of Computer Applications".into()],
                experience: vec!["Backend Intern at Tech Nepal".into()],
                certifications: vec!["AWS Cloud Practitioner".into()],
                projects: vec!["LeadGen Career System".into()],
                summary: Some("Final-year BCA candidate".into()),
                confirmed: true,
            }),
        )
        .await
        .unwrap();
        assert_eq!(reviewed.0.status, "confirmed");
        assert_eq!(
            reviewed.0.extracted_json.unwrap()["review_required"].as_bool(),
            Some(false)
        );

        let applied = apply_resume_to_profile(
            Extension(db.clone()),
            Path(id),
            Some(Json(ApplyResumeRequest { overwrite: false })),
        )
        .await
        .unwrap();
        assert_eq!(applied.0.skills, vec!["Rust", "Python", "React"]);
        // Existing confirmed education is preserved when overwrite=false
        assert_eq!(
            applied.0.education.as_deref(),
            Some("BCA, Tribhuvan University")
        );
        assert_eq!(
            applied.0.experience.as_deref(),
            Some("Backend Intern at Tech Nepal")
        );
        assert_eq!(applied.0.preferred_categories, vec!["Backend"]);
        assert!(applied.0.entry_level_ok);
    }
}

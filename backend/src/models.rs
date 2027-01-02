use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lead {
    pub id: i64,
    pub source: String,
    pub title: String,
    pub description: String,
    pub url: String,
    pub budget: Option<String>,
    pub budget_min: Option<f64>,
    pub budget_max: Option<f64>,
    pub currency: Option<String>,
    pub location: Option<String>,
    pub technologies: Option<String>,
    pub client_name: Option<String>,
    pub posted_date: Option<String>,
    pub status: String,
    pub score: i64,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewLead {
    pub source: String,
    pub title: String,
    pub description: String,
    pub url: String,
    pub budget: Option<String>,
    pub budget_min: Option<f64>,
    pub budget_max: Option<f64>,
    pub currency: Option<String>,
    pub location: Option<String>,
    pub technologies: Option<String>,
    pub client_name: Option<String>,
    pub posted_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateLead {
    pub title: String,
    pub description: String,
    pub url: String,
    pub budget: Option<String>,
    pub location: Option<String>,
    pub technologies: Option<String>,
    pub client_name: Option<String>,
    pub posted_date: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LeadFilters<'a> {
    pub source: Option<&'a str>,
    pub status: Option<&'a str>,
    pub query: Option<&'a str>,
    pub location_scope: Option<&'a str>,
    pub location: Option<&'a str>,
    pub employment_type: Option<&'a str>,
    pub verification_status: Option<&'a str>,
    pub min_score: Option<i64>,
    pub limit: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Client {
    pub id: i64,
    pub lead_id: Option<i64>,
    pub name: String,
    pub email: Option<String>,
    pub company: Option<String>,
    pub country: Option<String>,
    pub website: Option<String>,
    pub whatsapp: Option<String>,
    pub source: Option<String>,
    pub linkedin: Option<String>,
    pub past_work: Option<String>,
    pub preferences: Option<String>,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewClient {
    pub lead_id: Option<i64>,
    pub name: String,
    pub email: Option<String>,
    pub company: Option<String>,
    pub country: Option<String>,
    pub website: Option<String>,
    pub whatsapp: Option<String>,
    pub source: Option<String>,
    pub linkedin: Option<String>,
    pub past_work: Option<String>,
    pub preferences: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stats {
    pub total_leads: i64,
    pub new_leads: i64,
    pub applied_leads: i64,
    pub won_leads: i64,
    pub total_clients: i64,
    pub active_clients: i64,
    pub total_applications: i64,
    pub interviewed: i64,
    pub hired: i64,
    pub by_source: Vec<SourceCount>,
    pub top_technologies: Vec<TechCount>,
    pub due_applications: i64,
    pub status_distribution: Vec<ApplicationStatusCount>,
    pub application_trend: Vec<ApplicationTrend>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationStatusCount {
    pub status: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationTrend {
    pub date: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceCount {
    pub source: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TechCount {
    pub tech: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrapeRequest {
    pub sources: Option<Vec<String>>,
    pub keywords: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrapeResponse {
    pub inserted: i64,
    pub total_found: i64,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusUpdate {
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiMessage {
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeywordSetting {
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Application {
    pub id: i64,
    pub lead_id: i64,
    pub client_id: Option<i64>,
    pub status: String,
    pub applied_at: Option<String>,
    pub replied_at: Option<String>,
    pub interviewed_at: Option<String>,
    pub offered_at: Option<String>,
    pub hired_at: Option<String>,
    pub company: Option<String>,
    pub contact: Option<String>,
    pub next_scheduled: Option<String>,
    pub follow_up_count: i64,
    pub last_follow_up: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
    pub lead_title: Option<String>,
    pub lead_url: Option<String>,
    pub lead_source: Option<String>,
    #[serde(default)]
    pub interview_date: Option<String>,
    #[serde(default)]
    pub outcome: Option<String>,
    #[serde(default)]
    pub resume_id: Option<i64>,
    #[serde(default)]
    pub draft_cover_letter: Option<String>,
    #[serde(default)]
    pub draft_proposal: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewApplication {
    pub lead_id: i64,
    pub client_id: Option<i64>,
    pub company: Option<String>,
    pub contact: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub resume_id: Option<i64>,
    #[serde(default)]
    pub draft_cover_letter: Option<String>,
    #[serde(default)]
    pub draft_proposal: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationUpdate {
    pub status: Option<String>,
    pub applied_at: Option<String>,
    pub replied_at: Option<String>,
    pub interviewed_at: Option<String>,
    pub offered_at: Option<String>,
    pub hired_at: Option<String>,
    pub company: Option<String>,
    pub contact: Option<String>,
    pub next_scheduled: Option<String>,
    pub notes: Option<String>,
    pub follow_up: bool,
    #[serde(default)]
    pub interview_date: Option<String>,
    #[serde(default)]
    pub outcome: Option<String>,
    #[serde(default)]
    pub resume_id: Option<i64>,
    #[serde(default)]
    pub draft_cover_letter: Option<String>,
    #[serde(default)]
    pub draft_proposal: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resume {
    pub id: i64,
    pub filename: String,
    pub mime_type: String,
    pub size: i64,
    pub status: String,
    pub extracted_text: Option<String>,
    pub extracted_json: Option<serde_json::Value>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpportunityMetadata {
    pub lead_id: i64,
    pub employment_type: Option<String>,
    pub location_scope: Option<String>,
    pub expiry_date: Option<String>,
    pub last_checked_at: Option<String>,
    pub verification_status: String,
    pub original_source_url: Option<String>,
    pub duplicate_of: Option<i64>,
    pub review_status: String,
    pub availability_override: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpportunityFreshness {
    pub lead_id: i64,
    pub title: String,
    pub source: String,
    pub url: String,
    pub expiry_date: Option<String>,
    pub last_checked_at: Option<String>,
    pub verification_status: String,
    pub availability_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationHistoryEvent {
    pub id: i64,
    pub application_id: i64,
    pub event_type: String,
    pub status: String,
    pub occurred_at: String,
    pub note: Option<String>,
}

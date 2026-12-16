use crate::db::Db;
use crate::models::{Lead, NewLead};
use std::collections::HashSet;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::io::{Cursor, Read};
use zip::ZipArchive;
use quick_xml::Reader;
use quick_xml::events::Event;

// 
// User profile (used for scoring + outreach personalisation)

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: Option<String>,
    pub title: Option<String>,
    pub email: Option<String>,
    pub location: Option<String>,
    pub rate: Option<String>,
    pub skills: Vec<String>,
    pub experience: Option<String>,
    pub availability: Option<String>,
    pub bio: Option<String>,
    pub portfolio: Option<String>,
    pub linkedin: Option<String>,
    pub github: Option<String>,
    pub upwork: Option<String>,
    pub fiverr: Option<String>,
    pub freelancer: Option<String>,
    pub twitter: Option<String>,
    pub website: Option<String>,
    pub education: Option<String>,
    pub certifications: Option<String>,
}

impl Profile {
    pub fn from_db(db: &Db) -> Self {
        static KEYS: &[&str] = &[
            "profile.name", "profile.title", "profile.email", "profile.location",
            "profile.rate", "profile.skills", "profile.experience", "profile.availability",
            "profile.bio", "profile.portfolio", "profile.linkedin", "profile.github",
            "profile.upwork", "profile.fiverr", "profile.freelancer", "profile.twitter",
            "profile.website", "profile.education", "profile.certifications",
        ];
        let map = db.get_settings_batch(KEYS);
        let val = |key: &str| -> Option<String> { map.get(key).cloned().flatten() };
        let skills_raw = val("profile.skills").unwrap_or_default();
        Profile {
            name: val("profile.name"),
            title: val("profile.title"),
            email: val("profile.email"),
            location: val("profile.location"),
            rate: val("profile.rate"),
            skills: skills_raw
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            experience: val("profile.experience"),
            availability: val("profile.availability"),
            bio: val("profile.bio"),
            portfolio: val("profile.portfolio"),
            linkedin: val("profile.linkedin"),
            github: val("profile.github"),
            upwork: val("profile.upwork"),
            fiverr: val("profile.fiverr"),
            freelancer: val("profile.freelancer"),
            twitter: val("profile.twitter"),
            website: val("profile.website"),
            education: val("profile.education"),
            certifications: val("profile.certifications"),
        }
    }

    pub fn save(&self, db: &Db) -> Result<(), rusqlite::Error> {
        let skills = self.skills.join(", ");
        let entries: Vec<(&str, &str)> = vec![
            ("profile.name", self.name.as_deref().unwrap_or("")),
            ("profile.title", self.title.as_deref().unwrap_or("")),
            ("profile.email", self.email.as_deref().unwrap_or("")),
            ("profile.location", self.location.as_deref().unwrap_or("")),
            ("profile.rate", self.rate.as_deref().unwrap_or("")),
            ("profile.skills", &skills),
            ("profile.experience", self.experience.as_deref().unwrap_or("")),
            ("profile.availability", self.availability.as_deref().unwrap_or("")),
            ("profile.bio", self.bio.as_deref().unwrap_or("")),
            ("profile.portfolio", self.portfolio.as_deref().unwrap_or("")),
            ("profile.linkedin", self.linkedin.as_deref().unwrap_or("")),
            ("profile.github", self.github.as_deref().unwrap_or("")),
            ("profile.upwork", self.upwork.as_deref().unwrap_or("")),
            ("profile.fiverr", self.fiverr.as_deref().unwrap_or("")),
            ("profile.freelancer", self.freelancer.as_deref().unwrap_or("")),
            ("profile.twitter", self.twitter.as_deref().unwrap_or("")),
            ("profile.website", self.website.as_deref().unwrap_or("")),
            ("profile.education", self.education.as_deref().unwrap_or("")),
            ("profile.certifications", self.certifications.as_deref().unwrap_or("")),
        ];
        db.set_settings_batch(&entries)
    }
}

// Scoring

/// Score a lead against the user profile using skills, location, and recency.
/// The weights total 100 points and the result depends only on the lead/profile.
pub fn score_lead_against_profile(lead: &Lead, profile: &Profile) -> i64 {
    let mut score = 0;
    let mut seen_skills = HashSet::new();
    let skills: Vec<&str> = profile
        .skills
        .iter()
        .map(|skill| skill.trim())
        .filter(|skill| {
            !skill.is_empty() && seen_skills.insert(skill.to_lowercase())
        })
        .collect();

    if !skills.is_empty() {
        let text = format!(
            "{} {} {}",
            lead.title,
            lead.description,
            lead.technologies.as_deref().unwrap_or("")
        )
        .to_lowercase();
        let matched = skills
            .iter()
            .filter(|skill| contains_skill(&text, skill))
            .count();
        score += (matched as f64 / skills.len() as f64 * 75.0).round() as i64;
    }

    // Location contributes up to 15 points.
    if let Some(loc) = &lead.location {
        let l = loc.to_lowercase();
        if l.contains("remote") {
            score += 15;
        } else if let Some(pl) = profile
            .location
            .as_deref()
            .map(str::trim)
            .filter(|location| !location.is_empty())
        {
            if l.contains(&pl.to_lowercase()) {
                score += 15;
            }
        }
    }

    // A posting from the last 14 days contributes up to 10 points.
    if let Some(pd) = &lead.posted_date {
        if posted_recently(pd) {
            score += 10;
        }
    }

    score.clamp(0, 100)
}

fn contains_skill(text: &str, skill: &str) -> bool {
    let skill = skill.to_lowercase();
    text.match_indices(&skill).any(|(start, matched)| {
        let end = start + matched.len();
        let starts_at_word_boundary = text[..start]
            .chars()
            .next_back()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);
        let ends_at_word_boundary = text[end..]
            .chars()
            .next()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);
        starts_at_word_boundary && ends_at_word_boundary
    })
}

fn posted_recently(date: &str) -> bool {
    // Accept RFC2822 (RSS pubDate), ISO8601 or simple dates; award recency if
    // within the last 14 days. Parse leniently.
    let now = chrono::Utc::now();
    let parsed = chrono::DateTime::parse_from_rfc2822(date)
        .map(|d| d.with_timezone(&chrono::Utc))
        .or_else(|_| chrono::DateTime::parse_from_rfc3339(date).map(|d| d.with_timezone(&chrono::Utc)));
    if let Ok(ts) = parsed {
        let age = now.signed_duration_since(ts);
        return age >= chrono::Duration::zero() && age <= chrono::Duration::days(14);
    }
    // last-ditch: try date-only "YYYY-MM-DD"
    if let Ok(d) = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d") {
        let age = now.date_naive().signed_duration_since(d);
        return (0..=14).contains(&age.num_days());
    }
    false
}

// Outreach generation

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutreachDraft {
    pub medium: String, // "proposal" | "linkedin_message" | "email"
    pub subject: Option<String>,
    pub body: String,
}

/// Generate a personalised outreach draft for a lead. Template-based so it runs
/// offline (no LLM key needed) but still pulls from the user's profile.
pub fn generate_outreach(lead: &Lead, profile: &Profile) -> Vec<OutreachDraft> {
    let name = profile.name.as_deref().unwrap_or("").to_string();
    let title = profile.title.as_deref().unwrap_or("freelance developer").to_string();
    let email = profile.email.clone().unwrap_or_default();
    let skills = if profile.skills.is_empty() {
        "my skills".to_string()
    } else {
        profile.skills.join(", ")
    };
    let rate = profile.rate.clone().unwrap_or_default();
    let portfolio = profile.portfolio.as_deref().unwrap_or("available on request").to_string();
    let experience = profile.experience.as_deref().unwrap_or("years of").to_string();
    let linkedin = profile.linkedin.as_deref().unwrap_or("available on request").to_string();
    let client = lead
        .client_name
        .as_deref()
        .filter(|c| !c.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| "Hiring team".to_string());
    let job = &lead.title;
    let budget_line = if let Some(b) = &lead.budget {
        if !b.trim().is_empty() {
            format!(" I see the posted budget is {}, and I can work within that.", b)
        } else {
            rate_hint(&rate)
        }
    } else {
        rate_hint(&rate)
    };

    // 1) Freelance proposal (Upwork/Fiverr style)
    let proposal = format!(
        "Hi {client},\n\nI'm {name}, a {title} with experience in {skills}. I read your posting for \"{job}\" and it is a strong match for what I do best.{budget_line}\n\nHere is how I'd approach it:\n- A clear plan and timeline up front\n- Open communication and regular progress updates\n- A focus on clean, maintainable, on-time delivery\n\nI'd love to jump on a quick call to confirm the scope. My portfolio: {portfolio}. Looking forward to working with you!\n\nBest regards,\n{name}",
    );

    // 2) LinkedIn message (short)
    let linkedin_message = format!(
        "Hi {client},\n\nI'm {name}, a {title}. I noticed you're hiring for \"{job}\" and wanted to introduce myself — my {skills} background looks like a good fit. Would you be open to a quick chat this week?\n\nBest,\n{name}"
    );

    // 3) Email (used in applications / direct outreach)
    let subject = format!("Application: {} — {}", job, title);
    let email_body = format!(
        "Dear {client},\n\nI'm applying for the {job} role. I am a {title} with {experience} working on {skills}.{budget_line}\n\nI would be glad to share samples of relevant work and to walk through how I'd add value from day one.\n\nHere is how to reach me:\n- Email: {email}\n- Portfolio: {portfolio}\n- LinkedIn: {linkedin}\n\nThank you for your time and consideration.\n\nBest regards,\n{name}",
    );

    vec![
        OutreachDraft {
            medium: "proposal".into(),
            subject: None,
            body: proposal,
        },
        OutreachDraft {
            medium: "linkedin_message".into(),
            subject: None,
            body: linkedin_message,
        },
        OutreachDraft {
            medium: "email".into(),
            subject: Some(subject),
            body: email_body,
        },
    ]
}

fn rate_hint(rate: &str) -> String {
    if rate.is_empty() {
        String::new()
    } else {
        format!(" My usual rate is {} and I am happy to align it with your budget.", rate)
    }
}

pub fn extract_resume_text(mime_type: &str, filename: &str, content: &[u8]) -> Result<String, String> {
    let kind = mime_type.to_lowercase();
    if kind.contains("pdf") || filename.to_lowercase().ends_with(".pdf") {
        pdf_extract::extract_text_from_mem(content)
            .map_err(|e| format!("could not extract PDF text: {e}"))
    } else if kind.contains("word")
        || kind.contains("officedocument")
        || filename.to_lowercase().ends_with(".docx")
    {
        extract_docx_text(content)
    } else {
        Err("unsupported resume type; upload a PDF or DOCX file".into())
    }
}

fn extract_docx_text(content: &[u8]) -> Result<String, String> {
    let mut archive =
        ZipArchive::new(Cursor::new(content)).map_err(|e| format!("invalid DOCX archive: {e}"))?;
    let mut document = archive
        .by_name("word/document.xml")
        .map_err(|e| format!("DOCX document XML not found: {e}"))?;
    let mut xml = String::new();
    document
        .read_to_string(&mut xml)
        .map_err(|e| format!("could not read DOCX XML: {e}"))?;

    let mut reader = Reader::from_str(&xml);
    reader.config_mut().trim_text(true);
    let mut text = String::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Text(event)) => {
                if let Ok(value) = event.decode() {
                    if !text.is_empty()
                        && !text.chars().next_back().is_some_and(char::is_whitespace)
                    {
                        text.push(' ');
                    }
                    text.push_str(value.as_ref());
                }
            }
            Ok(Event::End(event))
                if event.name().as_ref() == b"w:p" =>
            {
                text.push('\n');
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("could not parse DOCX XML: {e}")),
            _ => {}
        }
        buf.clear();
    }
    if text.trim().is_empty() {
        return Err("resume DOCX contains no readable text".into());
    }
    Ok(text.trim().to_string())
}

pub fn structure_resume_text(text: &str) -> serde_json::Value {
    let normalized = text.to_lowercase();
    let known_skills = [
        "python", "java", "javascript", "typescript", "react", "angular", "vue",
        "node.js", "rust", "golang", "go", "sql", "mysql", "postgresql", "mongodb",
        "docker", "kubernetes", "aws", "azure", "gcp", "git", "linux", "html",
        "css", "django", "flask", "spring", "rest api", "graphql", "machine learning",
        "data analysis", "excel", "figma", "photoshop", "c++", "c#", "php", "ruby",
    ];
    let mut skills = Vec::new();
    for skill in known_skills {
        if normalized.contains(skill) && !skills.iter().any(|v: &String| v.eq_ignore_ascii_case(skill)) {
            skills.push(skill.to_string());
        }
    }

    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let education = lines
        .iter()
        .filter(|line| {
            let lower = line.to_lowercase();
            lower.contains("bachelor")
                || lower.contains("master")
                || lower.contains("bca")
                || lower.contains("b.sc")
                || lower.contains("university")
                || lower.contains("college")
        })
        .take(10)
        .map(|line| (*line).to_string())
        .collect::<Vec<_>>();
    let experience = lines
        .iter()
        .filter(|line| {
            let lower = line.to_lowercase();
            lower.contains("experience")
                || lower.contains("worked")
                || lower.contains("developed")
                || lower.contains("intern")
        })
        .take(10)
        .map(|line| (*line).to_string())
        .collect::<Vec<_>>();
    let certifications = lines
        .iter()
        .filter(|line| {
            let lower = line.to_lowercase();
            lower.contains("certification")
                || lower.contains("certificate")
                || lower.contains("coursera")
                || lower.contains("udemy")
        })
        .take(10)
        .map(|line| (*line).to_string())
        .collect::<Vec<_>>();

    serde_json::json!({
        "skills": skills,
        "education": education,
        "experience": experience,
        "certifications": certifications,
        "projects": [],
        "summary": lines.first().unwrap_or(&"").to_string(),
        "review_required": true,
    })
}

/// Compare two opportunities with normalized title/company/description tokens.
/// The result is informational and never causes automatic deletion.
pub fn opportunity_duplicate_score(a: &Lead, b: &Lead) -> f64 {
    fn normalized_tokens(value: &str) -> std::collections::HashSet<String> {
        value
            .to_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|token| token.len() >= 3)
            .map(str::to_string)
            .collect()
    }

    let title_a = normalized_tokens(&a.title);
    let title_b = normalized_tokens(&b.title);
    let description_a = normalized_tokens(&a.description);
    let description_b = normalized_tokens(&b.description);

    let title_overlap = if title_a.is_empty() || title_b.is_empty() {
        0.0
    } else {
        title_a.intersection(&title_b).count() as f64
            / title_a.union(&title_b).count().max(1) as f64
    };
    let description_overlap = if description_a.is_empty() || description_b.is_empty() {
        0.0
    } else {
        description_a.intersection(&description_b).count() as f64
            / description_a.union(&description_b).count().max(1) as f64
    };
    let same_url = !a.url.is_empty()
        && a.url.eq_ignore_ascii_case(&b.url);
    let same_company = match (&a.client_name, &b.client_name) {
        (Some(a), Some(b)) => a.trim().eq_ignore_ascii_case(b.trim()),
        _ => false,
    };

    let mut score = title_overlap * 0.45 + description_overlap * 0.35;
    if same_url {
        score += 0.35;
    }
    if same_company {
        score += 0.10;
    }
    score.clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchExplanation {
    pub score: i64,
    pub matched_skills: Vec<String>,
    pub missing_skills: Vec<String>,
    pub location_match: bool,
    pub recency_match: bool,
}

pub fn explain_match(lead: &Lead, profile: &Profile) -> MatchExplanation {
    let text = format!(
        "{} {} {}",
        lead.title,
        lead.description,
        lead.technologies.as_deref().unwrap_or("")
    )
    .to_lowercase();
    let mut matched = Vec::new();
    let mut missing = Vec::new();
    let mut seen_skills = HashSet::new();
    for skill in &profile.skills {
        let normalized = skill.trim();
        if normalized.is_empty() || !seen_skills.insert(normalized.to_lowercase()) {
            continue;
        }
        if contains_skill(&text, normalized) {
            matched.push(skill.trim().to_string());
        } else {
            missing.push(skill.trim().to_string());
        }
    }
    let location_match = lead
        .location
        .as_deref()
        .map(|location| {
            location.to_lowercase().contains("remote")
                || profile
                    .location
                    .as_deref()
                    .map(|preferred| location.to_lowercase().contains(&preferred.to_lowercase()))
                    .unwrap_or(false)
        })
        .unwrap_or(false);
    let recency_match = lead
        .posted_date
        .as_deref()
        .map(posted_recently)
        .unwrap_or(false);
    MatchExplanation {
        score: score_lead_against_profile(lead, profile),
        matched_skills: matched,
        missing_skills: missing,
        location_match,
        recency_match,
    }
}

// LinkedIn OAuth handling

/// Returns the LinkedIn OAuth "Log in with LinkedIn" authorization URL.
/// The user completes this in their browser; LinkedIn redirects back with a
/// `code` that we exchange for an access token (see `exchange_linkedin_code`).
pub fn linkedin_auth_url(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    scope: &str,
) -> String {
    let redirect = urlencoding::encode(redirect_uri).into_owned();
    let state_enc = urlencoding::encode(state).into_owned();
    // LinkedIn uses space-separated scopes; urlencoding turns spaces into %20,
    // which is what LinkedIn expects in the query string.
    let scope_enc = urlencoding::encode(scope).into_owned();
    format!(
        "https://www.linkedin.com/oauth/v2/authorization?response_type=code&client_id={}&redirect_uri={}&state={}&scope={}",
        client_id, redirect, state_enc, scope_enc
    )
}

/// Returns a shared HTTP client for LinkedIn OAuth requests.
fn linkedin_http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(reqwest::Client::new)
}

/// Exchange the LinkedIn authorization code for an access token.
/// Requires the app's client secret and the same redirect URI. Returns the raw
/// JSON (containing access_token, expires_in, scope).
pub async fn exchange_linkedin_code(
    client_id: &str,
    client_secret: &str,
    redirect_uri: &str,
    code: &str,
) -> Result<serde_json::Value, String> {
    let client = linkedin_http_client();
    let url = "https://www.linkedin.com/oauth/v2/accessToken";
    let resp = client
        .post(url)
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", client_id),
            ("client_secret", client_secret),
        ])
        .send()
        .await
        .map_err(|e| format!("request failed: {}", e))?;
    let status = resp.status();
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("bad json: {}", e))?;
    if !status.is_success() {
        return Err(format!("linkedin token error {}: {}", status, body));
    }
    Ok(body)
}

/// Fetch the current member's profile (used to confirm a successful connection).
pub async fn linkedin_me(token: &str) -> Result<serde_json::Value, String> {
    let client = linkedin_http_client();
    let resp = client
        .get("https://api.linkedin.com/v2/userinfo")
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("request failed: {}", e))?;
    let status = resp.status();
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("bad json: {}", e))?;
    if !status.is_success() {
        return Err(format!("userinfo error {}: {}", status, body));
    }
    Ok(body)
}

/// Convert a LinkedIn `code` into a stored token and the member's display name
/// in one step. Saves the token (and expiry) to settings so later flows can use
/// it without the user re-authorizing.
pub async fn connect_linkedin(
    db: &Db,
    client_id: &str,
    client_secret: &str,
    redirect_uri: &str,
    code: &str,
) -> Result<serde_json::Value, String> {
    let body = exchange_linkedin_code(client_id, client_secret, redirect_uri, code).await?;
    let token = body
        .get("access_token")
        .and_then(|t| t.as_str())
        .ok_or_else(|| "no access_token in response".to_string())?
        .to_string();
    let expires = body
        .get("expires_in")
        .and_then(|e| e.as_i64())
        .unwrap_or(0);
    db.set_setting("linkedin.access_token", &token)
        .map_err(|e| format!("db: {}", e))?;
    db.set_setting("linkedin.expires_at", &format!("{}", expires))
        .map_err(|e| format!("db: {}", e))?;
    if let Ok(info) = linkedin_me(&token).await {
        if let Some(sub) = info.get("sub").and_then(|s| s.as_str()) {
            db.set_setting("linkedin.member_id", sub)
                .map_err(|e| format!("db: {}", e))?;
        }
        if let Some(n) = info.get("name").and_then(|n| n.as_str()) {
            db.set_setting("linkedin.member_name", n)
                .map_err(|e| format!("db: {}", e))?;
        }
    }
    Ok(body)
}

// Manual lead helpers

/// Build a lead from a hand-pasted job/gig URL. Because job sites block scraping
/// of logged-out pages, we cannot fetch reliable details, so we store the URL
/// with a friendly placeholder and mark it for review. The user can enrich it
/// (title/notes) in the UI.
pub fn lead_from_url(url: &str) -> NewLead {
    let url = url.trim().to_string();
    let source = guess_source(&url);
    let title = format!("{} opportunity — needs review", display_source(&source));
    NewLead {
        source,
        title,
        description: "Pasted manually. Add the role details and your fit notes, then run scoring.".to_string(),
        url,
        budget: None,
        budget_min: None,
        budget_max: None,
        currency: Some("USD".into()),
        location: None,
        technologies: None,
        client_name: None,
        posted_date: None,
    }
}

fn guess_source(url: &str) -> String {
    let u = url.to_lowercase();
    if u.contains("upwork") {
        "upwork".into()
    } else if u.contains("fiverr") {
        "fiverr".into()
    } else if u.contains("freelancer") {
        "freelancer".into()
    } else if u.contains("indeed") {
        "indeed".into()
    } else if u.contains("linkedin") {
        "linkedin".into()
    } else if u.contains("facebook") || u.contains("fb.com") || u.contains("facebook.com") {
        "facebook".into()
    } else {
        "manual".into()
    }
}

fn display_source(source: &str) -> &str {
    match source {
        "upwork" => "Upwork",
        "fiverr" => "Fiverr",
        "freelancer" => "Freelancer",
        "indeed" => "Job",
        "linkedin" => "LinkedIn",
        "facebook" => "Facebook",
        _ => "Lead",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct EvaluationDataset {
        k: usize,
        profiles: Vec<EvaluationProfile>,
        opportunities: Vec<EvaluationOpportunity>,
        labels: Vec<EvaluationLabel>,
    }

    #[derive(Deserialize)]
    struct EvaluationProfile {
        id: String,
        skills: Vec<String>,
        location: Option<String>,
    }

    #[derive(Deserialize)]
    struct EvaluationOpportunity {
        id: String,
        title: String,
        description: String,
        technologies: String,
        location: Option<String>,
    }

    #[derive(Deserialize)]
    struct EvaluationLabel {
        profile_id: String,
        opportunity_id: String,
        relevant: bool,
    }

    fn precision_at_k(relevance: &[bool], k: usize) -> Option<f64> {
        if k == 0 || relevance.len() < k {
            return None;
        }
        let hits = relevance.iter().take(k).filter(|&&relevant| relevant).count();
        Some(hits as f64 / k as f64)
    }

    fn recall_at_k(relevance: &[bool], k: usize) -> Option<f64> {
        let total_relevant = relevance.iter().filter(|&&relevant| relevant).count();
        if total_relevant == 0 || relevance.len() < k || k == 0 {
            return None;
        }
        let hits = relevance.iter().take(k).filter(|&&relevant| relevant).count();
        Some(hits as f64 / total_relevant as f64)
    }

    fn profile() -> Profile {
        Profile {
            name: Some("Aarav".into()),
            title: Some("Full-Stack Developer".into()),
            email: Some("aarav@example.com".into()),
            location: Some("Remote".into()),
            rate: Some("$50/hr".into()),
            skills: vec!["React".into(), "Rust".into(), "Python".into()],
            experience: Some("5+".into()),
            availability: Some("Full-time".into()),
            bio: Some("I build products.".into()),
            portfolio: Some("example.com".into()),
            linkedin: Some("linkedin.com/in/aarav".into()),
            github: Some("github.com/aarav".into()),
            upwork: Some("upwork.com/freelancers/aarav".into()),
            fiverr: Some("fiverr.com/aarav".into()),
            freelancer: Some("freelancer.com/u/aarav".into()),
            twitter: Some("x.com/aarav".into()),
            website: Some("aarav.dev".into()),
            education: Some("B.Tech Computer Science".into()),
            certifications: Some("AWS Solutions Architect".into()),
        }
    }

    fn lead() -> Lead {
        Lead {
            id: 1,
            source: "indeed".into(),
            title: "Senior React Engineer".into(),
            description: "Build front-end features with React and TypeScript.".into(),
            url: "https://indeed.com/viewjob?jk=1".into(),
            budget: Some("$120k".into()),
            budget_min: None,
            budget_max: None,
            currency: Some("USD".into()),
            location: Some("Remote".into()),
            technologies: Some("React, TypeScript".into()),
            client_name: Some("Acme".into()),
            posted_date: None,
            status: "new".into(),
            score: 0,
            notes: None,
            created_at: "2026-08-31".into(),
        }
    }

    #[test]
    fn scores_skills_overlap() {
        let p = profile();
        let l = lead();
        let s = score_lead_against_profile(&l, &p);
        // React (1 of 3 skills) + Remote should score above zero and below max.
        assert!(s > 20, "expected decent score, got {}", s);
        assert!(s <= 100);
    }

    #[test]
    fn full_weighted_match_reaches_one_hundred_and_is_repeatable() {
        let profile = profile();
        let lead = Lead {
            title: "React Rust Python role".into(),
            description: "Use React, Rust, and Python.".into(),
            technologies: Some("React, Rust, Python".into()),
            location: Some("Remote".into()),
            posted_date: Some(chrono::Utc::now().to_rfc3339()),
            ..lead()
        };
        let score = score_lead_against_profile(&lead, &profile);
        assert_eq!(score, 100);
        assert_eq!(score_lead_against_profile(&lead, &profile), score);
    }

    #[test]
    fn skill_matching_respects_word_boundaries() {
        let profile = Profile {
            skills: vec!["AI".into()],
            ..profile()
        };
        let lead = Lead {
            title: "Maintain data tools".into(),
            description: "Maintain existing software and integrations.".into(),
            location: None,
            technologies: None,
            posted_date: None,
            ..lead()
        };
        let explanation = explain_match(&lead, &profile);
        assert_eq!(explanation.score, 0);
        assert!(explanation.matched_skills.is_empty());
        assert_eq!(explanation.missing_skills, vec!["AI"]);
    }

    #[test]
    fn scoring_handles_no_match_partial_match_and_duplicate_skills() {
        let profile = Profile {
            skills: vec!["React".into(), "TypeScript".into()],
            location: None,
            ..profile()
        };
        let no_match = Lead {
            title: "Accountant".into(),
            description: "Prepare annual financial statements.".into(),
            location: None,
            technologies: None,
            posted_date: None,
            ..lead()
        };
        assert_eq!(score_lead_against_profile(&no_match, &profile), 0);

        let partial_match = Lead {
            title: "React developer".into(),
            description: "Build React applications.".into(),
            location: None,
            technologies: None,
            posted_date: None,
            ..lead()
        };
        let unique_score = score_lead_against_profile(&partial_match, &profile);
        assert_eq!(unique_score, 38);

        let duplicate_profile = Profile {
            skills: vec![
                "React".into(),
                "react".into(),
                "TypeScript".into(),
                "TypeScript".into(),
            ],
            ..profile.clone()
        };
        let explanation = explain_match(&partial_match, &duplicate_profile);
        assert_eq!(score_lead_against_profile(&partial_match, &duplicate_profile), unique_score);
        assert_eq!(explanation.matched_skills, vec!["React"]);
        assert_eq!(explanation.missing_skills, vec!["TypeScript"]);
    }

    #[test]
    fn full_skill_match_without_location_or_posting_date_scores_seventy_five() {
        let profile = Profile {
            skills: vec!["React".into(), "TypeScript".into()],
            location: None,
            ..profile()
        };
        let lead = Lead {
            title: "React TypeScript developer".into(),
            description: "Build interfaces with React and TypeScript.".into(),
            location: None,
            technologies: Some("React, TypeScript".into()),
            posted_date: None,
            ..lead()
        };
        let score = score_lead_against_profile(&lead, &profile);
        assert_eq!(score, 75);
        assert!((0..=100).contains(&score));
    }

    #[test]
    fn future_posting_dates_do_not_receive_recency_points() {
        let today = chrono::Utc::now().date_naive();
        let future = (today + chrono::Duration::days(1)).to_string();
        let recent = (today - chrono::Duration::days(14)).to_string();
        let old = (today - chrono::Duration::days(15)).to_string();
        assert!(!posted_recently(&future));
        assert!(posted_recently(&recent));
        assert!(!posted_recently(&old));
    }

    #[test]
    fn manually_labelled_dataset_reports_precision_and_recall_at_k() {
        let dataset: EvaluationDataset = serde_json::from_str(include_str!(
            "../tests/fixtures/recommendation_eval.json"
        ))
        .unwrap();
        let mut total_hits = 0usize;
        let mut total_relevant = 0usize;
        let mut selected = 0usize;

        for candidate in &dataset.profiles {
            let profile = Profile {
                skills: candidate.skills.clone(),
                location: candidate.location.clone(),
                ..profile()
            };
            let mut ranked: Vec<(&EvaluationOpportunity, i64)> = dataset
                .opportunities
                .iter()
                .map(|opportunity| {
                    let lead = Lead {
                        id: 0,
                        source: "synthetic-evaluation".into(),
                        title: opportunity.title.clone(),
                        description: opportunity.description.clone(),
                        url: format!("synthetic://{}", opportunity.id),
                        budget: None,
                        budget_min: None,
                        budget_max: None,
                        currency: None,
                        location: opportunity.location.clone(),
                        technologies: Some(opportunity.technologies.clone()),
                        client_name: None,
                        posted_date: None,
                        status: "new".into(),
                        score: 0,
                        notes: None,
                        created_at: String::new(),
                    };
                    (opportunity, score_lead_against_profile(&lead, &profile))
                })
                .collect();
            ranked.sort_by(|(a, score_a), (b, score_b)| {
                score_b.cmp(score_a).then_with(|| a.id.cmp(&b.id))
            });

            let relevance: Vec<bool> = ranked
                .iter()
                .map(|(opportunity, _)| {
                    dataset.labels.iter().any(|label| {
                        label.profile_id == candidate.id
                            && label.opportunity_id == opportunity.id
                            && label.relevant
                    })
                })
                .collect();
            assert!(ranked.iter().all(|(_, score)| (0..=100).contains(score)));
            let precision = precision_at_k(&relevance, dataset.k).unwrap();
            let recall = recall_at_k(&relevance, dataset.k).unwrap();
            let hits = relevance
                .iter()
                .take(dataset.k)
                .filter(|&&relevant| relevant)
                .count();
            total_hits += hits;
            total_relevant += relevance.iter().filter(|&&relevant| relevant).count();
            selected += dataset.k;
            assert!((precision - (2.0 / 3.0)).abs() < f64::EPSILON);
            assert_eq!(recall, 1.0);
        }

        let precision_at_k = total_hits as f64 / selected as f64;
        let recall_at_k = total_hits as f64 / total_relevant as f64;
        println!(
            "synthetic manually labelled evaluation: profiles={}, opportunities={}, labels={}, k={}, precision_at_k={:.3}, recall_at_k={:.3}",
            dataset.profiles.len(),
            dataset.opportunities.len(),
            dataset.labels.len(),
            dataset.k,
            precision_at_k,
            recall_at_k
        );
        assert!((precision_at_k - (2.0 / 3.0)).abs() < f64::EPSILON);
        assert_eq!(recall_at_k, 1.0);
    }

    #[test]
    fn full_skill_match_scores_high() {
        let p = profile();
        let l = Lead {
            title: "Full stack role: React + Rust + Python".into(),
            description: "Prefer someone strong in React front-end, Rust services and Python tooling.".into(),
            technologies: Some("React, Rust, Python".into()),
            ..lead()
        };
        let s = score_lead_against_profile(&l, &p);
        assert!(s >= 50, "expected high score, got {}", s);
    }

    #[test]
    fn unrelated_lead_scores_low() {
        let p = profile();
        let l = Lead {
            title: "Accountant for taxes".into(),
            description: "Bookkeeping, QuickBooks, compliance.".into(),
            technologies: Some("Excel".into()),
            ..lead()
        };
        let s = score_lead_against_profile(&l, &p);
        assert!(s <= 15, "expected low score, got {}", s);
    }

    #[test]
    fn generates_outreach_with_profile() {
        let p = profile();
        let l = lead();
        let drafts = generate_outreach(&l, &p);
        assert_eq!(drafts.len(), 3);
        let email_subject = drafts.iter().find(|d| d.medium == "email").unwrap();
        assert!(email_subject.subject.as_deref().unwrap().contains(&l.title));
        assert!(email_subject.body.contains("Aarav"));
        assert!(email_subject.body.contains("React"));
        assert!(email_subject.body.contains("Acme"));
    }

    #[test]
    fn builds_linkedin_auth_url() {
        let url = linkedin_auth_url("cid", "http://localhost:5173/callback", "state123", "openid profile email");
        assert!(url.contains("response_type=code"));
        assert!(url.contains("client_id=cid"));
        assert!(url.contains("redirect_uri=http%3A%2F%2Flocalhost%3A5173%2Fcallback"));
        assert!(url.contains("state=state123"));
    }

    #[test]
    fn guesses_sources_and_builds_manual_lead() {
        assert_eq!(guess_source("https://www.upwork.com/jobs/~x"), "upwork");
        assert_eq!(guess_source("https://www.facebook.com/groups/123"), "facebook");
        assert_eq!(guess_source("https://www.indeed.com/viewjob?jk=9"), "indeed");
        let l = lead_from_url("https://www.linkedin.com/jobs/view/123");
        assert_eq!(l.source, "linkedin");
        assert!(l.url.contains("linkedin"));
    }

    #[test]
    fn profile_roundtrip() {
        let db = Db::new(":memory:").unwrap();
        let p = profile();
        p.save(&db).unwrap();
        let loaded = Profile::from_db(&db);
        assert_eq!(loaded.name.as_deref(), Some("Aarav"));
        assert_eq!(loaded.skills, vec!["React", "Rust", "Python"]);
        assert_eq!(loaded.rate.as_deref(), Some("$50/hr"));
        assert_eq!(loaded.fiverr.as_deref(), Some("fiverr.com/aarav"));
        assert_eq!(loaded.education.as_deref(), Some("B.Tech Computer Science"));
    }

    #[test]
    fn structures_resume_text_without_fabricating_missing_data() {
        let text = "Aarav Sharma\nBachelor of Computer Applications\nExperience with Python and React\nAWS Certified Solutions Architect";
        let value = structure_resume_text(text);
        let skills = value["skills"].as_array().unwrap();
        assert!(skills.iter().any(|skill| skill == "python"));
        assert!(skills.iter().any(|skill| skill == "react"));
        assert!(!value["education"].as_array().unwrap().is_empty());
        assert_eq!(value["review_required"].as_bool(), Some(true));
    }

    #[test]
    fn resume_extraction_rejects_unsupported_file_types() {
        let result = extract_resume_text("text/plain", "resume.txt", b"plain text");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("PDF or DOCX"));
    }

    #[test]
    fn duplicate_score_flags_same_listing_and_not_unrelated_listing() {
        let first = lead();
        let duplicate = Lead {
            id: 2,
            title: "Senior React Engineer".into(),
            description: "Build front-end features with React and TypeScript.".into(),
            url: first.url.clone(),
            client_name: Some("Acme".into()),
            ..first.clone()
        };
        assert!(opportunity_duplicate_score(&first, &duplicate) >= 0.70);

        let unrelated = Lead {
            id: 3,
            title: "Accountant".into(),
            description: "Prepare tax returns and bookkeeping reports.".into(),
            url: "https://example.com/accountant".into(),
            client_name: Some("Finance Co".into()),
            ..lead()
        };
        assert!(opportunity_duplicate_score(&first, &unrelated) < 0.70);
    }

    #[test]
    fn explain_match_returns_matched_and_missing_skills() {
        let explanation = explain_match(
            &Lead {
                title: "React and Django Developer".into(),
                description: "Build React interfaces and Django APIs.".into(),
                technologies: Some("React, Django".into()),
                ..lead()
            },
            &profile(),
        );
        assert!(explanation.matched_skills.iter().any(|skill| skill == "React"));
        assert!(explanation.missing_skills.iter().any(|skill| skill == "Rust"));
        assert!(explanation.score >= 0);
    }
}

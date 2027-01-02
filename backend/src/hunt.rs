use crate::db::Db;
pub use crate::matching::MatchExplanation;
use crate::matching::{self, OpportunityMatcher, WeightedExplainableMatcher};
use crate::models::{Lead, NewLead, OpportunityMetadata};
use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::OnceLock;
use zip::ZipArchive;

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
    #[serde(default)]
    pub preferred_categories: Vec<String>,
    #[serde(default)]
    pub preferred_employment_types: Vec<String>,
    #[serde(default)]
    pub preferred_locations: Vec<String>,
    #[serde(default)]
    pub remote_preference: Option<String>,
    #[serde(default)]
    pub entry_level_ok: bool,
}

fn split_csv(raw: Option<String>) -> Vec<String> {
    raw.unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

impl Profile {
    pub fn from_db(db: &Db) -> Self {
        static KEYS: &[&str] = &[
            "profile.name",
            "profile.title",
            "profile.email",
            "profile.location",
            "profile.rate",
            "profile.skills",
            "profile.experience",
            "profile.availability",
            "profile.bio",
            "profile.portfolio",
            "profile.linkedin",
            "profile.github",
            "profile.upwork",
            "profile.fiverr",
            "profile.freelancer",
            "profile.twitter",
            "profile.website",
            "profile.education",
            "profile.certifications",
            "profile.preferred_categories",
            "profile.preferred_employment_types",
            "profile.preferred_locations",
            "profile.remote_preference",
            "profile.entry_level_ok",
        ];
        let map = db.get_settings_batch(KEYS);
        let val = |key: &str| -> Option<String> {
            map.get(key)
                .cloned()
                .flatten()
                .filter(|v| !v.trim().is_empty())
        };
        Profile {
            name: val("profile.name"),
            title: val("profile.title"),
            email: val("profile.email"),
            location: val("profile.location"),
            rate: val("profile.rate"),
            skills: split_csv(val("profile.skills")),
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
            preferred_categories: split_csv(val("profile.preferred_categories")),
            preferred_employment_types: split_csv(val("profile.preferred_employment_types")),
            preferred_locations: split_csv(val("profile.preferred_locations")),
            remote_preference: val("profile.remote_preference"),
            entry_level_ok: val("profile.entry_level_ok")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
        }
    }

    pub fn save(&self, db: &Db) -> Result<(), rusqlite::Error> {
        let skills = self.skills.join(", ");
        let categories = self.preferred_categories.join(", ");
        let emp_types = self.preferred_employment_types.join(", ");
        let pref_locs = self.preferred_locations.join(", ");
        let entry_ok = if self.entry_level_ok { "1" } else { "0" };
        let entries: Vec<(&str, &str)> = vec![
            ("profile.name", self.name.as_deref().unwrap_or("")),
            ("profile.title", self.title.as_deref().unwrap_or("")),
            ("profile.email", self.email.as_deref().unwrap_or("")),
            ("profile.location", self.location.as_deref().unwrap_or("")),
            ("profile.rate", self.rate.as_deref().unwrap_or("")),
            ("profile.skills", &skills),
            (
                "profile.experience",
                self.experience.as_deref().unwrap_or(""),
            ),
            (
                "profile.availability",
                self.availability.as_deref().unwrap_or(""),
            ),
            ("profile.bio", self.bio.as_deref().unwrap_or("")),
            ("profile.portfolio", self.portfolio.as_deref().unwrap_or("")),
            ("profile.linkedin", self.linkedin.as_deref().unwrap_or("")),
            ("profile.github", self.github.as_deref().unwrap_or("")),
            ("profile.upwork", self.upwork.as_deref().unwrap_or("")),
            ("profile.fiverr", self.fiverr.as_deref().unwrap_or("")),
            (
                "profile.freelancer",
                self.freelancer.as_deref().unwrap_or(""),
            ),
            ("profile.twitter", self.twitter.as_deref().unwrap_or("")),
            ("profile.website", self.website.as_deref().unwrap_or("")),
            ("profile.education", self.education.as_deref().unwrap_or("")),
            (
                "profile.certifications",
                self.certifications.as_deref().unwrap_or(""),
            ),
            ("profile.preferred_categories", &categories),
            ("profile.preferred_employment_types", &emp_types),
            ("profile.preferred_locations", &pref_locs),
            (
                "profile.remote_preference",
                self.remote_preference.as_deref().unwrap_or(""),
            ),
            ("profile.entry_level_ok", entry_ok),
        ];
        db.set_settings_batch(&entries)
    }
}

// Scoring

/// Score a lead against the user profile using the modular hybrid matcher.
#[cfg(test)]
pub fn score_lead_against_profile(lead: &Lead, profile: &Profile) -> i64 {
    WeightedExplainableMatcher
        .explain(lead, profile, None, None)
        .score
}

pub fn score_lead_with_context(
    lead: &Lead,
    profile: &Profile,
    metadata: Option<&OpportunityMetadata>,
    idf: Option<&HashMap<String, f64>>,
) -> i64 {
    WeightedExplainableMatcher
        .explain(lead, profile, metadata, idf)
        .score
}

fn contains_skill(text: &str, skill: &str) -> bool {
    matching::contains_skill_boundary(text, skill)
}

#[cfg(test)]
fn posted_recently(date: &str) -> bool {
    matching::posted_recently(date)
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
    let name = profile.name.as_deref().unwrap_or("").trim();
    let title = profile.title.as_deref().unwrap_or("").trim();
    let skills = profile.skills.join(", ");
    let experience = profile.experience.as_deref().unwrap_or("").trim();
    let education = profile.education.as_deref().unwrap_or("").trim();
    let portfolio = profile.portfolio.as_deref().unwrap_or("").trim();
    let linkedin = profile.linkedin.as_deref().unwrap_or("").trim();
    let email = profile.email.as_deref().unwrap_or("").trim();
    let client = lead
        .client_name
        .as_deref()
        .filter(|c| !c.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| "Hiring team".to_string());
    let job = &lead.title;
    let mut profile_facts = Vec::new();
    if !title.is_empty() {
        profile_facts.push(format!("My listed title is {title}."));
    }
    if !skills.is_empty() {
        profile_facts.push(format!("My listed skills include {skills}."));
    }
    if !experience.is_empty() {
        profile_facts.push(format!("My profile lists this experience: {experience}."));
    }
    if !education.is_empty() {
        profile_facts.push(format!("My profile lists this education: {education}."));
    }
    let profile_facts = profile_facts.join(" ");
    let signoff = if name.is_empty() {
        String::new()
    } else {
        format!("\n{name}")
    };
    let contact_lines = [
        (!email.is_empty()).then(|| format!("Email: {email}")),
        (!portfolio.is_empty()).then(|| format!("Portfolio: {portfolio}")),
        (!linkedin.is_empty()).then(|| format!("LinkedIn: {linkedin}")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("\n");
    let budget_note = lead
        .budget
        .as_deref()
        .filter(|budget| !budget.trim().is_empty())
        .map(|budget| format!("The listing shows a budget of {}.", budget.trim()))
        .unwrap_or_default();

    // 1) Freelance proposal (Upwork/Fiverr style)
    let proposal = format!(
        "Hi {client},\n\nI'm interested in your \"{job}\" opportunity. {profile_facts} {budget_note}\n\nIf selected, I would first confirm the scope, milestones, and communication plan with you. I would be glad to discuss whether my background fits what you need.\n\n{contact_lines}\n\nBest regards,{signoff}",
    );

    // 2) LinkedIn message (short)
    let linkedin_message = format!(
        "Hi {client},\n\nI noticed the \"{job}\" opportunity and wanted to introduce myself. {profile_facts} Would you be open to a brief conversation about the role?\n\nBest,{signoff}"
    );

    // 3) Email (used in applications / direct outreach)
    let subject = format!("Application: {job}");
    let email_body = format!(
        "Dear {client},\n\nI am writing about the {job} opportunity. {profile_facts} {budget_note}\n\nI would be glad to discuss the role and share relevant details from my background.\n\n{contact_lines}\n\nThank you for your time and consideration.\n\nBest regards,{signoff}",
    );

    // 4) Cover letter (grounded strictly in actual profile + matched opportunity skills)
    let match_info = explain_match(lead, profile);
    let matched_line = if !match_info.matched_skills.is_empty() {
        format!(
            "The skills listed in my profile that also appear in the opportunity are: {}.",
            match_info.matched_skills.join(", ")
        )
    } else {
        String::new()
    };
    let cover_letter = format!(
        "Dear {client},\n\nI am writing to express my interest in the {job} opportunity. {profile_facts} {matched_line} {budget_note}\n\nI would welcome a conversation about the role and how my listed background may fit.\n\n{contact_lines}\n\nThank you for considering my application.\n\nSincerely,{signoff}"
    );

    vec![
        OutreachDraft {
            medium: "cover_letter".into(),
            subject: Some(format!("Cover Letter: {job}")),
            body: cover_letter,
        },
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

/// Generate grounded, non-fabricating resume improvement suggestions for a
/// specific opportunity by comparing actual profile skills/fields against job requirements.
pub fn generate_resume_suggestions(lead: &Lead, profile: &Profile) -> Vec<String> {
    let explanation = explain_match(lead, profile);
    let mut suggestions = Vec::new();
    if !explanation.matched_skills.is_empty() {
        suggestions.push(format!(
            "Place your verified experience with {} prominently in your resume summary and top bullet points.",
            explanation.matched_skills.join(", ")
        ));
    }
    if !explanation.partial_skills.is_empty() {
        suggestions.push(format!(
            "Highlight transferable foundations relevant to {} without claiming tools you have not used.",
            explanation.partial_skills.join(", ")
        ));
    }
    if !explanation.missing_skills.is_empty() {
        suggestions.push(format!(
            "Missing from your profile for this listing: {}. Learn or build a project with these before listing them.",
            explanation.missing_skills.join(", ")
        ));
    }
    if profile.portfolio.as_deref().unwrap_or("").trim().is_empty()
        && profile.github.as_deref().unwrap_or("").trim().is_empty()
    {
        suggestions.push(
            "Add a GitHub or portfolio link to your profile so reviewers can verify your projects."
                .into(),
        );
    }
    if profile.education.as_deref().unwrap_or("").trim().is_empty() {
        suggestions.push("Add your education details in Settings so entry-level and degree-preferred roles score accurately.".into());
    }
    if suggestions.is_empty() {
        suggestions.push("Your profile aligns well with this listing; tailor bullet points to reflect measurable project outcomes you completed.".into());
    }
    suggestions
}

/// Optional AI-assisted draft endpoint helper. Uses an external OpenAI-compatible
/// endpoint only when LEADGEN_AI_API_URL and LEADGEN_AI_API_KEY are configured;
/// otherwise returns the deterministic grounded template immediately.
pub async fn generate_ai_assisted_draft(
    lead: &Lead,
    profile: &Profile,
    kind: &str,
) -> (String, String, bool) {
    let drafts = generate_outreach(lead, profile);
    let fallback = drafts
        .iter()
        .find(|d| d.medium == kind)
        .or_else(|| drafts.first())
        .map(|d| d.body.clone())
        .unwrap_or_default();

    let Ok(api_url) = std::env::var("LEADGEN_AI_API_URL") else {
        return (fallback, "offline_grounded_template".into(), false);
    };
    let Ok(api_key) = std::env::var("LEADGEN_AI_API_KEY") else {
        return (fallback, "offline_grounded_template".into(), false);
    };
    if api_url.trim().is_empty() || api_key.trim().is_empty() {
        return (fallback, "offline_grounded_template".into(), false);
    }

    let model = std::env::var("LEADGEN_AI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".into());
    let prompt = format!(
        "Draft an editable {kind} for this candidate and opportunity. STRICT RULE: Use ONLY facts present in Candidate Profile below. Never fabricate skills, degrees, companies, or years of experience.\n\nCandidate Profile:\nName: {}\nTitle: {}\nSkills: {}\nExperience: {}\nEducation: {}\nBio: {}\n\nOpportunity:\nTitle: {}\nCompany: {}\nLocation: {}\nDescription: {}",
        profile.name.as_deref().unwrap_or("Candidate"),
        profile.title.as_deref().unwrap_or("Applicant"),
        profile.skills.join(", "),
        profile.experience.as_deref().unwrap_or("Not specified"),
        profile.education.as_deref().unwrap_or("Not specified"),
        profile.bio.as_deref().unwrap_or("Not specified"),
        lead.title,
        lead.client_name.as_deref().unwrap_or("Hiring Team"),
        lead.location.as_deref().unwrap_or("Not specified"),
        lead.description.chars().take(1200).collect::<String>(),
    );

    let payload = serde_json::json!({
        "model": model,
        "messages": [
            {"role": "system", "content": "You write concise, honest career application drafts strictly grounded in the provided candidate facts."},
            {"role": "user", "content": prompt}
        ],
        "temperature": 0.4
    });

    match linkedin_http_client()
        .post(api_url.trim())
        .bearer_auth(api_key.trim())
        .json(&payload)
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                if let Some(text) = json
                    .pointer("/choices/0/message/content")
                    .and_then(|v| v.as_str())
                {
                    if !text.trim().is_empty() {
                        return (text.trim().to_string(), "external_ai_api".into(), true);
                    }
                }
            }
            (fallback, "offline_grounded_template".into(), false)
        }
        _ => (fallback, "offline_grounded_template".into(), false),
    }
}

pub fn extract_resume_text(
    mime_type: &str,
    filename: &str,
    content: &[u8],
) -> Result<String, String> {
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

const MAX_DOCX_ENTRIES: usize = 512;
const MAX_DOCX_XML_BYTES: usize = 5 * 1024 * 1024;

fn extract_docx_text(content: &[u8]) -> Result<String, String> {
    let mut archive =
        ZipArchive::new(Cursor::new(content)).map_err(|e| format!("invalid DOCX archive: {e}"))?;
    if archive.len() > MAX_DOCX_ENTRIES {
        return Err(format!(
            "DOCX archive contains too many entries (maximum {MAX_DOCX_ENTRIES})"
        ));
    }
    let mut document = archive
        .by_name("word/document.xml")
        .map_err(|e| format!("DOCX document XML not found: {e}"))?;
    let mut xml_bytes = Vec::new();
    document
        .take((MAX_DOCX_XML_BYTES + 1) as u64)
        .read_to_end(&mut xml_bytes)
        .map_err(|e| format!("could not read DOCX XML: {e}"))?;
    if xml_bytes.len() > MAX_DOCX_XML_BYTES {
        return Err(format!(
            "DOCX document XML exceeds the {} MB decompressed size limit",
            MAX_DOCX_XML_BYTES / (1024 * 1024)
        ));
    }
    let xml = String::from_utf8(xml_bytes)
        .map_err(|e| format!("DOCX document XML is not valid UTF-8: {e}"))?;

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
            Ok(Event::End(event)) if event.name().as_ref() == b"w:p" => {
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
        "python",
        "java",
        "javascript",
        "typescript",
        "react",
        "next.js",
        "angular",
        "vue",
        "tailwind",
        "node.js",
        "express",
        "rust",
        "golang",
        "go",
        "sql",
        "sqlite",
        "mysql",
        "postgresql",
        "mongodb",
        "redis",
        "docker",
        "kubernetes",
        "aws",
        "azure",
        "gcp",
        "git",
        "linux",
        "html",
        "css",
        "django",
        "flask",
        "fastapi",
        "spring",
        "laravel",
        "rest api",
        "graphql",
        "machine learning",
        "data analysis",
        "pandas",
        "excel",
        "power bi",
        "tableau",
        "flutter",
        "dart",
        "react native",
        "figma",
        "photoshop",
        "c++",
        "c#",
        "php",
        "ruby",
        "wordpress",
        "ci/cd",
        "microservices",
    ];
    let mut skills = Vec::new();
    for skill in known_skills {
        if contains_skill(&normalized, skill)
            && !skills
                .iter()
                .any(|v: &String| v.eq_ignore_ascii_case(skill))
        {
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
                || lower.contains("bit")
                || lower.contains("bsc")
                || lower.contains("b.sc")
                || lower.contains("tribhuvan")
                || lower.contains("university")
                || lower.contains("college")
                || lower.contains("diploma")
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
                || lower.contains("engineer")
                || lower.contains("developer")
                || lower.contains("intern")
                || lower.contains("freelance")
        })
        .take(10)
        .map(|line| (*line).to_string())
        .collect::<Vec<_>>();
    let certifications = lines
        .iter()
        .filter(|line| {
            let lower = line.to_lowercase();
            lower.contains("certification")
                || lower.contains("certified")
                || lower.contains("certificate")
                || lower.contains("coursera")
                || lower.contains("udemy")
        })
        .take(10)
        .map(|line| (*line).to_string())
        .collect::<Vec<_>>();
    let projects = lines
        .iter()
        .filter(|line| {
            let lower = line.to_lowercase();
            lower.contains("project")
                || lower.contains("built ")
                || lower.contains("developed ")
                || lower.contains("github.com")
                || lower.contains("system")
                || lower.contains("application")
        })
        .take(10)
        .map(|line| (*line).to_string())
        .collect::<Vec<_>>();

    serde_json::json!({
        "skills": skills,
        "education": education,
        "experience": experience,
        "certifications": certifications,
        "projects": projects,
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
    let same_url = !a.url.is_empty() && a.url.eq_ignore_ascii_case(&b.url);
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

pub fn explain_match(lead: &Lead, profile: &Profile) -> MatchExplanation {
    WeightedExplainableMatcher.explain(lead, profile, None, None)
}

pub fn explain_match_with_context(
    lead: &Lead,
    profile: &Profile,
    metadata: Option<&OpportunityMetadata>,
    idf: Option<&HashMap<String, f64>>,
) -> MatchExplanation {
    WeightedExplainableMatcher.explain(lead, profile, metadata, idf)
}

// LinkedIn OAuth handling

/// Returns the LinkedIn OAuth "Log in with LinkedIn" authorization URL.
/// The user completes this in their browser; LinkedIn redirects back with a
/// `code` that we exchange for an access token (see `exchange_linkedin_code`).
pub fn linkedin_auth_url(client_id: &str, redirect_uri: &str, state: &str, scope: &str) -> String {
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
    let body: serde_json::Value = resp.json().await.map_err(|e| format!("bad json: {}", e))?;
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
    let body: serde_json::Value = resp.json().await.map_err(|e| format!("bad json: {}", e))?;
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
    let expires = body.get("expires_in").and_then(|e| e.as_i64()).unwrap_or(0);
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

pub fn normalize_opportunity_url(raw: &str) -> Result<String, String> {
    let mut url = reqwest::Url::parse(raw.trim()).map_err(|_| "enter a valid http or https URL")?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(
            "opportunity URL must be an http or https address without embedded credentials".into(),
        );
    }
    url.set_fragment(None);
    let query: Vec<(String, String)> = url
        .query_pairs()
        .filter_map(|(key, value)| {
            let key_lower = key.to_ascii_lowercase();
            let tracking = key_lower.starts_with("utm_")
                || matches!(
                    key_lower.as_str(),
                    "fbclid" | "gclid" | "dclid" | "msclkid" | "igshid" | "mc_cid" | "mc_eid"
                );
            (!tracking).then(|| (key.into_owned(), value.into_owned()))
        })
        .collect();
    if url.query().is_some() {
        url.set_query(None);
        if !query.is_empty() {
            let mut query_builder = url.query_pairs_mut();
            for (key, value) in query {
                query_builder.append_pair(&key, &value);
            }
        }
    }
    Ok(url.to_string())
}

pub fn normalize_new_lead(lead: &mut NewLead) -> Result<(), String> {
    lead.source = lead.source.trim().to_ascii_lowercase();
    if lead.source.is_empty() || lead.source.len() > 50 {
        return Err("source must contain between 1 and 50 characters".into());
    }
    lead.title = lead.title.split_whitespace().collect::<Vec<_>>().join(" ");
    if lead.title.is_empty() || lead.title.len() > 300 {
        return Err("title must contain between 1 and 300 characters".into());
    }
    lead.description = lead.description.trim().to_string();
    if lead.description.len() > 100_000 {
        return Err("description must not exceed 100000 bytes".into());
    }
    if lead.source == "manual" && lead.url.starts_with("manual://") {
        lead.url = lead.url.trim().to_string();
    } else {
        lead.url = normalize_opportunity_url(&lead.url)?;
    }
    lead.location = lead.location.take().and_then(|value| {
        let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
        (!value.is_empty()).then_some(value)
    });
    lead.client_name = lead.client_name.take().and_then(|value| {
        let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
        (!value.is_empty()).then_some(value)
    });
    lead.budget = lead.budget.take().and_then(|value| {
        let value = value.trim().to_string();
        (!value.is_empty()).then_some(value)
    });
    lead.technologies = lead.technologies.take().and_then(|value| {
        let mut seen = std::collections::HashSet::new();
        let skills: Vec<String> = value
            .split(',')
            .map(str::trim)
            .filter(|skill| !skill.is_empty())
            .filter(|skill| seen.insert(skill.to_ascii_lowercase()))
            .map(str::to_string)
            .collect();
        (!skills.is_empty()).then(|| skills.join(", "))
    });
    lead.posted_date = lead.posted_date.take().and_then(|value| {
        let value = value.trim().to_string();
        (!value.is_empty()).then_some(value)
    });
    Ok(())
}

pub fn opportunity_availability_status(
    expiry_date: Option<&str>,
    last_checked_at: Option<&str>,
    verification_status: &str,
    now: chrono::NaiveDateTime,
) -> &'static str {
    use chrono::{NaiveDate, NaiveDateTime};

    if verification_status == "expired" {
        return "expired";
    }
    if let Some(expiry) = expiry_date.filter(|value| !value.trim().is_empty()) {
        let expiry_day = NaiveDate::parse_from_str(expiry, "%Y-%m-%d").or_else(|_| {
            chrono::DateTime::parse_from_rfc3339(expiry).map(|date| date.date_naive())
        });
        match expiry_day {
            Ok(day) if day <= now.date() => return "expired",
            Ok(_) => {}
            Err(_) => return "needs_review",
        }
    }
    if verification_status == "needs_review" {
        return "needs_review";
    }
    if let Some(checked) = last_checked_at.filter(|value| !value.trim().is_empty()) {
        let checked_at = chrono::DateTime::parse_from_rfc3339(checked)
            .map(|date| date.naive_utc())
            .or_else(|_| NaiveDateTime::parse_from_str(checked, "%Y-%m-%d %H:%M:%S%.f"));
        match checked_at {
            Ok(checked_at) if now.signed_duration_since(checked_at).num_days() >= 14 => {
                return "stale";
            }
            Ok(_) => {}
            Err(_) => return "needs_review",
        }
    }
    match verification_status {
        "active" | "source_verified" => "active",
        _ => "unverified",
    }
}

pub fn opportunity_availability_status_with_override(
    expiry_date: Option<&str>,
    last_checked_at: Option<&str>,
    verification_status: &str,
    availability_override: Option<&str>,
    now: chrono::NaiveDateTime,
) -> &'static str {
    let derived =
        opportunity_availability_status(expiry_date, last_checked_at, verification_status, now);
    match availability_override {
        Some("expired") => "expired",
        Some("needs_review") => "needs_review",
        Some("active") => {
            let Some(checked) = last_checked_at else {
                return derived;
            };
            let checked_at = chrono::DateTime::parse_from_rfc3339(checked)
                .map(|date| date.naive_utc())
                .or_else(|_| {
                    chrono::NaiveDateTime::parse_from_str(checked, "%Y-%m-%d %H:%M:%S%.f")
                });
            match checked_at {
                Ok(checked_at) if now.signed_duration_since(checked_at).num_days() >= 14 => {
                    if derived == "expired" {
                        "expired"
                    } else {
                        "stale"
                    }
                }
                Ok(_) => "active",
                Err(_) => "needs_review",
            }
        }
        _ => derived,
    }
}

pub fn rescore_leads(db: &Db, profile: &Profile, threshold: i64) -> Result<usize, rusqlite::Error> {
    let leads = db.list_leads(None, None, None, 10_000)?;
    let documents: Vec<String> = leads.iter().map(matching::lead_semantic_text).collect();
    let idf = matching::build_idf(&documents);
    let updates: Vec<(i64, i64, bool)> = leads
        .iter()
        .map(|lead| {
            let metadata = db.get_opportunity_metadata_record(lead.id);
            let score = score_lead_with_context(lead, profile, metadata.as_ref(), Some(&idf));
            let expired = metadata.as_ref().is_some_and(|metadata| {
                opportunity_availability_status_with_override(
                    metadata.expiry_date.as_deref(),
                    metadata.last_checked_at.as_deref(),
                    &metadata.verification_status,
                    metadata.availability_override.as_deref(),
                    chrono::Utc::now().naive_utc(),
                ) == "expired"
            });
            (lead.id, score, score >= threshold && !expired)
        })
        .collect();
    let updated = leads
        .iter()
        .zip(&updates)
        .filter(|(lead, (_, score, _))| lead.score != *score)
        .count();
    db.update_lead_scores_and_queue(&updates)?;
    Ok(updated)
}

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
        description: "Pasted manually. Add the role details and your fit notes, then run scoring."
            .to_string(),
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
    let host = reqwest::Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_ascii_lowercase))
        .unwrap_or_default();
    if host == "upwork.com" || host.ends_with(".upwork.com") {
        "upwork".into()
    } else if host == "fiverr.com" || host.ends_with(".fiverr.com") {
        "fiverr".into()
    } else if host == "freelancer.com" || host.ends_with(".freelancer.com") {
        "freelancer".into()
    } else if host == "indeed.com" || host.ends_with(".indeed.com") {
        "indeed".into()
    } else if host == "linkedin.com" || host.ends_with(".linkedin.com") {
        "linkedin".into()
    } else if host == "facebook.com" || host.ends_with(".facebook.com") || host == "fb.com" {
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
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn make_docx(xml: &str, extra_entries: usize) -> Vec<u8> {
        let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        archive.start_file("word/document.xml", options).unwrap();
        archive.write_all(xml.as_bytes()).unwrap();
        for index in 0..extra_entries {
            archive
                .start_file(
                    format!("word/extra-{index}.xml"),
                    SimpleFileOptions::default(),
                )
                .unwrap();
        }
        archive.finish().unwrap().into_inner()
    }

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

    #[derive(Deserialize)]
    struct EvaluationOpportunity {
        id: String,
        title: String,
        description: String,
        technologies: String,
        location: Option<String>,
        employment_type: Option<String>,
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
        let hits = relevance
            .iter()
            .take(k)
            .filter(|&&relevant| relevant)
            .count();
        Some(hits as f64 / k as f64)
    }

    fn recall_at_k(relevance: &[bool], k: usize) -> Option<f64> {
        let total_relevant = relevance.iter().filter(|&&relevant| relevant).count();
        if total_relevant == 0 || relevance.len() < k || k == 0 {
            return None;
        }
        let hits = relevance
            .iter()
            .take(k)
            .filter(|&&relevant| relevant)
            .count();
        Some(hits as f64 / total_relevant as f64)
    }

    fn reciprocal_rank(relevance: &[bool]) -> f64 {
        relevance
            .iter()
            .position(|&r| r)
            .map(|idx| 1.0 / (idx as f64 + 1.0))
            .unwrap_or(0.0)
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
            preferred_categories: vec![],
            preferred_employment_types: vec![],
            preferred_locations: vec![],
            remote_preference: None,
            entry_level_ok: false,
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
    fn experience_and_education_factors_are_opt_in_experiments() {
        let candidate = Profile {
            skills: vec!["Python".into()],
            experience: Some("Python internship".into()),
            education: Some("BCA".into()),
            ..profile()
        };
        let opportunity = Lead {
            title: "Junior Python Developer requiring BCA".into(),
            description: "Build Python services.".into(),
            technologies: Some("Python".into()),
            location: None,
            posted_date: None,
            ..lead()
        };

        let standard = WeightedExplainableMatcher.explain(&opportunity, &candidate, None, None);
        assert_eq!(standard.factor_breakdown.experience_education, 0);
        assert!(!standard.experience_match);
        assert!(!standard.education_match);

        let experimental = WeightedExplainableMatcher.explain_with_experimental_factors(
            &opportunity,
            &candidate,
            None,
            None,
        );
        assert_eq!(experimental.factor_breakdown.experience_education, 10);
        assert!(experimental.experience_match);
        assert!(experimental.education_match);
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
        assert!(explanation.missing_skills.is_empty());

        let matching_ai = Lead {
            title: "AI Engineer".into(),
            description: "Build AI workflows.".into(),
            location: None,
            technologies: Some("AI".into()),
            posted_date: None,
            ..lead
        };
        let ai_exp = explain_match(&matching_ai, &profile);
        assert!(!ai_exp.matched_skills.is_empty());
        assert!(ai_exp.score > 0);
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
            title: "React and TypeScript developer".into(),
            description: "Build React and TypeScript applications.".into(),
            location: None,
            technologies: Some("React, TypeScript".into()),
            posted_date: None,
            ..lead()
        };
        let unique_score = score_lead_against_profile(&partial_match, &profile);
        assert!(
            unique_score >= 60,
            "expected strong match score, got {unique_score}"
        );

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
        assert_eq!(
            score_lead_against_profile(&partial_match, &duplicate_profile),
            unique_score
        );
        assert!(explanation.matched_skills.iter().any(|s| s == "React"));
        assert!(explanation.matched_skills.iter().any(|s| s == "TypeScript"));
        assert!(explanation.missing_skills.is_empty());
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
        use crate::matching::{
            build_idf, lead_semantic_text, HybridSemanticMatcher, KeywordBaselineMatcher,
            OpportunityMatcher, WeightedExplainableMatcher,
        };

        let dataset: EvaluationDataset =
            serde_json::from_str(include_str!("../tests/fixtures/recommendation_eval.json"))
                .unwrap();

        let lead_pairs: Vec<(&EvaluationOpportunity, Lead, OpportunityMetadata)> = dataset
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
                let meta = OpportunityMetadata {
                    lead_id: 0,
                    employment_type: opportunity.employment_type.clone(),
                    location_scope: None,
                    expiry_date: None,
                    last_checked_at: None,
                    verification_status: "unverified".into(),
                    original_source_url: None,
                    duplicate_of: None,
                    review_status: "active".into(),
                    availability_override: None,
                };
                (opportunity, lead, meta)
            })
            .collect();

        let docs: Vec<String> = lead_pairs
            .iter()
            .map(|(_, lead, _)| lead_semantic_text(lead))
            .collect();
        let idf = build_idf(&docs);

        let eval_matcher = |matcher: &dyn OpportunityMatcher| -> (f64, f64, f64, f64) {
            let mut total_hits = 0usize;
            let mut total_relevant = 0usize;
            let mut selected = 0usize;
            let mut mrr_sum = 0.0f64;

            for candidate in &dataset.profiles {
                let prof = Profile {
                    title: candidate.title.clone(),
                    skills: candidate.skills.clone(),
                    location: candidate.location.clone(),
                    experience: candidate.experience.clone(),
                    education: candidate.education.clone(),
                    preferred_categories: candidate.preferred_categories.clone(),
                    preferred_employment_types: candidate.preferred_employment_types.clone(),
                    preferred_locations: candidate.preferred_locations.clone(),
                    remote_preference: candidate.remote_preference.clone(),
                    entry_level_ok: candidate.entry_level_ok,
                    ..profile()
                };
                let mut ranked: Vec<(&EvaluationOpportunity, i64)> = lead_pairs
                    .iter()
                    .map(|(opp, lead, meta)| {
                        let exp = matcher.explain(lead, &prof, Some(meta), Some(&idf));
                        assert!((0..=100).contains(&exp.score));
                        (*opp, exp.score)
                    })
                    .collect();
                ranked.sort_by(|(a, score_a), (b, score_b)| {
                    score_b.cmp(score_a).then_with(|| a.id.cmp(&b.id))
                });
                let relevance: Vec<bool> = ranked
                    .iter()
                    .map(|(opp, _)| {
                        dataset.labels.iter().any(|label| {
                            label.profile_id == candidate.id
                                && label.opportunity_id == opp.id
                                && label.relevant
                        })
                    })
                    .collect();
                let _p = precision_at_k(&relevance, dataset.k).unwrap();
                let _r = recall_at_k(&relevance, dataset.k).unwrap();
                let hits = relevance.iter().take(dataset.k).filter(|&&r| r).count();
                total_hits += hits;
                total_relevant += relevance.iter().filter(|&&r| r).count();
                selected += dataset.k;
                mrr_sum += reciprocal_rank(&relevance);
            }
            let p_at_k = total_hits as f64 / selected as f64;
            let r_at_k = total_hits as f64 / total_relevant as f64;
            let f1 = if p_at_k + r_at_k == 0.0 {
                0.0
            } else {
                2.0 * p_at_k * r_at_k / (p_at_k + r_at_k)
            };
            let mrr = mrr_sum / dataset.profiles.len() as f64;
            (p_at_k, r_at_k, f1, mrr)
        };

        let (kp, kr, kf1, kmrr) = eval_matcher(&KeywordBaselineMatcher);
        let (wp, wr, wf1, wmrr) = eval_matcher(&WeightedExplainableMatcher);
        let (hp, hr, hf1, hmrr) = eval_matcher(&HybridSemanticMatcher);

        println!(
            "eval k={}: keyword(P={:.3}, R={:.3}, F1={:.3}, MRR={:.3}) | weighted(P={:.3}, R={:.3}, F1={:.3}, MRR={:.3}) | hybrid(P={:.3}, R={:.3}, F1={:.3}, MRR={:.3})",
            dataset.k, kp, kr, kf1, kmrr, wp, wr, wf1, wmrr, hp, hr, hf1, hmrr
        );
        assert!(
            hp >= kp,
            "hybrid precision should meet or exceed keyword baseline"
        );
        assert!(
            hr >= 0.80,
            "expected high recall@3 for hybrid matcher, got {hr:.3}"
        );
        assert!(
            hmrr >= 0.85,
            "expected high MRR for hybrid matcher, got {hmrr:.3}"
        );
    }

    #[test]
    fn full_skill_match_scores_high() {
        let p = profile();
        let l = Lead {
            title: "Full stack role: React + Rust + Python".into(),
            description:
                "Prefer someone strong in React front-end, Rust services and Python tooling.".into(),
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
        assert_eq!(drafts.len(), 4);
        assert!(drafts.iter().any(|d| d.medium == "cover_letter"));
        let email_subject = drafts.iter().find(|d| d.medium == "email").unwrap();
        assert!(email_subject.subject.as_deref().unwrap().contains(&l.title));
        assert!(email_subject.body.contains("Aarav"));
        assert!(email_subject.body.contains("React"));
        assert!(email_subject.body.contains("Acme"));
    }

    #[test]
    fn outreach_templates_do_not_fill_missing_profile_facts_with_claims() {
        let p = Profile {
            name: None,
            title: None,
            email: None,
            skills: vec![],
            experience: None,
            education: None,
            portfolio: None,
            linkedin: None,
            ..profile()
        };
        for draft in generate_outreach(&lead(), &p) {
            let body = draft.body.to_ascii_lowercase();
            assert!(!body.contains("years of"));
            assert!(!body.contains("freelance developer"));
            assert!(!body.contains("experience in my skills"));
            assert!(!body.contains("hands-on experience"));
            assert!(!body.contains("available on request"));
        }
    }

    #[test]
    fn builds_linkedin_auth_url() {
        let url = linkedin_auth_url(
            "cid",
            "http://localhost:5173/callback",
            "state123",
            "openid profile email",
        );
        assert!(url.contains("response_type=code"));
        assert!(url.contains("client_id=cid"));
        assert!(url.contains("redirect_uri=http%3A%2F%2Flocalhost%3A5173%2Fcallback"));
        assert!(url.contains("state=state123"));
    }

    #[test]
    fn guesses_sources_and_builds_manual_lead() {
        assert_eq!(guess_source("https://www.upwork.com/jobs/~x"), "upwork");
        assert_eq!(
            guess_source("https://www.facebook.com/groups/123"),
            "facebook"
        );
        assert_eq!(
            guess_source("https://www.indeed.com/viewjob?jk=9"),
            "indeed"
        );
        assert_eq!(
            guess_source("https://upwork.example.invalid/jobs/123"),
            "manual"
        );
        let l = lead_from_url("https://www.linkedin.com/jobs/view/123");
        assert_eq!(l.source, "linkedin");
        assert!(l.url.contains("linkedin"));
    }

    #[test]
    fn normalizes_opportunity_urls_and_rejects_non_web_schemes_or_credentials() {
        assert_eq!(
            normalize_opportunity_url(" HTTPS://Example.COM/jobs/1#details ").unwrap(),
            "https://example.com/jobs/1"
        );
        assert_eq!(
            normalize_opportunity_url(
                "https://example.com/jobs/1?utm_source=newsletter&job=42&fbclid=tracking"
            )
            .unwrap(),
            "https://example.com/jobs/1?job=42"
        );
        assert!(normalize_opportunity_url("javascript:alert(1)").is_err());
        assert!(normalize_opportunity_url("https://user:pass@example.com/job").is_err());
    }

    #[test]
    fn normalizes_imported_listing_fields_and_deduplicates_skills() {
        let mut opportunity = NewLead {
            source: " Manual ".into(),
            title: "  Frontend   Engineer ".into(),
            description: "  Build UI  ".into(),
            url: "https://Example.com/job#role".into(),
            budget: None,
            budget_min: None,
            budget_max: None,
            currency: None,
            location: Some("  Remote   Nepal ".into()),
            technologies: Some("React, rust, React, TypeScript ".into()),
            client_name: Some(" Acme   Inc ".into()),
            posted_date: None,
        };
        normalize_new_lead(&mut opportunity).unwrap();
        assert_eq!(opportunity.title, "Frontend Engineer");
        assert_eq!(opportunity.url, "https://example.com/job");
        assert_eq!(opportunity.location.as_deref(), Some("Remote Nepal"));
        assert_eq!(
            opportunity.technologies.as_deref(),
            Some("React, rust, TypeScript")
        );
        assert_eq!(opportunity.client_name.as_deref(), Some("Acme Inc"));
    }

    #[test]
    fn freshness_status_distinguishes_active_stale_expired_and_unverified() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 3, 10)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        assert_eq!(
            opportunity_availability_status(None, None, "unverified", now),
            "unverified"
        );
        assert_eq!(
            opportunity_availability_status(None, Some("2026-03-09 12:00:00"), "active", now),
            "active"
        );
        assert_eq!(
            opportunity_availability_status(None, Some("2026-02-20 12:00:00"), "active", now),
            "stale"
        );
        assert_eq!(
            opportunity_availability_status(
                Some("2026-03-09"),
                Some("2026-03-09 12:00:00"),
                "active",
                now
            ),
            "expired"
        );
        assert_eq!(
            opportunity_availability_status(Some("not-a-date"), None, "active", now),
            "needs_review"
        );
        assert_eq!(
            opportunity_availability_status_with_override(
                None,
                Some("2026-03-09 12:00:00"),
                "source_verified",
                Some("expired"),
                now,
            ),
            "expired"
        );
        assert_eq!(
            opportunity_availability_status_with_override(
                None,
                Some("2026-03-09 12:00:00"),
                "unverified",
                Some("active"),
                now,
            ),
            "active"
        );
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
    fn docx_extraction_rejects_malformed_archives() {
        let result = extract_docx_text(b"not a zip archive");
        assert!(result.unwrap_err().contains("invalid DOCX archive"));
    }

    #[test]
    fn docx_extraction_rejects_excessive_archive_entries() {
        let content = make_docx(
            "<w:document><w:p><w:t>resume</w:t></w:p></w:document>",
            MAX_DOCX_ENTRIES,
        );
        let result = extract_docx_text(&content);
        assert!(result.unwrap_err().contains("too many entries"));
    }

    #[test]
    fn docx_extraction_rejects_oversized_decompressed_xml() {
        let oversized_text = "A".repeat(MAX_DOCX_XML_BYTES + 1);
        let xml = format!("<w:document><w:p><w:t>{oversized_text}</w:t></w:p></w:document>");
        let content = make_docx(&xml, 0);
        let result = extract_docx_text(&content);
        assert!(result.unwrap_err().contains("decompressed size limit"));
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
        let candidate = Profile {
            skills: vec!["Python".into(), "Java".into(), "SQL".into(), "React".into()],
            ..profile()
        };
        let explanation = explain_match(
            &Lead {
                title: "Backend Developer (Python, Django, SQL, REST API)".into(),
                description: "Build web APIs using Python, Django, SQL, and REST API.".into(),
                technologies: Some("Python, Django, SQL, REST API".into()),
                ..lead()
            },
            &candidate,
        );
        assert!(explanation.matched_skills.iter().any(|s| s == "Python"));
        assert!(explanation.matched_skills.iter().any(|s| s == "SQL"));
        assert!(explanation.missing_skills.iter().any(|s| s == "Django"));
        assert!(explanation.missing_skills.iter().any(|s| s == "REST API"));
        assert!(explanation.partial_skills.iter().any(|s| s == "Django"));
        assert!(explanation.score > 0);
    }

    #[test]
    fn skill_gap_analysis_generates_roadmap_with_verified_resources() {
        let candidate = Profile {
            skills: vec!["Python".into(), "SQL".into()],
            ..profile()
        };
        let job = Lead {
            title: "Python Django & Docker Engineer".into(),
            description: "Build APIs with Python, Django, SQL, and Docker.".into(),
            technologies: Some("Python, Django, SQL, Docker".into()),
            ..lead()
        };
        let report = matching::analyze_skill_gap(&[job], &candidate, "single_opportunity");
        assert!(report.possessed_skills.iter().any(|s| s == "Python"));
        assert!(report.possessed_skills.iter().any(|s| s == "SQL"));
        assert!(report.missing_skills.iter().any(|s| s == "Django"));
        assert!(report.missing_skills.iter().any(|s| s == "Docker"));
        assert!(report.partial_skills.iter().any(|s| s == "Django"));
        assert!(!report.roadmap.is_empty());
        assert!(report
            .roadmap
            .iter()
            .all(|step| step.plan_source_type == "system_generated"
                && !step.verified_resources.is_empty()));
    }
}

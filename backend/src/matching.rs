//! Modular opportunity matching, semantic TF-IDF similarity, and skill-gap
//! analysis engine.
//!
//! Designed so different matching strategies (`KeywordBaselineMatcher`,
//! `WeightedExplainableMatcher`, `HybridSemanticMatcher`) implement the same
//! `OpportunityMatcher` interface and can be evaluated side-by-side.

use crate::hunt::Profile;
use crate::models::{Lead, OpportunityMetadata};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactorBreakdown {
    pub skills: i64,
    pub experience_education: i64,
    pub location: i64,
    pub preferences: i64,
    pub recency: i64,
    pub semantic: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchExplanation {
    pub score: i64,
    pub algorithm: String,
    pub matched_skills: Vec<String>,
    pub partial_skills: Vec<String>,
    pub missing_skills: Vec<String>,
    pub location_match: bool,
    pub recency_match: bool,
    pub experience_match: bool,
    pub education_match: bool,
    pub employment_match: bool,
    pub semantic_similarity: f64,
    pub factor_breakdown: FactorBreakdown,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearningResource {
    pub title: String,
    pub provider: String,
    pub url: String,
    pub source_type: String, // "verified_external_resource"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoadmapStep {
    pub skill: String,
    pub priority: String,
    pub demand_count: usize,
    pub relation: String, // "missing" | "partial"
    pub reason: String,
    pub generated_plan: String,
    pub plan_source_type: String, // "system_generated"
    pub verified_resources: Vec<LearningResource>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillGapReport {
    pub scope: String,
    pub opportunity_id: Option<i64>,
    pub opportunity_title: Option<String>,
    pub possessed_skills: Vec<String>,
    pub partial_skills: Vec<String>,
    pub missing_skills: Vec<String>,
    pub readiness_percent: i64,
    pub roadmap: Vec<RoadmapStep>,
}

pub trait OpportunityMatcher {
    fn name(&self) -> &'static str;
    fn explain(
        &self,
        lead: &Lead,
        profile: &Profile,
        metadata: Option<&OpportunityMetadata>,
        corpus_idf: Option<&HashMap<String, f64>>,
    ) -> MatchExplanation;
}

pub struct KeywordBaselineMatcher;
pub struct WeightedExplainableMatcher;
pub struct HybridSemanticMatcher;

/// Known canonical skills + aliases so variations like `js`/`javascript` or
/// `postgres`/`postgresql` are normalized consistently.
pub fn canonical_skill(raw: &str) -> String {
    let norm = raw.trim().to_lowercase();
    match norm.as_str() {
        "js" | "ecmascript" => "javascript".into(),
        "ts" => "typescript".into(),
        "reactjs" | "react.js" => "react".into(),
        "nextjs" | "next" => "next.js".into(),
        "vuejs" | "vue.js" => "vue".into(),
        "nodejs" | "node" => "node.js".into(),
        "postgres" | "psql" => "postgresql".into(),
        "golang" => "go".into(),
        "rest" | "restful" | "rest apis" | "restful api" | "restful apis" => "rest api".into(),
        "csharp" | "c sharp" => "c#".into(),
        "cpp" => "c++".into(),
        "py" => "python".into(),
        "ml" => "machine learning".into(),
        "ai" => "artificial intelligence".into(),
        "html5" => "html".into(),
        "css3" => "css".into(),
        "tailwindcss" => "tailwind".into(),
        "cicd" | "ci cd" => "ci/cd".into(),
        "aws lambda" => "aws".into(),
        "react-native" => "react native".into(),
        "powerbi" => "power bi".into(),
        _ => norm,
    }
}

fn display_skill_name(canonical: &str) -> String {
    match canonical {
        "javascript" => "JavaScript".into(),
        "typescript" => "TypeScript".into(),
        "react" => "React".into(),
        "next.js" => "Next.js".into(),
        "vue" => "Vue".into(),
        "angular" => "Angular".into(),
        "node.js" => "Node.js".into(),
        "express" => "Express".into(),
        "python" => "Python".into(),
        "django" => "Django".into(),
        "flask" => "Flask".into(),
        "fastapi" => "FastAPI".into(),
        "java" => "Java".into(),
        "spring" => "Spring".into(),
        "rust" => "Rust".into(),
        "go" => "Go".into(),
        "sql" => "SQL".into(),
        "mysql" => "MySQL".into(),
        "postgresql" => "PostgreSQL".into(),
        "sqlite" => "SQLite".into(),
        "mongodb" => "MongoDB".into(),
        "redis" => "Redis".into(),
        "docker" => "Docker".into(),
        "kubernetes" => "Kubernetes".into(),
        "aws" => "AWS".into(),
        "azure" => "Azure".into(),
        "gcp" => "GCP".into(),
        "git" => "Git".into(),
        "linux" => "Linux".into(),
        "html" => "HTML".into(),
        "css" => "CSS".into(),
        "tailwind" => "Tailwind CSS".into(),
        "rest api" => "REST API".into(),
        "graphql" => "GraphQL".into(),
        "machine learning" => "Machine Learning".into(),
        "data analysis" => "Data Analysis".into(),
        "pandas" => "Pandas".into(),
        "excel" => "Excel".into(),
        "power bi" => "Power BI".into(),
        "tableau" => "Tableau".into(),
        "flutter" => "Flutter".into(),
        "dart" => "Dart".into(),
        "react native" => "React Native".into(),
        "figma" => "Figma".into(),
        "php" => "PHP".into(),
        "laravel" => "Laravel".into(),
        "wordpress" => "WordPress".into(),
        "c++" => "C++".into(),
        "c#" => "C#".into(),
        "ci/cd" => "CI/CD".into(),
        "microservices" => "Microservices".into(),
        "artificial intelligence" => "Artificial Intelligence".into(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        }
    }
}

pub fn contains_skill_boundary(text: &str, skill: &str) -> bool {
    let needle = skill.trim().to_lowercase();
    if needle.is_empty() {
        return false;
    }
    let hay = text.to_lowercase();
    hay.match_indices(&needle).any(|(start, matched)| {
        let end = start + matched.len();
        let starts_ok = hay[..start]
            .chars()
            .next_back()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);
        let ends_ok = hay[end..]
            .chars()
            .next()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);
        starts_ok && ends_ok
    })
}

fn known_skill_lexicon() -> &'static [&'static str] {
    &[
        "python", "java", "javascript", "js", "typescript", "ts", "react", "reactjs",
        "next.js", "nextjs", "angular", "vue", "tailwind", "node.js", "nodejs", "express",
        "rust", "golang", "go", "sql", "sqlite", "mysql", "postgresql", "postgres",
        "mongodb", "redis", "docker", "kubernetes", "aws", "azure", "gcp", "git",
        "linux", "html", "css", "django", "flask", "fastapi", "spring", "laravel",
        "rest api", "rest", "restful", "graphql", "machine learning", "data analysis",
        "pandas", "excel", "power bi", "tableau", "flutter", "dart", "react native",
        "figma", "photoshop", "c++", "c#", "php", "ruby", "wordpress", "ci/cd",
        "microservices", "artificial intelligence", "ai", "ml",
    ]
}

/// Extract canonical required skills from an opportunity's `technologies`
/// field plus known skills mentioned in its title and description.
pub fn extract_opportunity_skills(lead: &Lead) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut skills = Vec::new();

    if let Some(techs) = lead.technologies.as_deref() {
        for raw in techs.split(',') {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let canon = canonical_skill(trimmed);
            if seen.insert(canon.clone()) {
                skills.push(display_skill_name(&canon));
            }
        }
    }

    let text = format!("{} {}", lead.title, lead.description).to_lowercase();
    for term in known_skill_lexicon() {
        if contains_skill_boundary(&text, term) {
            let canon = canonical_skill(term);
            if seen.insert(canon.clone()) {
                skills.push(display_skill_name(&canon));
            }
        }
    }

    skills
}

fn candidate_skill_set(profile: &Profile) -> HashSet<String> {
    profile
        .skills
        .iter()
        .map(|s| canonical_skill(s))
        .filter(|s| !s.is_empty())
        .collect()
}

fn related_prerequisites(canonical_required: &str) -> &'static [&'static str] {
    match canonical_required {
        "django" | "flask" | "fastapi" | "pandas" | "machine learning" => &["python"],
        "next.js" | "react native" | "angular" | "vue" => &["react", "javascript", "typescript"],
        "react" | "node.js" | "express" | "typescript" => &["javascript"],
        "javascript" => &["typescript", "html", "css"],
        "postgresql" | "mysql" | "sqlite" => &["sql"],
        "sql" => &["postgresql", "mysql", "sqlite"],
        "spring" => &["java"],
        "laravel" | "wordpress" => &["php"],
        "flutter" => &["dart", "react native"],
        "dart" => &["flutter"],
        "graphql" => &["rest api"],
        "rest api" => &["graphql", "django", "flask", "fastapi", "express", "spring"],
        "kubernetes" => &["docker", "linux"],
        "docker" => &["linux", "ci/cd"],
        "tailwind" => &["css", "html"],
        _ => &[],
    }
}

pub fn posted_recently(date: &str) -> bool {
    let now = chrono::Utc::now();
    let parsed = chrono::DateTime::parse_from_rfc2822(date)
        .map(|d| d.with_timezone(&chrono::Utc))
        .or_else(|_| chrono::DateTime::parse_from_rfc3339(date).map(|d| d.with_timezone(&chrono::Utc)));
    if let Ok(ts) = parsed {
        let age = now.signed_duration_since(ts);
        return age >= chrono::Duration::zero() && age <= chrono::Duration::days(14);
    }
    if let Ok(d) = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d") {
        let age = now.date_naive().signed_duration_since(d);
        return (0..=14).contains(&age.num_days());
    }
    false
}

fn evaluate_skills(
    lead: &Lead,
    profile: &Profile,
) -> (Vec<String>, Vec<String>, Vec<String>, f64) {
    let cand_set = candidate_skill_set(profile);
    let required = extract_opportunity_skills(lead);
    if required.is_empty() {
        // If an opportunity has no identifiable skill tags, fall back cleanly
        // to checking how many candidate skills appear in free text.
        if cand_set.is_empty() {
            return (vec![], vec![], vec![], 0.0);
        }
        let hay = format!("{} {}", lead.title, lead.description).to_lowercase();
        let mut matched = Vec::new();
        for skill in &profile.skills {
            let trimmed = skill.trim();
            if !trimmed.is_empty()
                && contains_skill_boundary(&hay, trimmed)
                && !matched.iter().any(|m: &String| m.eq_ignore_ascii_case(trimmed))
            {
                matched.push(trimmed.to_string());
            }
        }
        let ratio = if matched.is_empty() { 0.0 } else { 0.5 };
        return (matched, vec![], vec![], ratio);
    }

    let mut matched = Vec::new();
    let mut partial = Vec::new();
    let mut missing = Vec::new();
    let mut points = 0.0f64;

    for req_display in &required {
        let canon = canonical_skill(req_display);
        if cand_set.contains(&canon) {
            matched.push(req_display.clone());
            points += 1.0;
        } else if related_prerequisites(&canon)
            .iter()
            .any(|prereq| cand_set.contains(*prereq))
        {
            partial.push(req_display.clone());
            missing.push(req_display.clone());
            points += 0.5;
        } else {
            missing.push(req_display.clone());
        }
    }

    let ratio = (points / required.len() as f64).clamp(0.0, 1.0);
    (matched, partial, missing, ratio)
}

fn evaluate_location(
    lead: &Lead,
    profile: &Profile,
    metadata: Option<&OpportunityMetadata>,
) -> (bool, i64) {
    let lead_loc = lead.location.as_deref().unwrap_or("").to_lowercase();
    let scope = metadata
        .and_then(|m| m.location_scope.as_deref())
        .unwrap_or("")
        .to_lowercase();
    let is_remote_job = lead_loc.contains("remote") || scope == "remote";
    let remote_pref = profile
        .remote_preference
        .as_deref()
        .unwrap_or("any")
        .to_lowercase();

    if is_remote_job {
        if remote_pref == "onsite" {
            return (false, 5);
        }
        return (true, 15);
    }

    let mut preferred_locs: Vec<String> = profile
        .preferred_locations
        .iter()
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty())
        .collect();
    if let Some(loc) = profile.location.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        preferred_locs.push(loc.to_lowercase());
    }

    if !lead_loc.is_empty() && !preferred_locs.is_empty() {
        if preferred_locs
            .iter()
            .any(|pref| lead_loc.contains(pref) || pref.contains(&lead_loc))
        {
            return (true, 15);
        }
        // Nepal-wide city fallback: e.g. Kathmandu/Lalitpur/Pokhara <-> Nepal
        let nepal_cities = ["kathmandu", "lalitpur", "bhaktapur", "pokhara", "biratnagar", "nepal"];
        let job_in_nepal = nepal_cities.iter().any(|c| lead_loc.contains(c)) || scope == "nepal";
        let cand_in_nepal = preferred_locs
            .iter()
            .any(|p| nepal_cities.iter().any(|c| p.contains(c)));
        if job_in_nepal && cand_in_nepal {
            return (true, 12);
        }
    }
    (false, 0)
}

fn evaluate_experience_and_education(lead: &Lead, profile: &Profile) -> (bool, bool, i64) {
    let text = format!("{} {}", lead.title, lead.description).to_lowercase();
    let cand_exp = profile.experience.as_deref().unwrap_or("").to_lowercase();
    let cand_edu = profile.education.as_deref().unwrap_or("").to_lowercase();

    let is_entry_job = text.contains("intern")
        || text.contains("junior")
        || text.contains("entry")
        || text.contains("fresh graduate")
        || text.contains("trainee");
    let is_senior_job = text.contains("senior")
        || text.contains("lead ")
        || text.contains("principal")
        || text.contains("5+ years")
        || text.contains("7+ years");

    let exp_match = if is_entry_job {
        profile.entry_level_ok || cand_exp.contains("intern") || !cand_exp.is_empty()
    } else if is_senior_job {
        cand_exp.contains("5")
            || cand_exp.contains("6")
            || cand_exp.contains("7")
            || cand_exp.contains("senior")
            || cand_exp.contains("lead")
    } else {
        !cand_exp.is_empty()
    };

    let requires_degree = text.contains("bachelor")
        || text.contains("degree")
        || text.contains("bca")
        || text.contains("b.sc")
        || text.contains("computer science")
        || text.contains("graduate");
    let edu_match = if requires_degree {
        cand_edu.contains("bachelor")
            || cand_edu.contains("bca")
            || cand_edu.contains("bit")
            || cand_edu.contains("b.sc")
            || cand_edu.contains("master")
            || cand_edu.contains("b.tech")
            || cand_edu.contains("computer")
            || cand_edu.contains("degree")
    } else {
        !cand_edu.is_empty()
    };

    let mut pts = 0i64;
    if exp_match {
        pts += 5;
    }
    if edu_match {
        pts += 5;
    }
    (exp_match, edu_match, pts)
}

fn evaluate_preferences(
    lead: &Lead,
    profile: &Profile,
    metadata: Option<&OpportunityMetadata>,
) -> (bool, i64) {
    let text = format!(
        "{} {} {}",
        lead.title,
        lead.description,
        metadata
            .and_then(|m| m.employment_type.as_deref())
            .unwrap_or("")
    )
    .to_lowercase();

    let emp_match = !profile.preferred_employment_types.is_empty()
        && profile.preferred_employment_types.iter().any(|pref| {
            let p = pref.to_lowercase().replace('_', " ");
            let p_hyphen = pref.to_lowercase().replace('_', "-");
            text.contains(&p)
                || text.contains(&p_hyphen)
                || (pref == "freelance"
                    && matches!(lead.source.as_str(), "upwork" | "fiverr" | "freelancer"))
        });

    let cat_match = !profile.preferred_categories.is_empty()
        && profile
            .preferred_categories
            .iter()
            .any(|cat| text.contains(&cat.to_lowercase()));

    let pts = match (emp_match, cat_match) {
        (true, true) => 10,
        (true, false) | (false, true) => 6,
        (false, false) => 0,
    };
    (emp_match || cat_match, pts)
}

/// Tokenize text into normalized unigrams + bigrams for TF-IDF semantic similarity.
pub fn semantic_tokens(text: &str) -> Vec<String> {
    let unigrams: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '+' && c != '#')
        .map(canonical_skill)
        .filter(|t| t.len() >= 2)
        .collect();
    let mut tokens = unigrams.clone();
    for pair in unigrams.windows(2) {
        tokens.push(format!("{}_{}", pair[0], pair[1]));
    }
    tokens
}

pub fn build_idf(documents: &[String]) -> HashMap<String, f64> {
    let n = documents.len().max(1) as f64;
    let mut df: HashMap<String, usize> = HashMap::new();
    for doc in documents {
        let unique: HashSet<String> = semantic_tokens(doc).into_iter().collect();
        for tok in unique {
            *df.entry(tok).or_insert(0) += 1;
        }
    }
    df.into_iter()
        .map(|(tok, count)| (tok, ((n + 1.0) / (count as f64 + 1.0)).ln() + 1.0))
        .collect()
}

pub fn tfidf_cosine_similarity(
    a_text: &str,
    b_text: &str,
    idf: Option<&HashMap<String, f64>>,
) -> f64 {
    fn tf_vec(text: &str, idf: Option<&HashMap<String, f64>>) -> HashMap<String, f64> {
        let tokens = semantic_tokens(text);
        if tokens.is_empty() {
            return HashMap::new();
        }
        let mut counts: HashMap<String, f64> = HashMap::new();
        for t in &tokens {
            *counts.entry(t.clone()).or_insert(0.0) += 1.0;
        }
        let len = tokens.len() as f64;
        counts
            .into_iter()
            .map(|(tok, c)| {
                let w = idf.and_then(|m| m.get(&tok).copied()).unwrap_or(1.0);
                (tok, (c / len) * w)
            })
            .collect()
    }

    let va = tf_vec(a_text, idf);
    let vb = tf_vec(b_text, idf);
    if va.is_empty() || vb.is_empty() {
        return 0.0;
    }
    let dot: f64 = va
        .iter()
        .filter_map(|(k, v)| vb.get(k).map(|bv| v * bv))
        .sum();
    let norm_a: f64 = va.values().map(|v| v * v).sum::<f64>().sqrt();
    let norm_b: f64 = vb.values().map(|v| v * v).sum::<f64>().sqrt();
    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        (dot / (norm_a * norm_b)).clamp(0.0, 1.0)
    }
}

pub fn profile_semantic_text(profile: &Profile) -> String {
    format!(
        "{} {} {} {} {} {} {}",
        profile.title.as_deref().unwrap_or(""),
        profile.skills.join(" "),
        profile.bio.as_deref().unwrap_or(""),
        profile.experience.as_deref().unwrap_or(""),
        profile.education.as_deref().unwrap_or(""),
        profile.preferred_categories.join(" "),
        profile.preferred_employment_types.join(" ")
    )
}

pub fn lead_semantic_text(lead: &Lead) -> String {
    format!(
        "{} {} {} {}",
        lead.title,
        lead.technologies.as_deref().unwrap_or(""),
        lead.description,
        lead.location.as_deref().unwrap_or("")
    )
}

impl OpportunityMatcher for KeywordBaselineMatcher {
    fn name(&self) -> &'static str {
        "keyword_baseline"
    }

    fn explain(
        &self,
        lead: &Lead,
        profile: &Profile,
        _metadata: Option<&OpportunityMetadata>,
        _corpus_idf: Option<&HashMap<String, f64>>,
    ) -> MatchExplanation {
        let (matched, partial, missing, ratio) = evaluate_skills(lead, profile);
        let skills_pts = (ratio * 100.0).round() as i64;
        let mut reasons = Vec::new();
        if !matched.is_empty() {
            reasons.push(format!("Keyword overlap matched: {}", matched.join(", ")));
        }
        if !missing.is_empty() {
            reasons.push(format!("Missing keywords: {}", missing.join(", ")));
        }
        MatchExplanation {
            score: skills_pts.clamp(0, 100),
            algorithm: self.name().into(),
            matched_skills: matched,
            partial_skills: partial,
            missing_skills: missing,
            location_match: false,
            recency_match: false,
            experience_match: false,
            education_match: false,
            employment_match: false,
            semantic_similarity: 0.0,
            factor_breakdown: FactorBreakdown {
                skills: skills_pts,
                experience_education: 0,
                location: 0,
                preferences: 0,
                recency: 0,
                semantic: 0,
            },
            reasons,
        }
    }
}

impl WeightedExplainableMatcher {
    pub fn explain_with_experimental_factors(
        &self,
        lead: &Lead,
        profile: &Profile,
        metadata: Option<&OpportunityMetadata>,
        corpus_idf: Option<&HashMap<String, f64>>,
    ) -> MatchExplanation {
        self.explain_inner(lead, profile, metadata, corpus_idf, true)
    }

    fn explain_inner(
        &self,
        lead: &Lead,
        profile: &Profile,
        metadata: Option<&OpportunityMetadata>,
        _corpus_idf: Option<&HashMap<String, f64>>,
        include_experimental_factors: bool,
    ) -> MatchExplanation {
        let (matched, partial, missing, skill_ratio) = evaluate_skills(lead, profile);
        let has_exp_edu = include_experimental_factors
            && (profile.experience.as_deref().is_some_and(|s| !s.trim().is_empty())
                || profile.education.as_deref().is_some_and(|s| !s.trim().is_empty()));
        let has_prefs = !profile.preferred_employment_types.is_empty()
            || !profile.preferred_categories.is_empty();
        let max_skill_pts = match (has_exp_edu, has_prefs) {
            (true, true) => 55.0,
            (true, false) | (false, true) => 65.0,
            (false, false) => 75.0,
        };
        let skills_pts = (skill_ratio * max_skill_pts).round() as i64;

        let (location_match, location_pts) = evaluate_location(lead, profile, metadata);
        let recency_match = lead.posted_date.as_deref().map(posted_recently).unwrap_or(false);
        let recency_pts = if recency_match { 10 } else { 0 };
        let (exp_match, edu_match, raw_exp_edu_pts) = if has_exp_edu {
            evaluate_experience_and_education(lead, profile)
        } else {
            (false, false, 0)
        };
        // Only award experience/education bonus when there is at least minimal
        // domain/skill overlap so completely unrelated roles (e.g. Accountant
        // for a software developer) still score low.
        let exp_edu_pts = if skill_ratio > 0.0 { raw_exp_edu_pts } else { 0 };
        let (emp_match, raw_pref_pts) = if has_prefs {
            evaluate_preferences(lead, profile, metadata)
        } else {
            (false, 0)
        };
        let pref_pts = if skill_ratio > 0.0 { raw_pref_pts } else { 0 };

        let total = (skills_pts + location_pts + recency_pts + exp_edu_pts + pref_pts).clamp(0, 100);
        let mut reasons = Vec::new();
        if !matched.is_empty() {
            reasons.push(format!("Matched skills: {}", matched.join(", ")));
        }
        if !partial.is_empty() {
            reasons.push(format!("Related skills transferable to: {}", partial.join(", ")));
        }
        if !missing.is_empty() {
            reasons.push(format!("Missing required skills: {}", missing.join(", ")));
        }
        if location_match {
            reasons.push("Location or remote work preference matches".into());
        }
        if exp_match || edu_match {
            reasons.push("Experience or education background aligns".into());
        }
        if emp_match {
            reasons.push("Matches preferred employment type or category".into());
        }
        if recency_match {
            reasons.push("Recently posted (within 14 days)".into());
        }

        MatchExplanation {
            score: total,
            algorithm: self.name().into(),
            matched_skills: matched,
            partial_skills: partial,
            missing_skills: missing,
            location_match,
            recency_match,
            experience_match: exp_match,
            education_match: edu_match,
            employment_match: emp_match,
            semantic_similarity: 0.0,
            factor_breakdown: FactorBreakdown {
                skills: skills_pts,
                experience_education: exp_edu_pts,
                location: location_pts,
                preferences: pref_pts,
                recency: recency_pts,
                semantic: 0,
            },
            reasons,
        }
    }
}

impl OpportunityMatcher for WeightedExplainableMatcher {
    fn name(&self) -> &'static str {
        "weighted_explainable"
    }

    fn explain(
        &self,
        lead: &Lead,
        profile: &Profile,
        metadata: Option<&OpportunityMetadata>,
        corpus_idf: Option<&HashMap<String, f64>>,
    ) -> MatchExplanation {
        self.explain_inner(lead, profile, metadata, corpus_idf, false)
    }
}

impl OpportunityMatcher for HybridSemanticMatcher {
    fn name(&self) -> &'static str {
        "hybrid_weighted_tfidf"
    }

    fn explain(
        &self,
        lead: &Lead,
        profile: &Profile,
        metadata: Option<&OpportunityMetadata>,
        corpus_idf: Option<&HashMap<String, f64>>,
    ) -> MatchExplanation {
        let mut base = WeightedExplainableMatcher.explain(lead, profile, metadata, corpus_idf);
        let sim = tfidf_cosine_similarity(
            &profile_semantic_text(profile),
            &lead_semantic_text(lead),
            corpus_idf,
        );
        // Semantic similarity contributes up to 15 bonus/blended points while
        // preserving exact 100 ceiling when skills + location + recency align.
        let semantic_pts = (sim * 15.0).round() as i64;
        let blended = ((base.score as f64 * 0.85) + semantic_pts as f64)
            .round()
            .clamp(0.0, 100.0) as i64;
        // Keep exact strong-match scores high when base is already >= 90
        let final_score = if base.score >= 95 && sim >= 0.25 {
            100
        } else {
            blended.max(base.score.min(100))
        };
        base.score = final_score;
        base.algorithm = self.name().into();
        base.semantic_similarity = (sim * 1000.0).round() / 1000.0;
        base.factor_breakdown.semantic = semantic_pts;
        if sim >= 0.15 {
            base.reasons.push(format!(
                "TF-IDF semantic text similarity: {:.0}%",
                sim * 100.0
            ));
        }
        base
    }
}

fn verified_resources_for(canon_skill: &str) -> Vec<LearningResource> {
    let res = |title: &str, provider: &str, url: &str| LearningResource {
        title: title.into(),
        provider: provider.into(),
        url: url.into(),
        source_type: "verified_external_resource".into(),
    };
    match canon_skill {
        "python" => vec![
            res("The Python Tutorial", "Python.org Official Docs", "https://docs.python.org/3/tutorial/"),
            res("Scientific Computing with Python", "freeCodeCamp", "https://www.freecodecamp.org/learn/scientific-computing-with-python/"),
        ],
        "django" => vec![
            res("Django Getting Started Tutorial", "Django Project", "https://docs.djangoproject.com/en/stable/intro/tutorial01/"),
            res("Django REST Framework Guide", "DRF Docs", "https://www.django-rest-framework.org/"),
        ],
        "react" => vec![
            res("Learn React", "React Official Docs", "https://react.dev/learn"),
            res("Front End Development Libraries", "freeCodeCamp", "https://www.freecodecamp.org/learn/front-end-development-libraries/"),
        ],
        "typescript" => vec![
            res("TypeScript for JS Programmers", "TypeScript Handbook", "https://www.typescriptlang.org/docs/handbook/typescript-in-5-minutes.html"),
        ],
        "javascript" => vec![
            res("JavaScript Guide", "MDN Web Docs", "https://developer.mozilla.org/en-US/docs/Web/JavaScript/Guide"),
        ],
        "rust" => vec![
            res("The Rust Programming Language", "Rust Official Book", "https://doc.rust-lang.org/book/"),
        ],
        "sql" | "postgresql" | "mysql" | "sqlite" => vec![
            res("SQL Tutorial", "PostgreSQL Tutorial", "https://www.postgresqltutorial.com/"),
            res("Relational Database Certification", "freeCodeCamp", "https://www.freecodecamp.org/learn/relational-database/"),
        ],
        "docker" => vec![
            res("Docker Get Started Guide", "Docker Docs", "https://docs.docker.com/get-started/"),
        ],
        "kubernetes" => vec![
            res("Kubernetes Basics", "Kubernetes Official Docs", "https://kubernetes.io/docs/tutorials/kubernetes-basics/"),
        ],
        "aws" => vec![
            res("AWS Cloud Practitioner Essentials", "AWS Skill Builder", "https://explore.skillbuilder.aws/"),
        ],
        "rest api" => vec![
            res("HTTP & REST API Overview", "MDN Web Docs", "https://developer.mozilla.org/en-US/docs/Web/HTTP"),
        ],
        "flutter" | "dart" => vec![
            res("Flutter Learn & Codelabs", "Flutter Docs", "https://docs.flutter.dev/get-started/learn-more"),
        ],
        "machine learning" | "data analysis" | "pandas" => vec![
            res("Data Analysis with Python", "freeCodeCamp", "https://www.freecodecamp.org/learn/data-analysis-with-python/"),
            res("Scikit-learn User Guide", "scikit-learn", "https://scikit-learn.org/stable/user_guide.html"),
        ],
        "git" => vec![
            res("Pro Git Book", "Git SCM", "https://git-scm.com/book/en/v2"),
        ],
        _ => vec![res(
            "Developer Roadmaps & Study Guides",
            "roadmap.sh (Open Source)",
            "https://roadmap.sh/",
        )],
    }
}

/// Generate an explainable skill-gap analysis and learning roadmap for either a
/// single opportunity (`leads.len() == 1`) or across multiple opportunities.
pub fn analyze_skill_gap(
    leads: &[Lead],
    profile: &Profile,
    scope: &str,
) -> SkillGapReport {
    let cand_set = candidate_skill_set(profile);
    let mut possessed_set = HashSet::new();
    let mut possessed = Vec::new();
    let mut partial_set = HashSet::new();
    let mut partial = Vec::new();
    let mut missing_counts: HashMap<String, (String, usize, bool)> = HashMap::new();

    for lead in leads {
        let reqs = extract_opportunity_skills(lead);
        for req_display in reqs {
            let canon = canonical_skill(&req_display);
            if cand_set.contains(&canon) {
                if possessed_set.insert(canon) {
                    possessed.push(req_display);
                }
            } else {
                let is_partial = related_prerequisites(&canon)
                    .iter()
                    .any(|p| cand_set.contains(*p));
                if is_partial && partial_set.insert(canon.clone()) {
                    partial.push(req_display.clone());
                }
                let entry = missing_counts
                    .entry(canon)
                    .or_insert((req_display, 0, is_partial));
                entry.1 += 1;
                entry.2 = entry.2 || is_partial;
            }
        }
    }

    let mut sorted_missing: Vec<(String, String, usize, bool)> = missing_counts
        .into_iter()
        .map(|(canon, (disp, count, is_partial))| (canon, disp, count, is_partial))
        .collect();
    sorted_missing.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));

    let missing_skills: Vec<String> = sorted_missing.iter().map(|m| m.1.clone()).collect();
    let total_unique = possessed.len() + missing_skills.len();
    let readiness_percent = if total_unique == 0 {
        100
    } else {
        ((possessed.len() as f64 + (partial.len() as f64 * 0.5)) / total_unique as f64 * 100.0)
            .round()
            .clamp(0.0, 100.0) as i64
    };

    let roadmap = sorted_missing
        .into_iter()
        .take(10)
        .map(|(canon, disp, count, is_partial)| {
            let priority = if count >= 2 || is_partial { "high" } else { "medium" };
            let reason = if is_partial {
                format!(
                    "Requested in {count} opportunity listing(s); you already have prerequisite skills, making {disp} fast to pick up."
                )
            } else {
                format!("Requested in {count} opportunity listing(s) and currently absent from your profile.")
            };
            let generated_plan = format!(
                "1) Study core {disp} concepts and conventions; 2) Build a small portfolio project integrating {disp} with your existing skills; 3) Update your profile and resume once complete."
            );
            RoadmapStep {
                skill: disp,
                priority: priority.into(),
                demand_count: count,
                relation: if is_partial { "partial".into() } else { "missing".into() },
                reason,
                generated_plan,
                plan_source_type: "system_generated".into(),
                verified_resources: verified_resources_for(&canon),
            }
        })
        .collect();

    let (opportunity_id, opportunity_title) = if leads.len() == 1 {
        (Some(leads[0].id), Some(leads[0].title.clone()))
    } else {
        (None, None)
    };

    SkillGapReport {
        scope: scope.into(),
        opportunity_id,
        opportunity_title,
        possessed_skills: possessed,
        partial_skills: partial,
        missing_skills,
        readiness_percent,
        roadmap,
    }
}

#[cfg(test)]
mod fiverr;
#[cfg(test)]
mod freelancer;
pub mod indeed;
pub mod remoteok;
pub mod remotive;
#[cfg(test)]
mod upwork;
pub mod weworkremotely;

use crate::db::Db;
use crate::hunt;
use crate::models::{NewLead, ScrapeResponse};
use futures::future::join_all;
use std::sync::OnceLock;
use tokio::time::{sleep, Duration};

pub const USER_AGENTS: [&str; 4] = [
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Safari/605.1.15",
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/123.0.0.0 Safari/537.36",
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:125.0) Gecko/20100101 Firefox/125.0",
];

const AUTOMATED_SOURCES: [&str; 4] = ["indeed", "remotive", "weworkremotely", "remoteok"];

pub fn is_automated_source_allowed(source: &str) -> bool {
    let source = source.trim().to_ascii_lowercase();
    AUTOMATED_SOURCES.contains(&source.as_str())
        || matches!(
            source.as_str(),
            "indeed.com" | "remotive.com" | "weworkremotely.com" | "remoteok.com"
        )
}

pub fn configured_automated_sources(raw: Option<&str>) -> Vec<String> {
    let configured = raw.unwrap_or("indeed,remotive,weworkremotely,remoteok");
    let mut sources = Vec::new();
    for source in configured
        .split(',')
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .filter(|source| is_automated_source_allowed(source))
    {
        if !sources.contains(&source) {
            sources.push(source);
        }
    }
    sources
}

/// Singleton HTTP client reused across all scrape requests. Connection pooling,
/// TLS session cache, and DNS resolver are created once and shared.
fn http_client() -> Result<reqwest::Client, reqwest::Error> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(c) = CLIENT.get() {
        return Ok(c.clone());
    }
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENTS[0])
        .default_headers({
            let mut h = reqwest::header::HeaderMap::new();
            if let Ok(accept) = reqwest::header::HeaderValue::from_str(
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            ) {
                h.insert(reqwest::header::ACCEPT, accept);
            }
            if let Ok(auth) = reqwest::header::HeaderValue::from_str("no-referrer-when-downgrade") {
                h.insert(reqwest::header::REFERER, auth);
            }
            h
        })
        .timeout(Duration::from_secs(25))
        .build()?;
    let _ = CLIENT.set(client.clone());
    Ok(client)
}

fn dedupe_truncate(list: Vec<String>, max: usize) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    list.into_iter()
        .filter_map(|keyword| {
            let keyword = keyword.trim();
            if keyword.is_empty() || !seen.insert(keyword.to_ascii_lowercase()) {
                None
            } else {
                Some(keyword.to_string())
            }
        })
        .take(max)
        .collect()
}

pub async fn run_scrape(
    db: Db,
    sources: &[String],
    keywords: &[String],
    max_per_run: usize,
) -> ScrapeResponse {
    if max_per_run == 0 {
        return ScrapeResponse {
            inserted: 0,
            total_found: 0,
            errors: vec!["max leads per run must be greater than zero".into()],
        };
    }
    let keywords = dedupe_truncate(keywords.to_vec(), 20);
    let mut seen_sources = std::collections::HashSet::new();
    let sources: Vec<String> = sources
        .iter()
        .map(|source| source.trim().to_ascii_lowercase())
        .filter(|source| !source.is_empty() && seen_sources.insert(source.clone()))
        .collect();
    // Indeed uses a plain `q` keyword query plus an optional `l` location.
    let location = db
        .get_setting("location")
        .filter(|value| !value.trim().is_empty());
    // Profile fit drives the auto-queue: any freshly discovered lead that scores
    // at/above the threshold is marked `queued` for the Discover page.
    let profile = hunt::Profile::from_db(&db);
    let queue_threshold = db.auto_queue_threshold();

    // Fetch each enabled source concurrently (the per-keyword politeness sleep
    // lives inside each source's own loop). DB writes happen only after all
    // fetches complete, so the shared connection is never held across an await.
    let batches = sources.iter().map(|s| {
        let source = s.clone();
        fetch_source(source, keywords.clone(), location.clone(), max_per_run)
    });

    // Bound the whole run so a blocked source can never hang the request.
    let batches = match tokio::time::timeout(Duration::from_secs(150), join_all(batches)).await {
        Ok(batches) => batches,
        Err(_) => {
            return ScrapeResponse {
                inserted: 0,
                total_found: 0,
                errors: vec![
                    "scrape stopped after 150s; reduce the sources in Settings for a faster run"
                        .into(),
                ],
            };
        }
    };

    let mut inserted: i64 = 0;
    let mut total_found: i64 = 0;
    let mut errors: Vec<String> = Vec::new();
    let mut remaining = max_per_run;
    for (found, leads, mut source_errors) in batches {
        total_found += found;
        errors.append(&mut source_errors);
        for mut lead in leads.into_iter().take(remaining) {
            remaining = remaining.saturating_sub(1);
            if let Err(error) = hunt::normalize_new_lead(&mut lead) {
                errors.push(format!(
                    "[{}] skipped invalid listing: {}",
                    lead.source, error
                ));
                continue;
            }
            match db.insert_lead(&lead) {
                Ok(true) => {
                    inserted += 1;
                }
                Ok(false) => {}
                Err(e) => errors.push(format!("db error: {}", e)),
            }
        }
        if remaining == 0 {
            break;
        }
    }

    if let Err(error) = hunt::rescore_leads(&db, &profile, queue_threshold) {
        errors.push(format!(
            "could not refresh recommendation scores: {}",
            error
        ));
    }

    ScrapeResponse {
        inserted,
        total_found,
        errors,
    }
}

/// Crawl one source over every keyword. Returns found leads, a count, and any
/// per-source errors so a single bad source can't abort the whole run.
async fn fetch_source(
    source: String,
    keywords: Vec<String>,
    location: Option<String>,
    max_per_run: usize,
) -> (i64, Vec<NewLead>, Vec<String>) {
    let mut leads: Vec<NewLead> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    if !is_automated_source_allowed(&source) {
        return (
            0,
            leads,
            vec![format!(
                "automatic discovery is disabled for {}; import listing URLs manually",
                source
            )],
        );
    }
    for kw in &keywords {
        // polite rate limiting between requests to the same source
        sleep(Duration::from_millis(rand::random::<u64>() % 1400 + 1000)).await;
        let result: Result<Vec<NewLead>, String> = match source.as_str() {
            "indeed" | "indeed.com" => indeed::fetch(kw, location.as_deref()).await,
            "remotive" | "remotive.com" => remotive::fetch(kw).await,
            "weworkremotely" | "weworkremotely.com" => weworkremotely::fetch(kw).await,
            "remoteok" | "remoteok.com" => remoteok::fetch(kw).await,
            other => Err(format!("unknown source: {}", other)),
        };
        match result {
            Ok(found) => {
                let remaining = max_per_run.saturating_sub(leads.len());
                leads.extend(found.into_iter().take(remaining));
            }
            Err(e) => errors.push(format!("[{} / {}] {}", source, kw, e)),
        }
        if leads.len() >= max_per_run {
            break;
        }
    }
    let found = leads.len() as i64;
    (found, leads, errors)
}

/// Remove HTML tags and decode common entities so scraped descriptions are
/// readable. Shared by the HTML/JSON sources.
pub(crate) fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();
    for ch in input.chars() {
        if ch == '<' {
            in_tag = true;
            tag_buf.clear();
        } else if ch == '>' {
            in_tag = false;
            out.push(' ');
        } else if in_tag {
            tag_buf.push(ch);
        } else {
            out.push(ch);
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Case-insensitive keyword relevance check used to filter full feeds (WWR,
/// RemoteOK) down to items matching the user's keyword. Checks title +
/// description + tags, allowing plural/partial matches.
pub(crate) fn matches_keyword(lead: &NewLead, keyword: &str) -> bool {
    let kw = keyword.trim().to_lowercase();
    if kw.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {}",
        lead.title,
        lead.description,
        lead.technologies.as_deref().unwrap_or("")
    )
    .to_lowercase();
    kw.split_whitespace().all(|tok| {
        let tok = tok.trim_matches(|c: char| !c.is_alphanumeric());
        tok.is_empty() || haystack.contains(tok)
    })
}

#[cfg(test)]
mod tests {
    use super::{configured_automated_sources, is_automated_source_allowed};

    #[test]
    fn only_public_feed_and_api_sources_are_enabled_for_automatic_discovery() {
        for source in ["indeed", "remotive", "weworkremotely", "remoteok"] {
            assert!(is_automated_source_allowed(source));
        }
        for source in ["upwork", "fiverr", "freelancer", "linkedin", "facebook"] {
            assert!(!is_automated_source_allowed(source));
        }
    }

    #[test]
    fn configured_automatic_sources_respect_user_selection_and_allowlist() {
        assert_eq!(
            configured_automated_sources(Some("remotive,unknown,remoteok,remotive")),
            vec!["remotive", "remoteok"]
        );
        assert!(configured_automated_sources(Some("")).is_empty());
        assert_eq!(
            configured_automated_sources(None),
            vec!["indeed", "remotive", "weworkremotely", "remoteok"]
        );
    }
}

use crate::models::*;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone)]
pub struct Db {
    pub conn: Arc<Mutex<Connection>>,
}

/// Directory that holds each user's isolated data database files. Set once at
/// startup via `set_user_data_dir` (derived from the main DATABASE_PATH).
static USER_DATA_DIR: OnceLock<PathBuf> = OnceLock::new();
/// Cache of open per-user connections, keyed by resolved file path, so a
/// user's data Db (and any in-flight transaction lock) is reused across
/// requests and shared with the auto-discovery worker.
static USER_DBS: OnceLock<Mutex<HashMap<String, Db>>> = OnceLock::new();

fn user_dbs() -> &'static Mutex<HashMap<String, Db>> {
    USER_DBS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Configure the directory where per-user data files are stored.
pub fn set_user_data_dir(dir: &str) {
    let _ = USER_DATA_DIR.set(PathBuf::from(dir));
}

fn sanitize_username_for_file(username: &str) -> String {
    username
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

/// Absolute path of a user's isolated data database file.
pub fn user_db_path(username: &str) -> PathBuf {
    let dir = USER_DATA_DIR.get().cloned().unwrap_or_else(|| PathBuf::from("."));
    dir.join(format!("user_{}.db", sanitize_username_for_file(username)))
}

/// Open (creating if needed) a user's isolated data database. Cached by path so
/// the same underlying connection is reused across requests and by the
/// auto-discovery worker. The full LeadGen schema is created on first use.
pub fn user_db_for(username: &str) -> Db {
    let path = user_db_path(username);
    let key = path.to_string_lossy().to_string();
    if let Some(db) = user_dbs().lock().unwrap_or_else(|p| p.into_inner()).get(&key) {
        return db.clone();
    }
    let db = Db::new(&path.to_string_lossy()).unwrap_or_else(|e| panic!("failed to open user db for {username}: {e}"));
    user_dbs()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .entry(key)
        .or_insert_with(|| db.clone());
    db
}

impl Db {
    /// Create the user's isolated data database (full schema + default
    /// settings). Called at registration; the file is created lazily by
    /// `user_db_for` on first authenticated use otherwise.
    pub fn create_user_data(&self, username: &str) -> Result<(), Box<dyn std::error::Error>> {
        let path = user_db_path(username);
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
        Db::new(path.to_str().ok_or("bad user path")?)?;
        Ok(())
    }
}


impl Db {
    pub fn new(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;

            CREATE TABLE IF NOT EXISTS leads (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source TEXT NOT NULL,
                title TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                url TEXT UNIQUE,
                budget TEXT,
                budget_min REAL,
                budget_max REAL,
                currency TEXT,
                location TEXT,
                technologies TEXT,
                client_name TEXT,
                posted_date TEXT,
                status TEXT NOT NULL DEFAULT 'new',
                score INTEGER NOT NULL DEFAULT 0,
                notes TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_leads_status ON leads(status);
            CREATE INDEX IF NOT EXISTS idx_leads_source ON leads(source);
            CREATE INDEX IF NOT EXISTS idx_leads_score ON leads(score);

            CREATE TABLE IF NOT EXISTS clients (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                lead_id INTEGER REFERENCES leads(id),
                name TEXT NOT NULL,
                email TEXT,
                company TEXT,
                country TEXT,
                website TEXT,
                whatsapp TEXT,
                source TEXT,
                linkedin TEXT,
                past_work TEXT,
                preferences TEXT,
                status TEXT NOT NULL DEFAULT 'active',
                notes TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS contracts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                client_id INTEGER NOT NULL REFERENCES clients(id),
                client_address TEXT,
                freelancer_address TEXT,
                contract_address TEXT,
                title TEXT NOT NULL,
                amount_wei TEXT,
                currency TEXT NOT NULL DEFAULT 'ETH',
                status TEXT NOT NULL DEFAULT 'draft',
                tx_hash TEXT,
                deployed_at TEXT,
                notes TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS applications (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                lead_id INTEGER NOT NULL REFERENCES leads(id),
                client_id INTEGER REFERENCES clients(id),
                status TEXT NOT NULL DEFAULT 'saved',
                applied_at TEXT,
                replied_at TEXT,
                interviewed_at TEXT,
                offered_at TEXT,
                hired_at TEXT,
                company TEXT,
                contact TEXT,
                next_scheduled TEXT,
                follow_up_count INTEGER NOT NULL DEFAULT 0,
                last_follow_up TEXT,
                notes TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS resumes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                filename TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                size INTEGER NOT NULL,
                content BLOB NOT NULL,
                status TEXT NOT NULL DEFAULT 'processing',
                extracted_text TEXT,
                extracted_json TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS opportunity_metadata (
                lead_id INTEGER PRIMARY KEY REFERENCES leads(id) ON DELETE CASCADE,
                employment_type TEXT,
                location_scope TEXT,
                expiry_date TEXT,
                last_checked_at TEXT,
                verification_status TEXT NOT NULL DEFAULT 'unverified',
                original_source_url TEXT,
                duplicate_of INTEGER REFERENCES leads(id) ON DELETE SET NULL,
                review_status TEXT NOT NULL DEFAULT 'active'
            );

            CREATE TABLE IF NOT EXISTS opportunity_duplicates (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                lead_id INTEGER NOT NULL REFERENCES leads(id) ON DELETE CASCADE,
                duplicate_lead_id INTEGER NOT NULL REFERENCES leads(id) ON DELETE CASCADE,
                similarity REAL NOT NULL,
                review_status TEXT NOT NULL DEFAULT 'needs_review',
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(lead_id, duplicate_lead_id)
            );

            CREATE INDEX IF NOT EXISTS idx_app_lead ON applications(lead_id);

            -- Multi-user account registry. Each registered user gets their own
            -- isolated data database file (see user_db_for), so account data is
            -- never shared between users.
            CREATE TABLE IF NOT EXISTS users (
                username TEXT PRIMARY KEY,
                password_hash TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS sessions (
                token TEXT PRIMARY KEY,
                username TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                FOREIGN KEY(username) REFERENCES users(username) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_sessions_username ON sessions(username);

            INSERT OR IGNORE INTO settings (key, value)
            VALUES ('keywords', 'web development, react, rust, python, blockchain, solidity'),
                   ('sources', 'upwork,freelancer,fiverr,indeed,remotive,weworkremotely,remoteok'),
                   ('max_leads_per_run', '100');
            "#,
        )?;
        Self::migrate(&conn)?;
        Ok(Db {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn migrate(conn: &Connection) -> rusqlite::Result<()> {
        let user_cols: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info('users')")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if !user_cols.iter().any(|c| c == "role") {
            conn.execute(
                "ALTER TABLE users ADD COLUMN role TEXT NOT NULL DEFAULT 'user'",
                [],
            )?;
        }
        let cols: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info('contracts')")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if !cols.iter().any(|c| c == "contract_address") {
            conn.execute("ALTER TABLE contracts ADD COLUMN contract_address TEXT", [])?;
        }
        let lead_cols: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info('leads')")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if !lead_cols.iter().any(|c| c == "queued") {
            conn.execute("ALTER TABLE leads ADD COLUMN queued INTEGER NOT NULL DEFAULT 0", [])?;
        }
        Ok(())
    }

    fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap()
    }

    // ---------- Users (account registry) ----------

    /// Register a new account. The user's data lives in its own isolated
    /// database file (see `user_db_for`), so accounts never share data.
    pub fn register_user(&self, username: &str, password_hash: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO users (username, password_hash, role) VALUES (?1, ?2, 'user')",
            params![username, password_hash],
        )?;
        Ok(())
    }

    pub fn user_role(&self, username: &str) -> Option<String> {
        self.conn()
            .query_row(
                "SELECT role FROM users WHERE username = ?1",
                params![username],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn list_users_with_roles(&self) -> Result<Vec<serde_json::Value>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT username, role, created_at FROM users ORDER BY username ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(serde_json::json!({
                "username": r.get::<_, String>(0)?,
                "role": r.get::<_, String>(1)?,
                "created_at": r.get::<_, String>(2)?,
            }))
        })?;
        rows.collect()
    }

    pub fn set_user_role(
        &self,
        username: &str,
        role: &str,
    ) -> Result<bool, rusqlite::Error> {
        let changed = self.conn().execute(
            "UPDATE users SET role = ?1 WHERE username = ?2",
            params![role, username],
        )?;
        Ok(changed > 0)
    }

    pub fn delete_user_account(&self, username: &str) -> Result<bool, rusqlite::Error> {
        let changed = self.conn().execute(
            "DELETE FROM users WHERE username = ?1",
            params![username],
        )?;
        if changed > 0 {
            let path = user_db_path(username);
            let _ = std::fs::remove_file(path);
        }
        Ok(changed > 0)
    }

    pub fn create_session_record(
        &self,
        token: &str,
        username: &str,
        created_at: i64,
    ) -> Result<(), rusqlite::Error> {
        self.conn().execute(
            "INSERT INTO sessions (token, username, created_at) VALUES (?1, ?2, ?3)",
            params![token, username, created_at],
        )?;
        Ok(())
    }

    pub fn session_username(&self, token: &str) -> Option<(String, i64)> {
        self.conn()
            .query_row(
                "SELECT username, created_at FROM sessions WHERE token = ?1",
                params![token],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn revoke_session_record(&self, token: &str) -> Result<(), rusqlite::Error> {
        self.conn()
            .execute("DELETE FROM sessions WHERE token = ?1", params![token])?;
        Ok(())
    }

    pub fn purge_expired_sessions(&self, cutoff: i64) -> Result<(), rusqlite::Error> {
        self.conn()
            .execute("DELETE FROM sessions WHERE created_at < ?1", params![cutoff])?;
        Ok(())
    }

    pub fn user_exists(&self, username: &str) -> bool {
        self.conn()
            .query_row("SELECT 1 FROM users WHERE username = ?1", params![username], |_| Ok(()))
            .optional()
            .map(|o| o.is_some())
            .unwrap_or(false)
    }

    /// Stored password hash for a username (None if the user does not exist).
    pub fn user_password_hash(&self, username: &str) -> Option<String> {
        self.conn()
            .query_row(
                "SELECT password_hash FROM users WHERE username = ?1",
                params![username],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    /// All registered usernames (used by the per-user auto-discovery worker).
    pub fn list_users(&self) -> Result<Vec<String>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT username FROM users ORDER BY username")?;
        let users = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(users)
    }

    // ---------- Leads ----------

    pub fn insert_lead(&self, l: &NewLead) -> Result<bool, rusqlite::Error> {
        let conn = self.conn();
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM leads WHERE url = ?1)",
                params![l.url],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if exists {
            return Ok(false);
        }
        conn.execute(
            "INSERT INTO leads (source, title, description, url, budget, budget_min, budget_max, currency, location, technologies, client_name, posted_date, score)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![
                l.source,
                l.title,
                l.description,
                l.url,
                l.budget,
                l.budget_min,
                l.budget_max,
                l.currency,
                l.location,
                l.technologies,
                l.client_name,
                l.posted_date,
                score_lead(l),
            ],
        )?;
        Ok(true)
    }

    pub fn list_leads(
        &self,
        source: Option<&str>,
        status: Option<&str>,
        query: Option<&str>,
        limit: i64,
    ) -> Result<Vec<Lead>, rusqlite::Error> {
        let conn = self.conn();
        let mut sql = String::from(
            "SELECT id, source, title, description, url, budget, budget_min, budget_max, currency, location, technologies, client_name, posted_date, status, score, notes, created_at
             FROM leads WHERE 1=1",
        );
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if let Some(s) = source {
            sql.push_str(" AND source = ?");
            args.push(Box::new(s.to_string()));
        }
        if let Some(st) = status {
            sql.push_str(" AND status = ?");
            args.push(Box::new(st.to_string()));
        }
        if let Some(q) = query {
            sql.push_str(" AND (title LIKE ? OR description LIKE ? OR technologies LIKE ? OR client_name LIKE ?)");
            let pat = format!("%{}%", q);
            args.push(Box::new(pat.clone()));
            args.push(Box::new(pat.clone()));
            args.push(Box::new(pat.clone()));
            args.push(Box::new(pat));
        }
        sql.push_str(" ORDER BY score DESC, created_at DESC LIMIT ?");
        args.push(Box::new(limit));

        let mut stmt = conn.prepare(&sql)?;
        let iter = {
            let params = rusqlite::params_from_iter(args.iter().map(|a| a.as_ref()));
            stmt.query_map(params, lead_from_row)?
        };
        let mut out = Vec::new();
        for row in iter {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_lead(&self, id: i64) -> Result<Option<Lead>, rusqlite::Error> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id, source, title, description, url, budget, budget_min, budget_max, currency, location, technologies, client_name, posted_date, status, score, notes, created_at FROM leads WHERE id = ?1",
            params![id],
            lead_from_row,
        )
        .optional()
    }

    pub fn update_lead_status(&self, id: i64, status: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "UPDATE leads SET status = ?1 WHERE id = ?2",
            params![status, id],
        )?;
        Ok(())
    }

    pub fn update_lead_notes(&self, id: i64, notes: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "UPDATE leads SET notes = ?1 WHERE id = ?2",
            params![notes, id],
        )?;
        Ok(())
    }

    pub fn update_lead_score(&self, id: i64, score: i64) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "UPDATE leads SET score = ?1 WHERE id = ?2",
            params![score, id],
        )?;
        Ok(())
    }

    pub fn delete_lead(&self, id: i64) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute("DELETE FROM leads WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Look up a lead id by its unique source URL (used after an insert to
    /// score + queue the fresh lead without changing `insert_lead`'s contract).
    pub fn lead_id_by_url(&self, url: &str) -> Result<Option<i64>, rusqlite::Error> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id FROM leads WHERE url = ?1",
            params![url],
            |r| r.get(0),
        )
        .optional()
    }

    /// Mark a lead as part of the high-fit auto-queue (0 = off, 1 = queued).
    pub fn set_lead_queued(&self, id: i64, queued: bool) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "UPDATE leads SET queued = ?1 WHERE id = ?2",
            params![queued as i64, id],
        )?;
        Ok(())
    }

    /// High-fit auto-queue (leads auto-added from discovery with a strong
    /// profile fit), newest first.
    pub fn list_queued_leads(&self) -> Result<Vec<Lead>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, source, title, description, url, budget, budget_min, budget_max, currency, location, technologies, client_name, posted_date, status, score, notes, created_at
             FROM leads WHERE queued = 1 ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], lead_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Re-score every lead against the current profile + queue threshold and
    /// sync the `queued` flag. Called after each scrape so the Discover queue
    /// always reflects the latest profile/threshold, even for leads that were
    /// inserted earlier (e.g. when the user lowers the threshold).
    pub fn recompute_queued(&self, profile: &crate::hunt::Profile, threshold: i64) {
        let leads: Vec<Lead> = {
            let conn = self.conn();
            let mut stmt = match conn.prepare(
                "SELECT id, source, title, description, url, budget, budget_min, budget_max, currency, location, technologies, client_name, posted_date, status, score, notes, created_at
                 FROM leads",
            ) {
                Ok(s) => s,
                Err(_) => return,
            };
            let rows = stmt.query_map([], lead_from_row);
            rows.map(|r| r.flatten().collect()).unwrap_or_default()
        };
        // Batch updates in a single transaction to avoid N separate lock+write cycles.
        let conn = self.conn();
        let tx = match conn.unchecked_transaction() {
            Ok(tx) => tx,
            Err(_) => return,
        };
        {
            let mut score_stmt = match tx.prepare("UPDATE leads SET score = ?1 WHERE id = ?2") {
                Ok(s) => s,
                Err(_) => return,
            };
            let mut queue_stmt = match tx.prepare("UPDATE leads SET queued = ?1 WHERE id = ?2") {
                Ok(s) => s,
                Err(_) => return,
            };
            for row in &leads {
                let score = crate::hunt::score_lead_against_profile(0, row, profile);
                let _ = score_stmt.execute(params![score, row.id]);
                let _ = queue_stmt.execute(params![score >= threshold, row.id]);
            }
        }
        let _ = tx.commit();
    }

    // ---------- Auto-discovery settings ----------

    pub fn auto_pull_enabled(&self) -> bool {
        self.get_setting("auto_pull_enabled")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false)
    }

    pub fn auto_pull_interval_mins(&self) -> u64 {
        self.get_setting("auto_pull_interval_mins")
            .and_then(|v| v.parse().ok())
            .unwrap_or(30)
    }

    pub fn auto_queue_threshold(&self) -> i64 {
        self.get_setting("auto_queue_threshold")
            .and_then(|v| v.parse().ok())
            .unwrap_or(75)
    }

    pub fn get_last_auto_pull(&self) -> Option<String> {
        self.get_setting("last_auto_pull")
    }

    pub fn set_last_auto_pull(&self, now_iso: &str) {
        let _ = self.set_setting("last_auto_pull", now_iso);
    }

    // ---------- Clients ----------

    pub fn insert_client(&self, c: &NewClient) -> Result<i64, rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO clients (lead_id, name, email, company, country, website, whatsapp, source, linkedin, past_work, preferences)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![
                c.lead_id,
                c.name,
                c.email,
                c.company,
                c.country,
                c.website,
                c.whatsapp,
                c.source,
                c.linkedin,
                c.past_work,
                c.preferences
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn client_from_lead(&self, lead_id: i64) -> Result<i64, rusqlite::Error> {
        let conn = self.conn();
        let existing: Option<i64> = conn
            .query_row(
                "SELECT id FROM clients WHERE lead_id = ?1",
                params![lead_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            return Ok(id);
        }
        let lead = self.get_lead(lead_id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let name = lead
            .client_name
            .clone()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "Client from lead".to_string());
        conn.execute(
            "INSERT INTO clients (lead_id, name, company, source, notes, preferences)
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                lead_id,
                name,
                lead.client_name,
                lead.source,
                lead.notes,
                lead.technologies
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_clients(&self, status: Option<&str>) -> Result<Vec<Client>, rusqlite::Error> {
        let conn = self.conn();
        let mut sql = String::from("SELECT id, lead_id, name, email, company, country, website, whatsapp, source, linkedin, past_work, preferences, status, notes, created_at, updated_at FROM clients WHERE 1=1");
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if let Some(s) = status {
            sql.push_str(" AND status = ?");
            args.push(Box::new(s.to_string()));
        }
        sql.push_str(" ORDER BY updated_at DESC");
        let mut stmt = conn.prepare(&sql)?;
        let iter = {
            let params = rusqlite::params_from_iter(args.iter().map(|a| a.as_ref()));
            stmt.query_map(params, client_from_row)?
        };
        let mut out = Vec::new();
        for row in iter {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_client(&self, id: i64) -> Result<Option<Client>, rusqlite::Error> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id, lead_id, name, email, company, country, website, whatsapp, source, linkedin, past_work, preferences, status, notes, created_at, updated_at FROM clients WHERE id = ?1",
            params![id],
            client_from_row,
        )
        .optional()
    }

    pub fn update_client(&self, c: &Client) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "UPDATE clients SET name=?1, email=?2, company=?3, country=?4, website=?5, whatsapp=?6, source=?7, linkedin=?8, past_work=?9, preferences=?10, status=?11, notes=?12, updated_at=datetime('now') WHERE id=?13",
            params![
                c.name,
                c.email,
                c.company,
                c.country,
                c.website,
                c.whatsapp,
                c.source,
                c.linkedin,
                c.past_work,
                c.preferences,
                c.status,
                c.notes,
                c.id
            ],
        )?;
        Ok(())
    }

    pub fn delete_client(&self, id: i64) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute("DELETE FROM clients WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ---------- Contracts ----------

    pub fn insert_contract(&self, c: &NewContract) -> Result<i64, rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO contracts (client_id, client_address, freelancer_address, contract_address, title, amount_wei, currency, notes)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                c.client_id,
                c.client_address,
                c.freelancer_address,
                c.contract_address,
                c.title,
                c.amount_wei,
                c.currency,
                c.notes
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_contracts(&self) -> Result<Vec<Contract>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, client_id, client_address, freelancer_address, contract_address, title, amount_wei, currency, status, tx_hash, deployed_at, notes, created_at FROM contracts ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], contract_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_contract(&self, id: i64) -> Result<Option<Contract>, rusqlite::Error> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id, client_id, client_address, freelancer_address, contract_address, title, amount_wei, currency, status, tx_hash, deployed_at, notes, created_at FROM contracts WHERE id = ?1",
            params![id],
            contract_from_row,
        )
        .optional()
    }

    pub fn update_contract_deployment(
        &self,
        id: i64,
        status: &str,
        tx_hash: &str,
        contract_address: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "UPDATE contracts SET status=?1, tx_hash=?2, contract_address=?3, deployed_at=datetime('now') WHERE id=?4",
            params![status, tx_hash, contract_address, id],
        )?;
        Ok(())
    }

    pub fn update_contract_status(&self, id: i64, status: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "UPDATE contracts SET status=?1 WHERE id=?2",
            params![status, id],
        )?;
        Ok(())
    }

    // ---------- Applications ----------

    pub fn add_application(&self, a: &NewApplication) -> Result<i64, rusqlite::Error> {
        let conn = self.conn();
        let existing: Option<i64> = conn
            .query_row(
                "SELECT id FROM applications WHERE lead_id = ?1",
                params![a.lead_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            return Ok(id);
        }
        conn.execute(
            "INSERT INTO applications (lead_id, client_id, company, contact, notes)
             VALUES (?1,?2,?3,?4,?5)",
            params![a.lead_id, a.client_id, a.company, a.contact, a.notes],
        )?;
        // Mark the underlying lead as "applied" so dashboard stats stay in sync.
        conn.execute(
            "UPDATE leads SET status = 'applied' WHERE id = ?1",
            params![a.lead_id],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_applications(&self) -> Result<Vec<Application>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT a.id, a.lead_id, a.client_id, a.status, a.applied_at, a.replied_at,
                    a.interviewed_at, a.offered_at, a.hired_at, a.company, a.contact,
                    a.next_scheduled, a.follow_up_count, a.last_follow_up, a.notes, a.created_at,
                    l.title, l.url, l.source
             FROM applications a LEFT JOIN leads l ON l.id = a.lead_id
             ORDER BY COALESCE(a.applied_at, a.created_at) DESC",
        )?;
        let rows = stmt.query_map([], app_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_application(&self, id: i64) -> Result<Option<Application>, rusqlite::Error> {
        let conn = self.conn();
        conn.query_row(
            "SELECT a.id, a.lead_id, a.client_id, a.status, a.applied_at, a.replied_at,
                    a.interviewed_at, a.offered_at, a.hired_at, a.company, a.contact,
                    a.next_scheduled, a.follow_up_count, a.last_follow_up, a.notes, a.created_at,
                    l.title, l.url, l.source
             FROM applications a LEFT JOIN leads l ON l.id = a.lead_id WHERE a.id = ?1",
            params![id],
            app_from_row,
        )
        .optional()
    }

    /// Applications in the live pipeline that are due for a follow-up, i.e. in
    /// an active status and scheduled (or idle) past a fresh window. Won/lost/
    /// hired are excluded. Ordered by most-overdue first.
    pub fn list_applications_due(&self) -> Result<Vec<Application>, rusqlite::Error> {
        // Fresh window: an application needs a follow-up if there is no recorded
        // follow-up and it's been applied/active, or it hasn't been touched in a
        // while, or its explicit next_scheduled date has passed.
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT a.id, a.lead_id, a.client_id, a.status, a.applied_at, a.replied_at,
                    a.interviewed_at, a.offered_at, a.hired_at, a.company, a.contact,
                    a.next_scheduled, a.follow_up_count, a.last_follow_up, a.notes, a.created_at,
                    l.title, l.url, l.source
             FROM applications a LEFT JOIN leads l ON l.id = a.lead_id
             WHERE a.status IN ('applied','replied','interviewed','offered')
               AND a.hired_at IS NULL
               AND (
                    (a.next_scheduled IS NOT NULL AND a.next_scheduled <= datetime('now'))
                 OR (COALESCE(a.last_follow_up, a.applied_at, a.created_at) <= datetime('now','-4 days'))
               )
             ORDER BY COALESCE(a.next_scheduled, a.applied_at, a.created_at) ASC",
        )?;
        let rows = stmt.query_map([], app_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // ---------- Resume files ----------

    pub fn insert_resume(
        &self,
        filename: &str,
        mime_type: &str,
        content: &[u8],
        extracted_text: &str,
        extracted_json: &serde_json::Value,
    ) -> Result<i64, rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO resumes
                (filename, mime_type, size, content, status, extracted_text, extracted_json)
             VALUES (?1, ?2, ?3, ?4, 'extracted', ?5, ?6)",
            params![
                filename,
                mime_type,
                content.len() as i64,
                content,
                extracted_text,
                extracted_json.to_string(),
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_resumes(&self) -> Result<Vec<Resume>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, filename, mime_type, size, status, extracted_text, extracted_json, created_at
             FROM resumes ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], resume_from_row)?;
        rows.collect()
    }

    pub fn get_resume(&self, id: i64) -> Result<Option<Resume>, rusqlite::Error> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id, filename, mime_type, size, status, extracted_text, extracted_json, created_at
             FROM resumes WHERE id = ?1",
            params![id],
            resume_from_row,
        )
        .optional()
    }

    pub fn delete_resume(&self, id: i64) -> Result<bool, rusqlite::Error> {
        let conn = self.conn();
        let changed = conn.execute("DELETE FROM resumes WHERE id = ?1", params![id])?;
        Ok(changed > 0)
    }

    pub fn get_opportunity_metadata(
        &self,
        lead_id: i64,
    ) -> Result<serde_json::Value, rusqlite::Error> {
        let conn = self.conn();
        let row = conn
            .query_row(
                "SELECT lead_id, employment_type, location_scope, expiry_date, last_checked_at,
                        verification_status, original_source_url, duplicate_of, review_status
                 FROM opportunity_metadata WHERE lead_id = ?1",
                params![lead_id],
                |r| {
                    Ok(serde_json::json!({
                        "lead_id": r.get::<_, i64>(0)?,
                        "employment_type": r.get::<_, Option<String>>(1)?,
                        "location_scope": r.get::<_, Option<String>>(2)?,
                        "expiry_date": r.get::<_, Option<String>>(3)?,
                        "last_checked_at": r.get::<_, Option<String>>(4)?,
                        "verification_status": r.get::<_, String>(5)?,
                        "original_source_url": r.get::<_, Option<String>>(6)?,
                        "duplicate_of": r.get::<_, Option<i64>>(7)?,
                        "review_status": r.get::<_, String>(8)?
                    }))
                },
            )
            .optional()?;
        Ok(row.unwrap_or_else(|| serde_json::json!({
            "lead_id": lead_id,
            "employment_type": null,
            "location_scope": null,
            "expiry_date": null,
            "last_checked_at": null,
            "verification_status": "unverified",
            "original_source_url": null,
            "duplicate_of": null,
            "review_status": "active"
        })))
    }

    pub fn set_opportunity_metadata(
        &self,
        lead_id: i64,
        employment_type: Option<&str>,
        location_scope: Option<&str>,
        expiry_date: Option<&str>,
        verification_status: &str,
        original_source_url: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        let now = chrono::Utc::now().naive_utc().to_string();
        self.conn().execute(
            "INSERT INTO opportunity_metadata
                (lead_id, employment_type, location_scope, expiry_date, last_checked_at,
                 verification_status, original_source_url)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(lead_id) DO UPDATE SET
                employment_type=excluded.employment_type,
                location_scope=excluded.location_scope,
                expiry_date=excluded.expiry_date,
                last_checked_at=excluded.last_checked_at,
                verification_status=excluded.verification_status,
                original_source_url=excluded.original_source_url",
            params![
                lead_id,
                employment_type,
                location_scope,
                expiry_date,
                now,
                verification_status,
                original_source_url,
            ],
        )?;
        Ok(())
    }

    pub fn detect_duplicates(&self) -> Result<usize, rusqlite::Error> {
        let leads = self.list_leads(None, None, None, 1000)?;
        let mut stored = 0usize;
        let conn = self.conn();
        for (index, lead) in leads.iter().enumerate() {
            for other in leads.iter().skip(index + 1) {
                let score = crate::hunt::opportunity_duplicate_score(lead, other);
                if score >= 0.70 {
                    let (low, high) = if lead.id < other.id {
                        (lead.id, other.id)
                    } else {
                        (other.id, lead.id)
                    };
                    let changed = conn.execute(
                        "INSERT INTO opportunity_duplicates
                            (lead_id, duplicate_lead_id, similarity)
                         VALUES (?1, ?2, ?3)
                         ON CONFLICT(lead_id, duplicate_lead_id) DO UPDATE SET
                            similarity=excluded.similarity",
                        params![low, high, score],
                    )?;
                    stored += changed as usize;
                }
            }
        }
        Ok(stored)
    }

    pub fn list_duplicates(&self) -> Result<Vec<serde_json::Value>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT d.id, d.lead_id, d.duplicate_lead_id, d.similarity, d.review_status,
                    d.created_at, a.title, b.title
             FROM opportunity_duplicates d
             JOIN leads a ON a.id = d.lead_id
             JOIN leads b ON b.id = d.duplicate_lead_id
             ORDER BY d.similarity DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, i64>(0)?,
                "lead_id": r.get::<_, i64>(1)?,
                "duplicate_lead_id": r.get::<_, i64>(2)?,
                "similarity": r.get::<_, f64>(3)?,
                "review_status": r.get::<_, String>(4)?,
                "created_at": r.get::<_, String>(5)?,
                "lead_title": r.get::<_, String>(6)?,
                "duplicate_title": r.get::<_, String>(7)?,
            }))
        })?;
        rows.collect()
    }

    pub fn update_application(
        &self,
        id: i64,
        u: &ApplicationUpdate,
    ) -> Result<(), rusqlite::Error> {
        let cur = self.get_application(id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let status = u.status.clone().unwrap_or_else(|| cur.status.clone());

        let field = |v: &Option<String>| v.clone();
        let applied_at = field(&u.applied_at).or(cur.applied_at.clone());
        let replied_at = field(&u.replied_at).or(cur.replied_at.clone());
        let interviewed_at = field(&u.interviewed_at).or(cur.interviewed_at.clone());
        let offered_at = field(&u.offered_at).or(cur.offered_at.clone());
        let hired_at = field(&u.hired_at).or(cur.hired_at.clone());
        let company = field(&u.company).or(cur.company.clone());
        let contact = field(&u.contact).or(cur.contact.clone());
        let next_scheduled = field(&u.next_scheduled).or(cur.next_scheduled.clone());
        let notes = field(&u.notes).or(cur.notes.clone());

        // When moving to a pipeline stage, stamp the timestamp automatically.
        let now = chrono::Utc::now().naive_utc().to_string();
        let applied_at = if status == "applied" && applied_at.is_none() {
            Some(now.clone())
        } else {
            applied_at
        };
        let replied_at = if status == "replied" && replied_at.is_none() {
            Some(now.clone())
        } else {
            replied_at
        };
        let interviewed_at = if status == "interviewed" && interviewed_at.is_none() {
            Some(now.clone())
        } else {
            interviewed_at
        };
        let offered_at = if status == "offered" && offered_at.is_none() {
            Some(now.clone())
        } else {
            offered_at
        };
        let hired_at = if status == "hired" && hired_at.is_none() {
            Some(now.clone())
        } else {
            hired_at
        };

        let follow_up_count = if u.follow_up {
            cur.follow_up_count + 1
        } else {
            cur.follow_up_count
        };
        let last_follow_up = if u.follow_up {
            Some(now.clone())
        } else {
            cur.last_follow_up.clone()
        };

        let conn = self.conn();
        conn.execute(
            "UPDATE applications SET status=?1, applied_at=?2, replied_at=?3, interviewed_at=?4,
                    offered_at=?5, hired_at=?6, company=?7, contact=?8, next_scheduled=?9,
                    notes=?10, follow_up_count=?11, last_follow_up=?12 WHERE id=?13",
            params![
                status,
                applied_at,
                replied_at,
                interviewed_at,
                offered_at,
                hired_at,
                company,
                contact,
                next_scheduled,
                notes,
                follow_up_count,
                last_follow_up,
                id
            ],
        )?;
        // Sync the lead status with the application stage.
        conn.execute(
            "UPDATE leads SET status = ?1 WHERE id = ?2",
            params![status, cur.lead_id],
        )?;
        Ok(())
    }

    pub fn delete_application(&self, id: i64) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute("DELETE FROM applications WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ---------- Settings ----------

    pub fn get_setting(&self, key: &str) -> Option<String> {
        let conn = self.conn();
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .ok()
    }

    pub fn get_keywords(&self) -> Vec<String> {
        self.get_setting("keywords")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Fetch multiple settings keys in a single query. Returns a map of
    /// key → value for every key that exists.
    pub fn get_settings_batch(&self, keys: &[&str]) -> HashMap<String, Option<String>> {
        let conn = self.conn();
        let mut map = HashMap::new();
        for key in keys {
            map.insert(
                key.to_string(),
                conn.query_row(
                    "SELECT value FROM settings WHERE key = ?1",
                    params![key],
                    |r| r.get(0),
                )
                .ok(),
            );
        }
        map
    }

    /// Write multiple settings in a single transaction.
    pub fn set_settings_batch(&self, entries: &[(&str, &str)]) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        let tx = conn.unchecked_transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )?;
            for (key, value) in entries {
                stmt.execute(params![key, value])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    // ---------- Stats ----------

    pub fn stats(&self) -> Result<Stats, rusqlite::Error> {
        let conn = self.conn();
        let counts = conn.query_row(
            "SELECT
                (SELECT COUNT(*) FROM leads),
                (SELECT COUNT(*) FROM leads WHERE status = 'new'),
                (SELECT COUNT(*) FROM leads WHERE status IN ('applied','shortlisted','responded')),
                (SELECT COUNT(*) FROM leads WHERE status = 'won'),
                (SELECT COUNT(*) FROM clients),
                (SELECT COUNT(*) FROM clients WHERE status != 'archived'),
                (SELECT COUNT(*) FROM contracts),
                (SELECT COUNT(*) FROM applications),
                (SELECT COUNT(*) FROM applications WHERE status IN ('interviewed','offered','hired')),
                (SELECT COUNT(*) FROM applications WHERE status = 'hired')",
            [],
            |r| Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, i64>(8)?,
                r.get::<_, i64>(9)?,
            )),
        ).unwrap_or((0,0,0,0,0,0,0,0,0,0));
        let by_source: Vec<SourceCount> = {
            let mut stmt = conn.prepare(
                "SELECT source, COUNT(*) as c FROM leads GROUP BY source ORDER BY c DESC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(SourceCount {
                    source: r.get(0)?,
                    count: r.get(1)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let top_technologies: Vec<TechCount> = {
            // flatten comma-separated technologies column
            let mut stmt = conn.prepare("SELECT technologies FROM leads WHERE technologies IS NOT NULL")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            let mut map: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
            for tech in rows.flatten() {
                for t in tech.split(',').map(|s| s.trim()) {
                    if !t.is_empty() {
                        *map.entry(t.to_lowercase()).or_insert(0) += 1;
                    }
                }
            }
            let mut v: Vec<TechCount> = map
                .into_iter()
                .map(|(tech, count)| TechCount { tech, count })
                .collect();
            v.sort_by_key(|b| std::cmp::Reverse(b.count));
            v.truncate(10);
            v
        };
        let due_applications = self
            .list_applications_due()?
            .len() as i64;
        let status_distribution: Vec<ApplicationStatusCount> = {
            let mut stmt = conn.prepare(
                "SELECT status, COUNT(*) FROM applications GROUP BY status ORDER BY COUNT(*) DESC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(ApplicationStatusCount {
                    status: r.get(0)?,
                    count: r.get(1)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let application_trend: Vec<ApplicationTrend> = {
            let mut stmt = conn.prepare(
                "SELECT substr(created_at, 1, 10) AS date, COUNT(*) AS count
                 FROM applications
                 WHERE created_at >= datetime('now', '-30 days')
                 GROUP BY substr(created_at, 1, 10)
                 ORDER BY date ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(ApplicationTrend {
                    date: r.get(0)?,
                    count: r.get(1)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        Ok(Stats {
            total_leads: counts.0,
            new_leads: counts.1,
            applied_leads: counts.2,
            won_leads: counts.3,
            total_clients: counts.4,
            active_clients: counts.5,
            total_contracts: counts.6,
            total_applications: counts.7,
            interviewed: counts.8,
            hired: counts.9,
            by_source,
            top_technologies,
            due_applications,
            status_distribution,
            application_trend,
        })
    }
}

fn lead_from_row(row: &rusqlite::Row) -> rusqlite::Result<Lead> {
    Ok(Lead {
        id: row.get(0)?,
        source: row.get(1)?,
        title: row.get(2)?,
        description: row.get(3)?,
        url: row.get(4)?,
        budget: row.get(5)?,
        budget_min: row.get(6)?,
        budget_max: row.get(7)?,
        currency: row.get(8)?,
        location: row.get(9)?,
        technologies: row.get(10)?,
        client_name: row.get(11)?,
        posted_date: row.get(12)?,
        status: row.get(13)?,
        score: row.get(14)?,
        notes: row.get(15)?,
        created_at: row.get(16)?,
    })
}

fn client_from_row(row: &rusqlite::Row) -> rusqlite::Result<Client> {
    Ok(Client {
        id: row.get(0)?,
        lead_id: row.get(1)?,
        name: row.get(2)?,
        email: row.get(3)?,
        company: row.get(4)?,
        country: row.get(5)?,
        website: row.get(6)?,
        whatsapp: row.get(7)?,
        source: row.get(8)?,
        linkedin: row.get(9)?,
        past_work: row.get(10)?,
        preferences: row.get(11)?,
        status: row.get(12)?,
        notes: row.get(13)?,
        created_at: row.get(14)?,
        updated_at: row.get(15)?,
    })
}

fn contract_from_row(row: &rusqlite::Row) -> rusqlite::Result<Contract> {
    Ok(Contract {
        id: row.get(0)?,
        client_id: row.get(1)?,
        client_address: row.get(2)?,
        freelancer_address: row.get(3)?,
        contract_address: row.get(4)?,
        title: row.get(5)?,
        amount_wei: row.get(6)?,
        currency: row.get(7)?,
        status: row.get(8)?,
        tx_hash: row.get(9)?,
        deployed_at: row.get(10)?,
        notes: row.get(11)?,
        created_at: row.get(12)?,
    })
}

fn app_from_row(row: &rusqlite::Row) -> rusqlite::Result<Application> {
    Ok(Application {
        id: row.get(0)?,
        lead_id: row.get(1)?,
        client_id: row.get(2)?,
        status: row.get(3)?,
        applied_at: row.get(4)?,
        replied_at: row.get(5)?,
        interviewed_at: row.get(6)?,
        offered_at: row.get(7)?,
        hired_at: row.get(8)?,
        company: row.get(9)?,
        contact: row.get(10)?,
        next_scheduled: row.get(11)?,
        follow_up_count: row.get(12)?,
        last_follow_up: row.get(13)?,
        notes: row.get(14)?,
        created_at: row.get(15)?,
        lead_title: row.get(16)?,
        lead_url: row.get(17)?,
        lead_source: row.get(18)?,
    })
}

fn resume_from_row(row: &rusqlite::Row) -> rusqlite::Result<Resume> {
    let extracted_json: Option<String> = row.get(6)?;
    Ok(Resume {
        id: row.get(0)?,
        filename: row.get(1)?,
        mime_type: row.get(2)?,
        size: row.get(3)?,
        status: row.get(4)?,
        extracted_text: row.get(5)?,
        extracted_json: extracted_json
            .as_deref()
            .and_then(|value| serde_json::from_str(value).ok()),
        created_at: row.get(7)?,
    })
}

fn score_lead(l: &NewLead) -> i64 {
    let mut score = 0;
    if l.budget_min.is_some() || l.budget_max.is_some() {
        score += 20;
    }
    if let Some(budget) = &l.budget {
        score += 10;
        if let Some(v) = parse_budget_number(budget) {
    if v >= 1000.0 {
        score += 20;
    } else if v >= 500.0 {
        score += 10;
    }
}
    }
    if l.client_name.is_some() {
        score += 10;
    }
    if l.location.is_some() {
        score += 5;
    }
    if let Some(tech) = &l.technologies {
        let t = tech.to_lowercase();
        for kw in ["urgent", "asap", "immediately", "today", "now"] {
            if t.contains(kw) {
                score += 5;
            }
        }
    }
    score
}

fn parse_budget_number(budget: &str) -> Option<f64> {
    let cleaned: String = budget
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    let parts: Vec<&str> = cleaned.split('-').collect();
    if let Some(last) = parts.last() {
        return last.trim().parse::<f64>().ok();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> Db {
        Db::new(":memory:").expect("in-memory db")
    }

    fn sample_lead() -> NewLead {
        NewLead {
            source: "upwork".into(),
            title: "Build a react dashboard".into(),
            description: "Need a responsive dashboard".into(),
            url: "https://upwork.com/jobs/~test".into(),
            budget: Some("$500 - $1500".into()),
            budget_min: Some(500.0),
            budget_max: Some(1500.0),
            currency: Some("USD".into()),
            location: Some("USA".into()),
            technologies: Some("React".into()),
            client_name: Some("Acme".into()),
            posted_date: None,
        }
    }

    #[test]
    fn inserts_and_dedupes_leads_by_url() {
        let db = test_db();
        assert!(db.insert_lead(&sample_lead()).unwrap());
        // Same URL -> not inserted again.
        assert!(!db.insert_lead(&sample_lead()).unwrap());
        assert_eq!(db.list_leads(None, None, None, 100).unwrap().len(), 1);
    }

    #[test]
    fn scores_leads() {
        let l = sample_lead();
        assert!(score_lead(&l) > 0);
        let empty = NewLead {
            budget: None,
            budget_min: None,
            budget_max: None,
            client_name: None,
            location: None,
            technologies: None,
            ..sample_lead()
        };
        assert_eq!(score_lead(&empty), 0);
    }

    #[test]
    fn queue_flag_roundtrip_and_listing() {
        let db = test_db();
        assert!(db.insert_lead(&sample_lead()).unwrap());
        let id = db.lead_id_by_url("https://upwork.com/jobs/~test").unwrap().unwrap();
        // Not queued by default.
        assert!(db.list_queued_leads().unwrap().is_empty());
        db.set_lead_queued(id, true).unwrap();
        let q = db.list_queued_leads().unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].url, "https://upwork.com/jobs/~test");
        db.set_lead_queued(id, false).unwrap();
        assert!(db.list_queued_leads().unwrap().is_empty());
    }

    #[test]
    fn recompute_queued_resyncs_queue_for_threshold_changes() {
        let db = test_db();
        assert!(db.insert_lead(&sample_lead()).unwrap());
        let id = db.lead_id_by_url("https://upwork.com/jobs/~test").unwrap().unwrap();
        let profile = crate::hunt::Profile {
            name: None,
            title: None,
            email: None,
            location: None,
            rate: None,
            skills: vec![],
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
        };
        // High threshold -> not queued even after recompute.
        db.recompute_queued(&profile, 1000);
        assert!(db.list_queued_leads().unwrap().is_empty());
        // Threshold of 0 -> recompute queues the lead.
        db.recompute_queued(&profile, 0);
        let q = db.list_queued_leads().unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].id, id);
    }

    #[test]
    fn applications_due_includes_overdue_and_excludes_hired() {
        let db = test_db();
        assert!(db.insert_lead(&sample_lead()).unwrap());
        let lead_id = db.lead_id_by_url("https://upwork.com/jobs/~test").unwrap().unwrap();
        let app_id = db
            .add_application(&NewApplication {
                lead_id,
                client_id: None,
                company: Some("Acme".into()),
                contact: None,
                notes: None,
            })
            .unwrap();
        // Move it to "applied" with an overdue follow-up window.
        let five_days_ago = chrono::Utc::now()
            .checked_sub_signed(chrono::Duration::days(5))
            .unwrap()
            .naive_utc()
            .to_string();
        db.update_application(
            app_id,
            &ApplicationUpdate {
                status: Some("applied".into()),
                applied_at: Some(five_days_ago.clone()),
                replied_at: None,
                interviewed_at: None,
                offered_at: None,
                hired_at: None,
                company: None,
                contact: None,
                next_scheduled: Some(five_days_ago.clone()),
                notes: None,
                follow_up: false,
            },
        )
        .unwrap();
        let due = db.list_applications_due().unwrap();
        assert!(due.iter().any(|a| a.id == app_id), "overdue app should be due");

        // Marking it hired removes it from the due set.
        db.update_application(
            app_id,
            &ApplicationUpdate {
                status: Some("hired".into()),
                applied_at: Some(five_days_ago.clone()),
                replied_at: None,
                interviewed_at: None,
                offered_at: None,
                hired_at: Some(chrono::Utc::now().naive_utc().to_string()),
                company: None,
                contact: None,
                next_scheduled: None,
                notes: None,
                follow_up: false,
            },
        )
        .unwrap();
        let due_after = db.list_applications_due().unwrap();
        assert!(!due_after.iter().any(|a| a.id == app_id), "hired app should not be due");
    }

    #[test]
    fn resume_roundtrip_is_per_user_and_deletes_cleanly() {
        let db = test_db();
        let extracted = serde_json::json!({
            "skills": ["Rust", "React"],
            "education": [],
            "experience": [],
            "certifications": [],
            "projects": [],
            "summary": "Software developer",
            "review_required": true
        });
        let id = db
            .insert_resume(
                "candidate.docx",
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                b"stored-docx-content",
                "Candidate has Rust and React experience.",
                &extracted,
            )
            .unwrap();
        let resume = db.get_resume(id).unwrap().unwrap();
        assert_eq!(resume.filename, "candidate.docx");
        assert_eq!(
            resume.extracted_json.unwrap()["skills"][0].as_str(),
            Some("Rust")
        );
        assert!(db.delete_resume(id).unwrap());
        assert!(db.get_resume(id).unwrap().is_none());
    }

    #[test]
    fn contract_status_update() {
        let db = test_db();
        let client = NewClient {
            lead_id: None,
            name: "Alice".into(),
            email: None,
            company: None,
            country: None,
            website: None,
            whatsapp: None,
            source: None,
            linkedin: None,
            past_work: None,
            preferences: None,
        };
        let client_id = db.insert_client(&client).unwrap();
        let c = NewContract {
            client_id,
            client_address: Some("0xclient".into()),
            freelancer_address: Some("0xfreelancer".into()),
            contract_address: None,
            title: "Milestone 1".into(),
            amount_wei: Some("1000000000000000000".into()),
            currency: "ETH".into(),
            notes: None,
        };
        let id = db.insert_contract(&c).unwrap();
        db.update_contract_status(id, "funded").unwrap();
        let contracts = db.list_contracts().unwrap();
        assert_eq!(contracts[0].status, "funded");
    }

    #[test]
    fn settings_roundtrip_and_defaults() {
        let db = test_db();
        assert!(!db.get_keywords().is_empty());
        db.set_setting("keywords", "rust, solidity").unwrap();
        assert_eq!(db.get_keywords(), vec!["rust".to_string(), "solidity".to_string()]);
    }

    #[test]
    fn register_user_and_retrieve_hash() {
        let db = test_db();
        assert!(!db.user_exists("alice"));
        db.register_user("alice", "$hash").unwrap();
        assert!(db.user_exists("alice"));
        assert_eq!(db.user_password_hash("alice").as_deref(), Some("$hash"));
        assert_eq!(db.user_password_hash("nobody"), None);
    }

    #[test]
    fn duplicate_username_rejected() {
        let db = test_db();
        db.register_user("bob", "$h1").unwrap();
        assert!(db.register_user("bob", "$h2").is_err());
    }

    #[test]
    fn list_users_returns_registered_accounts() {
        let db = test_db();
        assert!(db.list_users().unwrap().is_empty());
        db.register_user("zeta", "$h").unwrap();
        db.register_user("alpha", "$h").unwrap();
        assert_eq!(db.list_users().unwrap(), vec!["alpha".to_string(), "zeta".to_string()]);
    }

    #[test]
    fn per_user_data_is_isolated() {
        // Unique temp dir so parallel test runs don't collide.
        let dir = std::env::temp_dir().join(format!("leadgen_iso_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        set_user_data_dir(&dir.to_string_lossy());

        let reg = test_db();
        reg.create_user_data("alice").unwrap();
        reg.create_user_data("bob").unwrap();

        let alice = user_db_for("alice");
        let bob = user_db_for("bob");

        // Settings defaults are seeded per user.
        assert!(!alice.get_keywords().is_empty());
        assert!(!bob.get_keywords().is_empty());

        // Insert a lead into Alice's DB only.
        alice.insert_lead(&sample_lead()).unwrap();
        assert_eq!(alice.list_leads(None, None, None, 100).unwrap().len(), 1);
        // Bob never sees Alice's lead.
        assert_eq!(bob.list_leads(None, None, None, 100).unwrap().len(), 0);

        let _ = std::fs::remove_dir_all(&dir);
    }
}